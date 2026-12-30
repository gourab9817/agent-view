// Local work commands. Identity comes from the socket peer, never from JSON.
use crate::service::Shared;
use acb_core::{Result, excluded, mask};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    os::unix::net::UnixStream,
    path::Path,
    process::ExitCode,
    time::Duration,
};
use tokio::{
    process::Command,
    time::{sleep, timeout},
};

fn error(code: &str, msg: &str) -> Value {
    json!({"v":1,"error":{"code":code,"message":msg}})
}
fn number(s: &str) -> Result<i64> {
    Ok(s.trim_start_matches(['R', 'A', 'D']).parse()?)
}
fn parse(args: &[String]) -> Result<Value> {
    let mut it = args.iter().map(String::as_str);
    let first = it.next().ok_or("missing command")?;
    let op = if first == "status" {
        first.to_owned()
    } else {
        format!("{first}.{}", it.next().ok_or("missing action")?)
    };
    let mut b = json!({});
    while let Some(word) = it.next() {
        if let Some(name) = word.strip_prefix("--") {
            let value = it.next().ok_or("missing value")?;
            match name {
                "max-tokens" => {
                    b["budget"] = json!(value.parse::<usize>()?.clamp(20, 8000));
                }
                "criterion" | "to" | "task" => {
                    b[if name == "task" { "id" } else { name }] = json!(number(value)?)
                }
                "tests" | "files" | "questions" | "produces" | "needs" if op != "task.park" => {
                    b[name] = json!(
                        value
                            .split(',')
                            .filter(|x| !x.trim().is_empty())
                            .collect::<Vec<_>>()
                    )
                }
                "waits" => {
                    b[name] = json!(value.split(',').map(number).collect::<Result<Vec<_>>>()?)
                }
                "summary" | "verdict" | "title" | "role" | "reason" | "tried" | "needs"
                | "find" | "pr" | "body" | "destination" | "action" | "link" | "fingerprint"
                | "instructions" | "left" | "right" | "since" => b[name] = json!(value),
                _ => return Err("unknown option".into()),
            }
        } else if matches!(op.as_str(), "message.send" | "criterion.add") {
            b["body"] = json!(word)
        } else if op == "context.get" {
            let (id, v) = word.split_once(".v").ok_or("use A1.v1")?;
            b["id"] = json!(number(id)?);
            b["number"] = json!(number(v)?)
        } else {
            b["id"] = json!(number(word)?)
        }
    }
    Ok(json!({"op":op,"data":b}))
}
pub fn cli(args: &[String]) -> ExitCode {
    let Ok(body) = parse(args) else {
        println!(
            "{}",
            error("usage", "Check arguments in docs/agent-skill.md")
        );
        return ExitCode::from(2);
    };
    let call = || -> Result<Value> {
        let mut socket = UnixStream::connect(acb_core::home()?.join("run/acb.sock"))?;
        socket.set_read_timeout(Some(Duration::from_secs(10)))?;
        let bytes = serde_json::to_vec(&body)?;
        write!(
            socket,
            "POST /v1/agent/work HTTP/1.1\r\nContent-Length: {}\r\n\r\n",
            bytes.len()
        )?;
        socket.write_all(&bytes)?;
        let mut reply = String::new();
        socket.take(2_097_152).read_to_string(&mut reply)?;
        Ok(serde_json::from_str(
            reply.split_once("\r\n\r\n").ok_or("no response")?.1,
        )?)
    };
    match call() {
        Ok(v) => {
            println!("{v}");
            ExitCode::from(u8::from(v["error"].is_object()))
        }
        Err(_) => {
            println!("{}", error("offline", "Board unavailable"));
            ExitCode::from(3)
        }
    }
}

async fn git(root: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let out = Command::new("/usr/bin/git")
        .current_dir(root)
        .kill_on_drop(true)
        .args([
            "--no-optional-locks",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .output()
        .await?;
    if !out.status.success() {
        return Err("git metadata unavailable".into());
    }
    Ok(out.stdout)
}
fn verified_checkout(root: &Path) -> bool {
    std::fs::symlink_metadata(root.join(".git")).is_ok_and(|m| m.is_dir())
        || acb_core::worktree::metadata(root).is_some()
}
pub(crate) async fn checkout_snapshot(event: &Value) -> Result<(String, String)> {
    let row = json!({"cwd":event["cwd"],"root":event["repo_path"],"branch":event["branch"]});
    let root = Path::new(row["root"].as_str().ok_or("No working tree")?);
    let command = acb_core::checkout::command(&event["detail"]["input"]);
    if !verified_checkout(root)
        || command.split_whitespace().any(|v| {
            v.starts_with("-C")
                || v.starts_with("--git-dir")
                || v.starts_with("--work-tree")
                || v == "cd"
        })
    {
        return Err("Use the active repository for this action.".into());
    }
    let version = fingerprint(&row).await?;
    let status = git(root, &["status", "--porcelain=v1", "--untracked-files=all"]).await?;
    Ok((version, String::from_utf8(status)?))
}

async fn fingerprint(row: &Value) -> Result<String> {
    timeout(Duration::from_secs(3), async {
        let root = Path::new(row["root"].as_str().ok_or("missing repository")?);
        if !root.is_absolute()
            || root.canonicalize()? != root
            || !verified_checkout(root)
            || !Path::new(row["cwd"].as_str().ok_or("no folder")?)
                .canonicalize()?
                .starts_with(root)
        {
            return Err("invalid repository".into());
        }
        let head = git(root, &["rev-parse", "HEAD"]).await?;
        let branch = git(root, &["branch", "--show-current"]).await?;
        if row["branch"] != std::str::from_utf8(&branch)?.trim() {
            return Err("branch changed".into());
        }
        let mut digest = Sha256::new();
        digest.update(git(root, &["ls-files", "--stage", "-z"]).await?);
        let paths = git(
            root,
            &[
                "ls-files",
                "--modified",
                "--deleted",
                "--others",
                "--exclude-standard",
                "-z",
            ],
        )
        .await?;
        for name in paths.split(|x| *x == 0).filter(|s| !s.is_empty()) {
            let path = root.join(std::str::from_utf8(name)?);
            digest.update(name.len().to_be_bytes());
            digest.update(name);
            match tokio::fs::symlink_metadata(&path).await {
                Ok(meta) if meta.is_file() && path.canonicalize()?.starts_with(root) => {
                    use std::os::unix::fs::PermissionsExt;
                    digest.update(meta.permissions().mode().to_be_bytes());
                    digest.update(Sha256::digest(tokio::fs::read(path).await?));
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => digest.update(b"deleted"),
                _ => return Err("unsupported working tree entry".into()),
            }
        }
        Ok::<_, acb_core::Error>(format!(
            "{}:{}",
            std::str::from_utf8(&head)?.trim(),
            digest
                .finalize()
                .iter()
                .fold(String::new(), |mut text, byte| {
                    use std::fmt::Write;
                    let _ = write!(text, "{byte:02x}");
                    text
                })
        ))
    })
    .await?
}

pub async fn watcher(s: Shared) -> Result<()> {
    let mut known = std::collections::HashMap::new();
    loop {
        sleep(Duration::from_secs(5)).await;
        if s.waking().await {
            continue;
        }
        if s.store.limits().await? > 0 {
            s.changed()
        }
        for row in s.store.roots().await? {
            if !row["brand"]
                .as_str()
                .and_then(acb_core::brands::by_id)
                .is_some_and(|b| b.controls)
                || row["ticket"].is_null()
                || excluded(&s.home, row["cwd"].as_str().unwrap_or(""))
            {
                continue;
            }
            if let (Some(no), Ok(version)) = (row["no"].as_i64(), fingerprint(&row).await)
                && known.get(&no) != Some(&version)
            {
                s.store
                    .work(Some(no), "version", &json!({"version":version}))
                    .await?;
                known.insert(no, version);
                s.changed();
            }
        }
    }
}

// Reuse the board projections but keep each read on the caller's ticket.
// Never return a raw board page, rule for another agent, or draft body.
async fn view(s: &Shared, no: i64, name: &str, args: &Value) -> Result<Value> {
    let field = match name {
        "queue" | "tasks" => "tasks",
        "runs" => "chains",
        "search" | "catch-up" => "activity",
        "compare" => "comparison",
        "criteria" | "results" | "versions" | "usage" | "conflicts" | "rules" | "handoffs"
        | "tickets" | "drafts" => name,
        _ => return Ok(error("usage", "Unknown view.")),
    };
    let status = s.store.work(Some(no), "status", &json!({})).await?;
    if !status["ticket"].is_string() {
        return Ok(status);
    }
    if field == "drafts" {
        return s.store.work(Some(no), "draft.list", &json!({})).await;
    }
    let cards = s.store.cards().await?;
    let visible = cards
        .iter()
        .filter(|c| {
            c["ticket"] == status["ticket"] && !excluded(&s.home, c["cwd"].as_str().unwrap_or(""))
        })
        .filter_map(|c| c["no"].as_i64())
        .collect::<Vec<_>>();
    let mut query = args.clone();
    query["q"] = json!(args["find"].as_str().unwrap_or(""));
    let mut page = s.store.work_page(&visible, &query).await?;
    let mut rows = page[field].take();
    if let Some(items) = rows.as_array_mut() {
        items.retain(|item| match field {
            "tasks" | "chains" | "criteria" | "handoffs" | "tickets" | "results" | "activity" => {
                item["ticket"] == status["ticket"]
            }
            "rules" => item["owner_no"] == no,
            _ => true,
        });
    }
    Ok(json!({field:rows}))
}

pub async fn agent(s: &Shared, pid: i32, birth: i64, brand: &str, raw: &Value) -> Result<Value> {
    if !acb_core::brands::by_id(brand).is_some_and(|v| v.controls) {
        return Ok(error("watch_only", "This adapter only reports events."));
    }
    let roots = s.store.roots().await?;
    let mut rows = roots
        .iter()
        .filter(|r| r["pid"] == pid && r["birth"] == birth && r["brand"] == brand);
    let Some(row) = rows.next() else {
        return Ok(error("unknown_agent", "Wait for SessionStart."));
    };
    if rows.next().is_some() || excluded(&s.home, row["cwd"].as_str().unwrap_or("")) {
        return Ok(error("ambiguous", "Cannot identify one session."));
    }
    let op = raw["op"].as_str().unwrap_or("");
    if !op.starts_with("view.")
        && !matches!(
            op,
            "status"
                | "draft.list"
                | "task.list"
                | "criterion.list"
                | "result.list"
                | "criterion.add"
                | "task.add"
                | "task.claim"
                | "task.done"
                | "task.park"
                | "task.fail"
                | "result.add"
                | "result.get"
                | "message.send"
                | "message.list"
                | "context.get"
                | "prompt.take"
                | "chat.take"
                | "chat.update"
                | "chat.reply"
                | "chat.fail"
                | "draft.add"
                | "draft.publish"
                | "draft.receipt"
        )
    {
        return Ok(error("forbidden", "Unsupported agent command."));
    }
    if s.waking().await {
        return Ok(error("waking", "Session checks are running."));
    }
    let mut b = raw["data"].clone();
    let Some(obj) = b.as_object_mut() else {
        return Ok(error("usage", "Expected command options."));
    };
    obj.remove("version");
    let budget = b["budget"]
        .as_u64()
        .unwrap_or(if op == "task.claim" { 300 } else { 500 })
        .clamp(20, 8000) as usize
        * if op == "context.get" { 1 } else { 4 };
    b["limit"] = json!(budget.saturating_sub(100));
    mask(&mut b);
    if op == "result.add"
        || op == "draft.publish"
        || op.starts_with("draft.") && b["action"].as_str().is_some_and(|v| v.starts_with("git."))
    {
        if let Ok(version) = fingerprint(row).await {
            b["version"] = json!(version)
        } else if op == "draft.add" || b["verdict"].as_str().is_some_and(|v| v != "info") {
            return Ok(error("no_version", "Cannot verify this working tree."));
        }
    }
    let no = row["no"].as_i64().ok_or("no agent")?;
    if op.starts_with("chat.") {
        let _serial = s.ingest.lock().await;
        if !crate::delivery::clear(s) || s.waking().await {
            return Ok(error("pending", "Wait for session checks to finish."));
        }
        let mut input = json!({"id":b["id"],"body":b["body"],"pid":pid,"birth":birth});
        if let Some(root) = row["root"].as_str().map(Path::new)
            && root.is_absolute()
            && root.canonicalize().is_ok_and(|p| p == root)
            && Path::new(row["cwd"].as_str().unwrap_or(""))
                .canonicalize()
                .is_ok_and(|p| p.starts_with(root))
            && !excluded(&s.home, root.to_str().unwrap_or(""))
            && verified_checkout(root)
        {
            input["root"] = row["root"].clone();
        }
        let mut reply = s.store.work(Some(no), op, &input).await?;
        reply["v"] = json!(1);
        if reply["error"].is_null() {
            s.changed()
        }
        return Ok(reply);
    }
    let mut reply = if let Some(name) = op.strip_prefix("view.") {
        view(s, no, name, &b).await?
    } else {
        s.store.work(Some(no), op, &b).await?
    };
    reply["v"] = json!(1);
    if !op.starts_with("view.") && !matches!(op, "status" | "result.get" | "context.get") {
        s.changed()
    }
    // A one-shot release or inbox read must never silently lose its payload.
    if matches!(
        op,
        "draft.publish" | "message.list" | "prompt.take" | "draft.add"
    ) {
        return Ok(reply);
    }
    Ok(bounded(reply, budget))
}

fn bounded(reply: Value, budget: usize) -> Value {
    if reply.to_string().len() > budget {
        let mut short = json!({"v":1,"truncated":true});
        for (key, rows) in reply.as_object().into_iter().flatten() {
            if let Some(rows) = rows.as_array()
                && reply.as_object().is_some_and(|obj| obj.len() == 2)
            {
                let mut remaining = budget.saturating_sub(short.to_string().len() + key.len() + 8);
                let mut shown = Vec::new();
                for row in rows {
                    let size = row.to_string().len() + 1;
                    if size > remaining {
                        break;
                    }
                    remaining -= size;
                    shown.push(row);
                }
                if shown.is_empty() {
                    return error("too_large", "Increase --max-tokens.");
                }
                short[key] = json!(shown);
                return short;
            }
        }
        for k in [
            "task",
            "result",
            "message",
            "publication",
            "error",
            "must_leave",
            "read",
            "outdated",
            "verdict",
            "criterion",
            "from",
        ] {
            if !reply[k].is_null() {
                short[k] = reply[k].clone()
            }
        }
        for k in [
            "summary",
            "title",
            "instructions",
            "text",
            "body",
            "files_changed",
            "tests",
            "open_questions",
        ] {
            if !reply[k].is_null() {
                let left = budget.saturating_sub(short.to_string().len() + k.len() + 8);
                if left == 0 {
                    break;
                }
                let val = &reply[k];
                short[k] = if val.to_string().len() <= left {
                    val.clone()
                } else {
                    json!(
                        val.as_str()
                            .unwrap_or("")
                            .chars()
                            .scan(left.saturating_sub(2), |remaining, c| {
                                *remaining =
                                    remaining.checked_sub(json!(c).to_string().len() - 2)?;
                                Some(c)
                            })
                            .collect::<String>()
                    )
                };
            }
        }
        if short.to_string().len() > budget {
            return error("too_large", "Increase --max-tokens.");
        }
        return short;
    }
    reply
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_context_and_views_fit_even_with_escaped_unicode() {
        let data = bounded(json!({"v":1,"text":"🔧\n".repeat(500)}), 500);
        assert!(data["text"].as_str().is_some_and(|s| !s.is_empty()));
        assert!(data.to_string().len() <= 500);
        let view = bounded(json!({"v":1,"tasks":vec![json!({"title":"one"});200]}), 200);
        assert!(view["tasks"].as_array().is_some_and(|a| !a.is_empty()));
        assert!(view.to_string().len() <= 200);
        assert_eq!(
            parse(&["view".into(), "search".into(), "--find".into(), "QA".into()]).unwrap()["op"],
            "view.search"
        );
    }
    #[tokio::test]
    async fn git_version_tracks_index_and_unsaved_commit_changes() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir(&dir).unwrap();
        let dir = dir.canonicalize().unwrap();
        git(&dir, &["init", "--initial-branch=main"]).await.unwrap();
        let file = dir.join("sample");
        std::fs::write(&file, "one").unwrap();
        git(&dir, &["add", "sample"]).await.unwrap();
        git(&dir, &["commit", "--no-gpg-sign", "-m", "fixture"])
            .await
            .unwrap();
        let row = json!({"root":dir,"cwd":dir,"branch":"main"});
        let first = fingerprint(&row).await.unwrap();
        std::fs::write(&file, "two").unwrap();
        let edited = fingerprint(&row).await.unwrap();
        assert_ne!(first, edited);
        git(&dir, &["add", "sample"]).await.unwrap();
        let staged = fingerprint(&row).await.unwrap();
        assert_ne!(edited, staged);
        std::fs::write(dir.join("new"), "new").unwrap();
        assert_ne!(staged, fingerprint(&row).await.unwrap());
        let mut event = json!({"cwd":dir,"repo_path":dir,"branch":"main","detail":{"input":{"command":"git commit -m test"}}});
        let (snapshot, files) = checkout_snapshot(&event).await.unwrap();
        assert_eq!(snapshot, fingerprint(&row).await.unwrap());
        assert!(files.contains("sample") && files.contains("new"));
        event["detail"]["input"]["command"] = json!("git -C elsewhere commit");
        assert!(checkout_snapshot(&event).await.is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}

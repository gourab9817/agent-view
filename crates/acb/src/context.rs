//! Incremental, bounded transcript snapshots restricted to approved transcript roots.
use crate::service::Shared;
use acb_core::{Result, mask};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

fn read(path: &Path, offset: u64, mode: &str) -> Result<(Value, u64, bool)> {
    let mut file = fs::File::open(path)?;
    let size = file.metadata()?.len();
    let mut end = offset.min(size);
    file.seek(SeekFrom::Start(end))?;
    let mut reader = BufReader::new(file);
    let mut rows = vec![];
    let mut complete = offset <= size;
    let mut key_start = None;
    while end < size && end.saturating_sub(offset) < 8 * 1024 * 1024 {
        let mut bytes = vec![];
        let mut n = reader
            .by_ref()
            .take(1_048_577)
            .read_until(b'\n', &mut bytes)?;
        if n == 0 {
            break;
        }
        if n > 1_048_576 {
            if bytes.last() != Some(&b'\n') {
                n += reader.skip_until(b'\n')?
            }
            end += n as u64;
            complete = false;
            rows.push(json!({"type":"oversized"}));
            continue;
        }
        if bytes.last() != Some(&b'\n') {
            complete = false;
            break;
        }
        end += n as u64;
        let text = String::from_utf8_lossy(&bytes);
        if text.contains("-----BEGIN") && text.contains("PRIVATE KEY") && key_start.is_none() {
            key_start = Some(end - n as u64);
        }
        if key_start.is_some() {
            if text.contains("-----END") {
                key_start = None;
                rows.push(json!({"type":"masked"}));
            }
            continue;
        }
        let Ok(mut line) = serde_json::from_slice::<Value>(&bytes) else {
            complete = false;
            rows.push(json!({"type":"unknown"}));
            continue;
        };
        if text.contains("image_url") || text.contains("data:image/") || text.contains("\"image\"")
        {
            complete = false;
            rows.push(json!({"type":"image"}));
            continue;
        }
        if mode == "results" && line["role"] != "assistant" && line["type"] != "assistant" {
            continue;
        }
        mask(&mut line);
        rows.push(line);
    }
    // Retry from the opening marker if a private key spans two reads.
    Ok((
        Value::Array(rows),
        key_start.unwrap_or(end),
        complete && end == size && key_start.is_none(),
    ))
}
pub async fn capture(s: &Shared, event: &Value, result: &Value) -> Result<()> {
    let Some(no) = result["no"].as_i64() else {
        return Ok(());
    };

    let mode = s.config.read().await["context"]["capture"]
        .as_str()
        .unwrap_or("off")
        .to_owned();
    if mode == "off" {
        return Ok(());
    }
    let offset = result["offset"].as_u64().unwrap_or_default();
    let why = match event["type"].as_str() {
        Some("context.compacting") => Some("before_compaction"),
        Some("session.ended") => Some("session_end"),
        _ => None,
    };
    let brand = event["brand"].as_str().unwrap_or("");
    if !acb_core::brands::by_id(brand).is_some_and(|v| v.controls) {
        return Ok(());
    }
    let (var, folder) = if brand == "codex" {
        ("ACB_CODEX_TRANSCRIPTS", "codex-transcripts")
    } else {
        ("ACB_CLAUDE_TRANSCRIPTS", "claude-transcripts")
    };
    let root = s.config.read().await["transcripts"][brand]
        .as_str()
        .map(PathBuf::from)
        .or_else(|| std::env::var_os(var).map(PathBuf::from))
        .unwrap_or_else(|| s.home.join(folder));
    let candidate = event["transcript_path"].as_str().map(PathBuf::from);
    let task = tokio::task::spawn_blocking(move || -> Result<_> {
        let path = candidate.ok_or("no transcript")?;
        if !path.is_absolute() || !root.is_absolute() {
            return Err("relative transcript path".into());
        }
        let root = root.canonicalize()?;
        if root.parent().is_none() || !path.starts_with(&root) {
            return Err("unapproved transcript path".into());
        }
        let path = path.canonicalize()?;
        if !path.starts_with(root)
            || path.extension().is_none_or(|v| v != "jsonl")
            || !path.is_file()
        {
            return Err("unexpected transcript path".into());
        }
        read(&path, offset, &mode)
    });
    let (mut lines, end, ok) =
        match tokio::time::timeout(std::time::Duration::from_secs(4), task).await {
            Ok(Ok(Ok(data))) => data,
            _ if why.is_some() => (json!([]), offset, false),
            _ => return Ok(()),
        };
    if let Some(summary) = event["compact_summary"].as_str() {
        lines
            .as_array_mut()
            .ok_or("expected transcript entries")?
            .push(json!({"type":"compact_summary","text":summary}));
    }
    if !ok && why.is_some() && lines.as_array().is_some_and(Vec::is_empty) {
        lines = json!([{"type":"unavailable"}]);
    }
    if end != offset || why.is_some() || lines.as_array().is_some_and(|a| !a.is_empty()) {
        s.store
            .snapshot(no, offset as i64, end as i64, &lines, why, ok)
            .await?
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ten_synthetic_secrets_are_absent_from_transcript_rows() {
        let path = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let secrets = [
            "password=hunter99",
            "token=tokenvalue",
            "Authorization: Bearer testtoken",
            "sk-proj-abcdefghijklmnop",
            "ghp_abcdefghijklmnopqrstuvwxyz12345",
            "AKIA1234567890123456",
            "xoxb-1234567890-abcdefgh",
            "-----BEGIN PRIVATE KEY-----\nsynthetic-key\n-----END PRIVATE KEY-----",
            "api_key: testvalue",
            "postgres://me:password@localhost/db",
        ];
        let mut content = String::new();
        for value in secrets {
            content.push_str(&json!({"text":value}).to_string());
            content.push('\n');
        }
        fs::write(&path, content).unwrap();
        let (rows, end, complete) = read(&path, 0, "full").unwrap();
        assert!(complete);
        assert_eq!(rows.as_array().unwrap().len(), 10);
        for row in rows.as_array().unwrap() {
            assert!(
                row["type"] == "masked"
                    || row["text"]
                        .as_str()
                        .is_some_and(|text| text.contains("[masked]"))
            );
        }
        assert_eq!(read(&path, end, "full").unwrap().0, json!([]));
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn partial_private_key_and_partial_json_are_retried() {
        let path = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let first = "{\"type\":\"assistant\",\"text\":\"-----BEGIN PRIVATE KEY-----\"}\n";
        fs::write(&path, first).unwrap();
        let (_, offset, ok) = read(&path, 0, "full").unwrap();
        assert_eq!(offset, 0);
        assert!(!ok);
        fs::write(
            &path,
            format!(
                "{first}{}",
                "{\"text\":\"synthetic private data\"}\n{\"text\":\"-----END PRIVATE KEY-----\"}\n{"
            ),
        )
        .unwrap();
        let (rows, end, ok) = read(&path, offset, "full").unwrap();
        assert!(!rows.to_string().contains("synthetic"));
        assert_eq!(end, fs::metadata(&path).unwrap().len() - 1);
        assert!(!ok);
        fs::remove_file(path).unwrap();
    }
}

// Fifteen-minute local samples. Manual incident counts stay distinct from automated telemetry.
use crate::{database, service::Shared};
use acb_core::{Clock, RealClock, Result, atomic};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command, time::Duration};
use uuid::Uuid;

const DAY: u64 = 86_400_000;
fn mib(usage: &str) -> Option<f64> {
    let value = usage.split_whitespace().next()?;
    for (unit, scale) in [
        ("GiB", 1024.0),
        ("MiB", 1.0),
        ("KiB", 1.0 / 1024.0),
        ("B", 1.0 / 1048576.0),
    ] {
        if let Some(raw) = value.strip_suffix(unit) {
            return Some(raw.parse::<f64>().ok()? * scale);
        }
    }
    None
}
fn db_memory(home: &Path) -> Option<f64> {
    let id = Uuid::parse_str(fs::read_to_string(home.join("instance")).ok()?.trim()).ok()?;
    let name = format!("acb-{}-db-1", id.simple());
    let result = database::docker()
        .ok()?
        .args(["stats", "--no-stream", "--format", "{{.MemUsage}}", &name])
        .output()
        .ok()?;
    if !result.status.success() {
        return None;
    }
    mib(std::str::from_utf8(&result.stdout).ok()?)
}
fn own_memory() -> Option<f64> {
    let out = Command::new("/bin/ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .ok()?;
    Some(
        std::str::from_utf8(&out.stdout)
            .ok()?
            .trim()
            .parse::<f64>()
            .ok()?
            / 1024.0,
    )
}
fn read(path: &Path) -> Result<Value> {
    match fs::read(path) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(json!([])),
        Err(e) => Err(e.into()),
    }
}
fn add(data: &mut Value, now: u64, mut entry: Value) -> Result<()> {
    let rows = data.as_array_mut().ok_or("Invalid sample file.")?;
    rows.retain(|row| {
        row["at_ms"]
            .as_u64()
            .is_some_and(|t| t / DAY + 7 > now / DAY)
    });
    entry["at_ms"] = json!(now);
    rows.push(entry);
    if rows.len() > 1024 {
        rows.drain(..rows.len() - 1024);
    }
    Ok(())
}
pub async fn monitor(s: Shared) -> Result<()> {
    loop {
        let home = s.home.clone();
        let ready = s.store.ready().await;
        let failed = s.failures.lock().await.len();
        tokio::task::spawn_blocking(move ||->Result<()> {
            let path=home.join("samples.json");
            let mut rows=read(&path)?;
            let metrics=json!({"service_mib":own_memory(),"db_mib":db_memory(&home),"database":ready,"failed_modules":failed});
            add(&mut rows,RealClock.now_ms(),metrics)?;
            atomic(&path,&serde_json::to_vec(&rows)?)?;
            Ok(())
        }).await??;
        tokio::time::sleep(Duration::from_secs(900)).await;
    }
}
pub fn record(home: &Path, values: &[String]) -> Result<()> {
    let [sessions, waits, releases] = values else {
        return Err("Use record-day MISSED_SESSIONS MISSED_WAITS UNAPPROVED_RELEASES".into());
    };
    let now = RealClock.now_ms();
    let path = home.join("incidents.json");
    let mut data = read(&path)?;
    let rows = data.as_array_mut().ok_or("Invalid incident file.")?;
    if rows
        .iter()
        .any(|row| row["at_ms"].as_u64().is_some_and(|t| t / DAY == now / DAY))
    {
        return Err("This UTC day already has an entry.".into());
    }
    add(
        &mut data,
        now,
        json!({"missed_sessions":sessions.parse::<u32>()?,"missed_waits":waits.parse::<u32>()?,
        "unapproved_releases":releases.parse::<u32>()?}),
    )?;
    atomic(&path, &serde_json::to_vec(&data)?)?;
    Ok(())
}
pub fn report(home: &Path) -> Result<()> {
    let now = RealClock.now_ms();
    let mut data = read(&home.join("samples.json"))?;
    let rows = data.as_array_mut().ok_or("Invalid sample file.")?;
    rows.retain(|row| {
        row["at_ms"]
            .as_u64()
            .is_some_and(|t| t / DAY + 7 > now / DAY)
    });
    let peak = |key: &str| {
        rows.iter()
            .filter_map(|row| row[key].as_f64())
            .reduce(f64::max)
    };
    let mut incidents = read(&home.join("incidents.json"))?;
    incidents
        .as_array_mut()
        .ok_or("Invalid incident file.")?
        .retain(|r| r["at_ms"].as_u64().is_some_and(|t| t / DAY + 7 > now / DAY));
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "samples":rows.len(),"first_ms":rows.first().map(|x|&x["at_ms"]),"latest_ms":rows.last().map(|x|&x["at_ms"]),
            "peak_service_mib":peak("service_mib"),"peak_db_mib":peak("db_mib"),
            "missing_memory_readings":rows.iter().filter(|r|r["db_mib"].is_null()||r["service_mib"].is_null()).count(),
            "unhealthy_samples":rows.iter().filter(|r|r["failed_modules"]!=0 || r["database"]!=true).count(),
            "manual_daily_counts":incidents
        }))?
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn samples_roll_over_and_unknowns_are_not_zeroes() {
        assert_eq!(mib("48.5MiB / 300MiB"), Some(48.5));
        assert_eq!(mib("1GiB / 2GiB"), Some(1024.0));
        assert_eq!(mib("-- / --"), None);
        let mut data = json!([]);
        for day in 1..=10 {
            add(&mut data, day * DAY, json!({"db_mib":null})).unwrap();
        }
        assert_eq!(data.as_array().unwrap().len(), 7);
        assert!(data[0]["db_mib"].is_null());
        assert_eq!(data[0]["at_ms"], 4 * DAY);
    }
}

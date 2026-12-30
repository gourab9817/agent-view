//! Shared runtime state and independent restart loops for local services.
use crate::{api, broker::Broker, control, database, intake};
use acb_core::{Clock, RealClock, Result, atomic, private_dir};
use acb_store::Store;
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, future::Future, path::PathBuf, sync::Arc, time::Duration};
use tokio::{
    sync::{Mutex, RwLock, watch},
    time::sleep,
};

pub type Shared = Arc<Service>;
pub struct Service {
    pub home: PathBuf,
    pub store: Store,
    pub config: RwLock<Value>,
    pub waiting: Mutex<BTreeMap<i64, u64>>,
    pub channels: Mutex<BTreeMap<String, crate::delivery::Channel>>,
    pub broker: Mutex<Broker>,
    pub activity: watch::Sender<u64>,
    pub prompts: Mutex<crate::launch::Pending>,
    pub auth: Mutex<api::Auth>,
    pub failures: Mutex<BTreeMap<String, u32>>,
    pub cache: RwLock<Vec<Value>>,
    pub ingest: Mutex<()>,
    pub port: u16,
    pub last_check: RwLock<(u64, u64)>,
}
pub fn number(config: &Value, group: &str, key: &str, default: u64) -> u64 {
    config[group][key].as_u64().unwrap_or(default)
}
pub fn settings(home: &std::path::Path) -> Result<Value> {
    let file = home.join("config.toml");
    let mut cfg = json!({"checkout":{"wait_seconds":90,"messages":false,"typing":false},"answers":{"hold_seconds":0},"notify":{"after_seconds":30,"show_text":false},"context":{"capture":"full"},"sessions":{"check_seconds":10,"background":false},"terminal":{"enabled":false},"http":{"port":7420},"excluded":[]});
    if file.exists() {
        let val: toml::Table = toml::from_str(&fs::read_to_string(file)?)?;
        let supplied = serde_json::to_value(val)?;
        for (k, v) in supplied.as_object().ok_or("config must be a table")? {
            if let (Some(existing), Some(extra)) = (cfg[k].as_object_mut(), v.as_object()) {
                existing.extend(extra.clone())
            } else {
                cfg[k] = v.clone()
            }
        }
    }
    Ok(cfg)
}
impl Service {
    pub fn new(home: PathBuf) -> Result<Shared> {
        let cfg = settings(&home)?;
        let port = u16::try_from(number(&cfg, "http", "port", 7420))?;
        if port < 1024 {
            return Err("Use an unprivileged port".into());
        }
        let (activity, _) = watch::channel(0);
        Ok(Arc::new(Self {
            store: database::store(&home)?,
            home,
            port,
            config: RwLock::new(cfg),
            activity,
            prompts: Mutex::default(),
            auth: Mutex::default(),
            waiting: Mutex::default(),
            channels: Mutex::default(),
            broker: Mutex::default(),
            failures: Mutex::default(),
            cache: RwLock::default(),
            ingest: Mutex::default(),
            last_check: RwLock::new((RealClock.now_ms(), RealClock.awake_ms())),
        }))
    }
    pub async fn waking(&self) -> bool {
        acb_core::sleep_gap(
            *self.last_check.read().await,
            (RealClock.now_ms(), RealClock.awake_ms()),
        ) >= 10_000
    }
    pub fn changed(&self) {
        self.activity.send_modify(|n| *n += 1)
    }
    pub async fn status(&self, name: &str, failures: u32) {
        let mut map = self.failures.lock().await;
        if failures >= 3 {
            map.insert(name.into(), failures);
        } else if map.remove(name).is_none() {
            return;
        }
        if let Ok(bytes) = serde_json::to_vec(&*map) {
            let _ = atomic(&self.home.join("run/health.json"), &bytes);
        }
        self.changed();
    }
}
fn supervise<F, T>(s: &Shared, name: &'static str, start: F)
where
    F: Fn(Shared) -> T + Send + 'static,
    T: Future<Output = Result<()>> + Send + 'static,
{
    let s = s.clone();
    tokio::spawn(async move {
        let mut count = 0u32;
        loop {
            let started = RealClock.awake_ms();
            let mut task = tokio::spawn(start(s.clone()));
            let result = tokio::select! {r=&mut task=>r,_=sleep(Duration::from_secs(30))=>{s.status(name,0).await;task.await}};
            if RealClock.awake_ms() - started >= 30000 {
                count = 0
            }
            count = count.saturating_add(1);
            eprintln!(
                "{name} stopped (attempt {count}, panic={})",
                result.is_err()
            );
            s.status(name, count).await;
            sleep(Duration::from_secs((1u64 << (count.min(6) - 1)).min(30))).await;
        }
    });
}
async fn maintenance(s: Shared) -> Result<()> {
    loop {
        let dir = s.home.clone();
        tokio::task::spawn_blocking(move || database::backup(&dir, true)).await??;
        sleep(Duration::from_secs(3600)).await;
    }
}
pub async fn serve(home: PathBuf) -> Result<()> {
    private_dir(&home)?;
    for sub in ["run", "spool", "backups"] {
        private_dir(&home.join(sub))?;
    }
    let lock = fs::File::create(home.join("run/lock"))?;
    lock.try_lock().map_err(|_| "Another board is running")?;
    let s = Service::new(home)?;
    let cfg = s.config.read().await;
    let excluded = cfg["excluded"]
        .as_array()
        .ok_or("Expected a list of folders")?
        .iter()
        .map(|v| {
            v.as_str()
                .filter(|p| p.starts_with('/') && !p.contains(['\r', '\n']))
                .ok_or("Expected an absolute folder")
        })
        .collect::<std::result::Result<Vec<_>, _>>()?;
    atomic(&s.home.join("excluded"), excluded.join("\n").as_bytes())?;
    let marker = s.home.join("run/messages-enabled");
    if cfg["checkout"]["messages"] == true || cfg["workspace"]["messages"] == true {
        atomic(&marker, b"")?;
    } else if marker.is_file() {
        fs::remove_file(marker)?;
    }
    drop(cfg);
    atomic(&s.home.join("run/health.json"), b"{}")?;
    let _ = s.store.expire(true).await;
    supervise(&s, "intake", intake::listen);
    supervise(&s, "spool", intake::drain);
    supervise(&s, "reconcile", control::reconcile);
    supervise(&s, "notify", control::notify);
    supervise(&s, "background", control::discover);
    supervise(&s, "backup", maintenance);
    supervise(&s, "reliability", crate::reliability::monitor);
    supervise(&s, "delivery", crate::delivery::watch);
    supervise(&s, "work", crate::work::watcher);
    supervise(&s, "api", api::listen);
    tokio::signal::ctrl_c().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn crashing_task_is_named_without_stopping_the_service() {
        let home = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        private_dir(&home.join("run")).unwrap();
        atomic(
            &home.join(".env"),
            b"ACB_DB_PASSWORD=00000000000000000000000000000000",
        )
        .unwrap();
        let s = Service::new(home.clone()).unwrap();
        supervise(&s, "broken", |_| async { panic!("simulated part failure") });
        let mut updates = s.activity.subscribe();
        tokio::time::timeout(Duration::from_secs(8), updates.changed())
            .await
            .unwrap()
            .unwrap();
        let h: Value =
            serde_json::from_slice(&fs::read(home.join("run/health.json")).unwrap()).unwrap();
        assert_eq!(h["broken"], 3);
        assert!(!s.auth.lock().await.issue().is_empty());
        fs::remove_dir_all(home).unwrap();
    }
}

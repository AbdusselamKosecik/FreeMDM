use crate::db;
use anyhow::{Context, ensure};
use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::sync::Notify;

#[derive(Clone)]
pub struct Config {
    pub port: u16,
    pub data: PathBuf,
    pub public_url: Option<String>,
}

pub struct Inner {
    pub config: Config,
    db: Mutex<Connection>,
    /// Wakes the long poll of a device when it gets a job.
    wakers: Mutex<HashMap<i64, Arc<Notify>>>,
    /// Serialises logins, which limits password guessing to about one per second.
    pub login_gate: tokio::sync::Mutex<()>,
}

#[derive(Clone)]
pub struct App(Arc<Inner>);

impl std::ops::Deref for App {
    type Target = Inner;
    fn deref(&self) -> &Inner {
        &self.0
    }
}

impl App {
    pub fn open(config: Config) -> anyhow::Result<Self> {
        let apks = config.data.join("apks");
        std::fs::create_dir_all(&apks)
            .with_context(|| format!("cannot create {}", apks.display()))?;
        // Uploads interrupted by a crash.
        for f in std::fs::read_dir(&apks)?.flatten() {
            if f.path().extension().is_some_and(|e| e == "part") {
                let _ = std::fs::remove_file(f.path());
            }
        }
        let db = db::open(&config.data.join("freemdm.db"))?;
        Ok(Self(Arc::new(Inner {
            config,
            db: Mutex::new(db),
            wakers: Mutex::default(),
            login_gate: tokio::sync::Mutex::default(),
        })))
    }

    pub fn db(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn waker(&self, device: i64) -> Arc<Notify> {
        let mut map = self.wakers.lock().unwrap_or_else(|e| e.into_inner());
        map.entry(device).or_default().clone()
    }

    pub fn apk_path(&self, sha256: &str) -> PathBuf {
        self.config.data.join("apks").join(format!("{sha256}.apk"))
    }

    pub fn setting(&self, key: &str) -> rusqlite::Result<Option<String>> {
        self.db()
            .query_row("SELECT value FROM settings WHERE key=?", [key], |r| r.get(0))
            .optional()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> rusqlite::Result<()> {
        self.db().execute(
            "INSERT INTO settings VALUES (?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [key, value],
        )?;
        Ok(())
    }

    /// Changes the admin password and signs every browser out.
    pub fn set_password(&self, password: &str) -> anyhow::Result<()> {
        ensure!(password.chars().count() >= 8, "the password needs at least 8 characters");
        let hash = Argon2::default()
            .hash_password(password.as_bytes())
            .map_err(|e| anyhow::anyhow!("{e}"))?
            .to_string();
        self.set_setting("admin_password", &hash)?;
        self.db().execute("DELETE FROM sessions", [])?;
        let _ = std::fs::remove_file(self.config.data.join("initial-password.txt"));
        Ok(())
    }

    pub fn check_password(&self, password: &str) -> anyhow::Result<bool> {
        let Some(hash) = self.setting("admin_password")? else { return Ok(false) };
        let hash = PasswordHash::new(&hash).map_err(|e| anyhow::anyhow!("{e}"))?;
        Ok(Argon2::default().verify_password(password.as_bytes(), &hash).is_ok())
    }

    pub fn ensure_password(&self) -> anyhow::Result<()> {
        if self.setting("admin_password")?.is_some() {
            return Ok(());
        }
        if let Some(p) = std::env::var("FREEMDM_ADMIN_PASSWORD").ok().filter(|p| !p.is_empty()) {
            return self.set_password(&p);
        }
        let password = random_token()[..16].to_string();
        self.set_password(&password)?;
        let file = self.config.data.join("initial-password.txt");
        std::fs::write(&file, format!("{password}\n"))?;
        tracing::info!("the initial admin password is in {}", file.display());
        Ok(())
    }
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

pub fn random_token() -> String {
    let mut b = [0u8; 24];
    getrandom::fill(&mut b).expect("operating system random generator");
    hex::encode(b)
}

/// Tokens are random, so a plain hash is enough to keep them out of the database.
pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

pub fn normalize_url(url: &str) -> anyhow::Result<String> {
    let url = url.trim().trim_end_matches('/');
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))
        .context("the address must start with http:// or https://")?;
    ensure!(
        !rest.is_empty()
            && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~:/[]".contains(&b)),
        "the address contains invalid characters"
    );
    Ok(url.to_string())
}

/// Cancels the open jobs that match `filter` (an SQL condition on `jobs`).
pub fn cancel_jobs(
    c: &Connection,
    filter: &str,
    args: impl rusqlite::Params,
    why: &str,
) -> rusqlite::Result<usize> {
    debug_assert!(!why.contains('\''));
    let sql = format!(
        "UPDATE jobs SET status='cancelled', message='{why}', updated_at={} WHERE status IN {} AND {filter}",
        now(),
        db::OPEN
    );
    c.execute(&sql, args)
}

pub fn touch(c: &Connection, device: i64, ip: &str) -> rusqlite::Result<()> {
    c.execute("UPDATE devices SET last_seen=?, ip=? WHERE id=?", params![now(), ip, device])?;
    Ok(())
}

use rusqlite::Connection;
use std::path::Path;

/// Each entry upgrades the schema by one version. Never edit a released entry; append.
const MIGRATIONS: &[&str] = &["
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;
CREATE TABLE sessions (token_hash TEXT PRIMARY KEY, expires_at INTEGER NOT NULL) STRICT;
CREATE TABLE enroll_tokens (
  id INTEGER PRIMARY KEY, token TEXT NOT NULL UNIQUE, label TEXT NOT NULL,
  max_uses INTEGER NOT NULL, uses INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL, expires_at INTEGER NOT NULL) STRICT;
CREATE TABLE apps (
  id INTEGER PRIMARY KEY, package TEXT NOT NULL UNIQUE, name TEXT NOT NULL,
  signer TEXT NOT NULL) STRICT;
CREATE TABLE versions (
  id INTEGER PRIMARY KEY,
  app_id INTEGER NOT NULL REFERENCES apps(id) ON DELETE CASCADE,
  version_code INTEGER NOT NULL, version_name TEXT NOT NULL, min_sdk INTEGER NOT NULL,
  size INTEGER NOT NULL, sha256 TEXT NOT NULL, uploaded_at INTEGER NOT NULL,
  UNIQUE (app_id, version_code)) STRICT;
CREATE TABLE devices (
  id INTEGER PRIMARY KEY, hwid TEXT NOT NULL UNIQUE, token_hash TEXT NOT NULL UNIQUE,
  name TEXT NOT NULL, manufacturer TEXT NOT NULL DEFAULT '', model TEXT NOT NULL DEFAULT '',
  android TEXT NOT NULL DEFAULT '', sdk INTEGER NOT NULL DEFAULT 0,
  agent_version TEXT NOT NULL DEFAULT '', silent INTEGER NOT NULL DEFAULT 0,
  free_bytes INTEGER NOT NULL DEFAULT 0, battery INTEGER NOT NULL DEFAULT -1,
  ip TEXT NOT NULL DEFAULT '',
  enrolled_at INTEGER NOT NULL, last_seen INTEGER NOT NULL) STRICT;
CREATE TABLE device_packages (
  device_id INTEGER NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
  package TEXT NOT NULL, version_code INTEGER NOT NULL, version_name TEXT NOT NULL,
  PRIMARY KEY (device_id, package)) STRICT, WITHOUT ROWID;
CREATE TABLE jobs (
  id INTEGER PRIMARY KEY,
  device_id INTEGER NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
  version_id INTEGER REFERENCES versions(id) ON DELETE SET NULL,
  package TEXT NOT NULL, app_name TEXT NOT NULL,
  version_code INTEGER NOT NULL, version_name TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'pending', message TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL) STRICT;
CREATE INDEX jobs_device ON jobs(device_id, status);
"];

/// SQL list of the states in which a job still has work to do.
pub const OPEN: &str = "('pending','downloading','awaiting_user','installing')";

pub fn open(path: &Path) -> anyhow::Result<Connection> {
    let mut c = Connection::open(path)?;
    c.busy_timeout(std::time::Duration::from_secs(5))?;
    c.pragma_update(None, "journal_mode", "WAL")?;
    c.pragma_update(None, "foreign_keys", true)?;
    let current: i64 = c.pragma_query_value(None, "user_version", |r| r.get(0))?;
    anyhow::ensure!(
        current as usize <= MIGRATIONS.len(),
        "the database was created by a newer FreeMDM version"
    );
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        let tx = c.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", i as i64 + 1)?;
        tx.commit()?;
    }
    Ok(c)
}

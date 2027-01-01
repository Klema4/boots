//! Opens SQLite, runs the migrations and locks the data folder.

use crate::config::Config;
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};
use std::{str::FromStr, time::Duration};

pub async fn init_pool(config: &Config) -> anyhow::Result<SqlitePool> {
    let options = SqliteConnectOptions::from_str(&config.database_url())?
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(Duration::from_secs(5))
        // Safe with WAL: a power cut can lose the last commit but never corrupts the file.
        .synchronous(SqliteSynchronous::Normal)
        .pragma("cache_size", "-16000")
        .pragma("mmap_size", "268435456")
        .pragma("temp_store", "MEMORY")
        .optimize_on_close(true, 400);
    Ok(SqlitePoolOptions::new()
        .max_connections(8)
        .connect_with(options)
        .await?)
}

pub async fn run_migrations(pool: &SqlitePool) -> anyhow::Result<()> {
    sqlx::migrate!("./migrations").run(pool).await?;
    Ok(())
}

/// Keeps a second server away from the same data. Each server announces changes only to its own
/// clients, so devices on different servers would not see each other's messages. The operating
/// system releases the lock when the process ends.
pub fn lock_data_dir(dir: &std::path::Path) -> anyhow::Result<std::fs::File> {
    std::fs::create_dir_all(dir)?;
    let file = std::fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("boots.lock"))?;
    match file.try_lock() {
        Ok(()) => {}
        Err(std::fs::TryLockError::WouldBlock) => anyhow::bail!(
            "Another boots-server already uses {}. Stop it first.",
            dir.display()
        ),
        // Some network file systems have no locks.
        Err(std::fs::TryLockError::Error(e)) => tracing::warn!(%e, "cannot lock the data folder"),
    }
    Ok(file)
}

#[cfg(test)]
mod lock_tests {
    #[test]
    fn one_server_per_data_dir() {
        let dir = std::env::temp_dir().join(uuid::Uuid::now_v7().to_string());
        let first = super::lock_data_dir(&dir).unwrap();
        let second = super::lock_data_dir(&dir).unwrap_err().to_string();
        assert!(second.contains("already uses"), "{second}");
        drop(first);
        super::lock_data_dir(&dir).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }
}

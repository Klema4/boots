//! Dual stdout + size-rotated file logging for `boots-server`.
//!
//! Writes plain-text, ISO-timestamped structured logs to `<BOOTS_DATA_DIR>/logs/boots-server.log`
//! (or `BOOTS_LOG_FILE`, disabled with `BOOTS_LOG_FILE=none`) while keeping stdout intact for
//! `docker logs` and `journalctl`.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

const MAX_LOG_BYTES: u64 = 10 * 1024 * 1024; // 10 MiB per file
const MAX_BACKUPS: usize = 3; // up to ~40 MiB total

pub fn default_log_path(data_dir: &Path) -> Option<PathBuf> {
    if let Ok(raw) = std::env::var("BOOTS_LOG_FILE") {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") || trimmed == "0" {
            return None;
        }
        return Some(PathBuf::from(trimmed));
    }
    Some(data_dir.join("logs").join("boots-server.log"))
}

struct Inner {
    path: PathBuf,
    file: File,
    size: u64,
    max_bytes: u64,
    max_backups: usize,
}

impl Inner {
    fn open(path: PathBuf, max_bytes: u64, max_backups: usize) -> io::Result<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
            }
        }
        let file = open_append(&path)?;
        let size = file.metadata().map(|m| m.len()).unwrap_or(0);
        Ok(Self {
            path,
            file,
            size,
            max_bytes,
            max_backups,
        })
    }

    fn rotate(&mut self) -> io::Result<()> {
        let _ = self.file.flush();
        for idx in (1..=self.max_backups).rev() {
            let dst = backup_path(&self.path, idx);
            if idx == self.max_backups {
                let _ = fs::remove_file(&dst);
            }
            let src = if idx == 1 {
                self.path.clone()
            } else {
                backup_path(&self.path, idx - 1)
            };
            if src.exists() {
                let _ = fs::rename(&src, &dst);
            }
        }
        self.file = open_append(&self.path)?;
        self.size = 0;
        Ok(())
    }
}

fn backup_path(base: &Path, index: usize) -> PathBuf {
    let mut os = base.as_os_str().to_os_string();
    os.push(format!(".{index}"));
    PathBuf::from(os)
}

fn open_append(path: &Path) -> io::Result<File> {
    let mut opts = OpenOptions::new();
    opts.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(path)
}

#[derive(Clone)]
pub struct RotatingFileWriter {
    inner: Arc<Mutex<Inner>>,
}

impl RotatingFileWriter {
    pub fn new(path: PathBuf) -> io::Result<Self> {
        Self::with_limits(path, MAX_LOG_BYTES, MAX_BACKUPS)
    }

    pub fn with_limits(path: PathBuf, max_bytes: u64, max_backups: usize) -> io::Result<Self> {
        Ok(Self {
            inner: Arc::new(Mutex::new(Inner::open(path, max_bytes, max_backups)?)),
        })
    }
}

pub struct RotatingGuard {
    inner: Arc<Mutex<Inner>>,
}

impl Write for RotatingGuard {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard.size + buf.len() as u64 > guard.max_bytes && guard.size > 0 {
            let _ = guard.rotate();
        }
        let written = guard.file.write(buf)?;
        guard.size += written as u64;
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.file.flush()
    }
}

impl<'a> MakeWriter<'a> for RotatingFileWriter {
    type Writer = RotatingGuard;

    fn make_writer(&'a self) -> Self::Writer {
        RotatingGuard {
            inner: Arc::clone(&self.inner),
        }
    }
}

/// Initialize tracing to stdout and (when enabled) a size-rotated plain-text log file.
/// Returns the active log file path if file logging succeeded.
pub fn init(data_dir: &Path) -> Option<PathBuf> {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| "boots_server=info,tower_http=warn".into());

    let log_path = default_log_path(data_dir);
    let file_writer = log_path.as_ref().and_then(|path| {
        match RotatingFileWriter::new(path.clone()) {
            Ok(w) => Some(w),
            Err(err) => {
                eprintln!(
                    "warning: could not open log file {}: {err} (continuing with stdout only)",
                    path.display()
                );
                None
            }
        }
    });

    let active_path = file_writer.as_ref().and(log_path);

    let file_layer = file_writer.map(|writer| {
        tracing_subscriber::fmt::layer()
            .with_ansi(false)
            .with_target(true)
            .with_writer(writer)
    });

    tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer().with_target(true))
        .with(file_layer)
        .init();

    active_path
}

/// Print the last `lines` lines of the server log file.
pub fn print_tail(data_dir: &Path, lines: usize) -> anyhow::Result<()> {
    let Some(path) = default_log_path(data_dir) else {
        println!("File logging is disabled (BOOTS_LOG_FILE=none).");
        return Ok(());
    };
    if !path.exists() {
        println!("No log file yet at {}", path.display());
        return Ok(());
    }
    let content = fs::read_to_string(&path)?;
    let all: Vec<&str> = content.lines().collect();
    let start = all.len().saturating_sub(lines);
    println!("# {} (showing last {} of {} lines)", path.display(), all.len() - start, all.len());
    for line in &all[start..] {
        println!("{line}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotates_log_files_and_caps_backups() {
        let dir = std::env::temp_dir().join(format!("boots-log-test-{}", uuid::Uuid::new_v4()));
        let path = dir.join("logs").join("boots-server.log");
        let writer = RotatingFileWriter::with_limits(path.clone(), 64, 2).unwrap();

        for i in 0..8 {
            let mut g = writer.make_writer();
            writeln!(g, "line-{i:02}: some diagnostic log payload for testing rotation").unwrap();
            g.flush().unwrap();
        }

        assert!(path.exists());
        assert!(backup_path(&path, 1).exists());
        assert!(backup_path(&path, 2).exists());
        assert!(!backup_path(&path, 3).exists());

        let _ = fs::remove_dir_all(&dir);
    }
}

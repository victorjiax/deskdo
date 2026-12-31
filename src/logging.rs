use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tracing_subscriber::fmt::MakeWriter;

pub const LOG_FILE_NAME: &str = "deskdo.log";
const MAX_LOG_BYTES: u64 = 1024 * 1024; // 1 MB per file (keeps <= 2 MB total with .1 backup)

struct RollingFileState {
    path: PathBuf,
    backup_path: PathBuf,
    max_bytes: u64,
    written: u64,
    file: Option<File>,
}

impl RollingFileState {
    fn open(path: PathBuf, max_bytes: u64) -> Self {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let backup_path = PathBuf::from(format!("{}.1", path.display()));
        let existing_len = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let mut state = Self {
            path,
            backup_path,
            max_bytes,
            written: existing_len,
            file: None,
        };
        if state.written >= state.max_bytes {
            state.rotate();
        } else {
            state.file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&state.path)
                .ok();
        }
        state
    }

    fn rotate(&mut self) {
        self.file = None;
        let _ = fs::remove_file(&self.backup_path);
        let _ = fs::rename(&self.path, &self.backup_path);
        self.written = 0;
        self.file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .ok();
    }

    fn write_bytes(&mut self, buf: &[u8]) {
        if self.written.saturating_add(buf.len() as u64) > self.max_bytes && self.written > 0 {
            self.rotate();
        }
        if self.file.is_none() {
            self.file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.path)
                .ok();
        }
        if let Some(ref mut f) = self.file {
            if f.write_all(buf).is_ok() {
                let _ = f.flush();
                self.written = self.written.saturating_add(buf.len() as u64);
            }
        }
    }
}

#[derive(Clone)]
struct RollingLogMakeWriter {
    inner: Arc<Mutex<RollingFileState>>,
}

struct RollingLogGuard {
    inner: Arc<Mutex<RollingFileState>>,
}

impl io::Write for RollingLogGuard {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if let Ok(mut guard) = self.inner.lock() {
            guard.write_bytes(buf);
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if let Ok(mut guard) = self.inner.lock() {
            if let Some(ref mut f) = guard.file {
                let _ = f.flush();
            }
        }
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for RollingLogMakeWriter {
    type Writer = RollingLogGuard;

    fn make_writer(&'a self) -> Self::Writer {
        RollingLogGuard {
            inner: Arc::clone(&self.inner),
        }
    }
}

/// Initializes automatic rolling file logging at `<data_dir>/deskdo.log` (max 1 MB + 1 backup)
/// and installs a panic hook so crashes and hangs are always captured even in Windows GUI mode.
pub fn init_logging(data_dir: &Path) -> PathBuf {
    let log_path = data_dir.join(LOG_FILE_NAME);
    let state = Arc::new(Mutex::new(RollingFileState::open(
        log_path.clone(),
        MAX_LOG_BYTES,
    )));
    let make_writer = RollingLogMakeWriter {
        inner: Arc::clone(&state),
    };

    let max_level = std::env::var("RUST_LOG")
        .ok()
        .map(|v| v.to_ascii_lowercase())
        .map(|v| {
            if v.contains("trace") {
                tracing::level_filters::LevelFilter::TRACE
            } else if v.contains("debug") {
                tracing::level_filters::LevelFilter::DEBUG
            } else if v.contains("error") {
                tracing::level_filters::LevelFilter::ERROR
            } else if v.contains("warn") {
                tracing::level_filters::LevelFilter::WARN
            } else {
                tracing::level_filters::LevelFilter::INFO
            }
        })
        .unwrap_or(tracing::level_filters::LevelFilter::INFO);

    let _ = tracing_subscriber::fmt()
        .with_max_level(max_level)
        .with_ansi(false)
        .with_thread_names(true)
        .with_target(true)
        .with_writer(make_writer)
        .try_init();

    // Capture any unhandled panic into deskdo.log before process abort
    let panic_state = Arc::clone(&state);
    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f");
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".to_string());
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "non-string panic payload".to_string()
        };
        let line = format!("[{now}] PANIC at {loc}: {payload}\n");
        if let Ok(mut guard) = panic_state.lock() {
            guard.write_bytes(line.as_bytes());
        }
        prev_hook(info);
    }));

    log_path
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn rolling_log_writes_and_rotates_cleanly() {
        let dir = std::env::temp_dir().join(format!("deskdo-log-test-{}", Uuid::new_v4()));
        let path = dir.join(LOG_FILE_NAME);
        let mut state = RollingFileState::open(path.clone(), 64);
        state.write_bytes(b"first line of diagnostic output 1234567890\n");
        assert!(path.exists());
        assert!(!state.backup_path.exists());

        // Exceed 64 bytes to trigger rotation
        state.write_bytes(b"second line triggers automatic rotation to .1\n");
        assert!(path.exists());
        assert!(state.backup_path.exists());
        let cur = fs::read_to_string(&path).unwrap();
        let bak = fs::read_to_string(&state.backup_path).unwrap();
        assert!(cur.contains("second line"));
        assert!(bak.contains("first line"));

        let _ = fs::remove_dir_all(dir);
    }
}

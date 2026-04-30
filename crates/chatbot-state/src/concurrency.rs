//! Concurrency and locking utilities for session state.
//!
//! Provides file-level and session-level locking to coordinate concurrent
//! access to session data without data races or stale reads.
//!
//! ## Concurrency Model
//!
//! - **Single writer per file**: Only one process may append to a transcript at a time
//! - **Multiple readers**: Multiple processes may read concurrently ( OS read lock)
//! - **Session locks**: Coordinated access to session metadata
//!
//! ## Locking Hierarchy
//!
//! 1. Transcript lock (flock) - protects JSONL appends
//! 2. Index lock (flock) - protects session_index.json
//! 3. Handles lock (flock) - protects provider handles
//!
//! ## Ordering
//!
//! To avoid deadlocks, always acquire locks in order:
//! 1. Transcript lock (if needed alongside index)
//! 2. Index lock

use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind};
use std::path::PathBuf;
use std::sync::Mutex;

#[cfg(unix)]
const _: () = ();

use crate::error::{Error, Result};

/// Result type for lock operations.
pub type LockResult = std::io::Result<()>;

/// File lock adapter providing shared/exclusive locking via OS-level locks.
pub struct FileLock {
    file: File,
    locked: bool,
}

impl FileLock {
    /// Open a file for locking without affecting its contents.
    pub fn open(path: &PathBuf) -> io::Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;

        Ok(Self {
            file,
            locked: false,
        })
    }

    /// Acquire a shared (read) lock.
    pub fn lock_shared(&mut self) -> LockResult {
        #[cfg(unix)]
        {
            use std::os::unix::io::AsRawFd;
            // LOCK_SH = shared lock, LOCK_NB = non-blocking
            let fd = self.file.as_raw_fd();
            let ret = unsafe { libc::flock(fd, libc::LOCK_SH | libc::LOCK_NB) };
            if ret != 0 {
                return Err(io::Error::last_os_error());
            }
        }
        #[cfg(not(unix))]
        {
            // On non-POSIX, fall back to exclusive lock
            return self.lock_exclusive();
        }
        self.locked = true;
        Ok(())
    }

    /// Acquire an exclusive (write) lock.
    pub fn lock_exclusive(&mut self) -> LockResult {
        #[cfg(unix)]
        {
            use std::os::unix::io::AsRawFd;
            let fd = self.file.as_raw_fd();
            let ret = unsafe { libc::flock(fd, libc::LOCK_EX | libc::LOCK_NB) };
            if ret != 0 {
                return Err(io::Error::last_os_error());
            }
        }
        #[cfg(not(unix))]
        {
            // No equivalent on non-POSIX without third-party crate
            return Err(io::Error::new(
                ErrorKind::Unsupported,
                "file locking not supported on this platform",
            ));
        }
        self.locked = true;
        Ok(())
    }

    /// Release the lock.
    pub fn unlock(&mut self) -> LockResult {
        #[cfg(unix)]
        {
            use std::os::unix::io::AsRawFd;
            let ret = unsafe { libc::flock(self.file.as_raw_fd(), libc::LOCK_UN) };
            if ret != 0 {
                return Err(io::Error::last_os_error());
            }
        }
        self.locked = false;
        Ok(())
    }

    /// Check if currently locked.
    pub fn is_locked(&self) -> bool {
        self.locked
    }

    /// Try to acquire exclusive lock without blocking.
    pub fn try_lock_exclusive(&mut self) -> io::Result<bool> {
        #[cfg(unix)]
        {
            use std::os::unix::io::AsRawFd;
            let ret = unsafe { libc::flock(self.file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
            if ret != 0 {
                let err = io::Error::last_os_error();
                if err.kind() == ErrorKind::WouldBlock {
                    return Ok(false);
                }
                return Err(err);
            }
            self.locked = true;
            Ok(true)
        }
        #[cfg(not(unix))]
        {
            return Err(io::Error::new(
                ErrorKind::Unsupported,
                "file locking not supported on this platform",
            ));
        }
    }

    /// Try to acquire shared lock without blocking.
    pub fn try_lock_shared(&mut self) -> io::Result<bool> {
        #[cfg(unix)]
        {
            use std::os::unix::io::AsRawFd;
            let ret = unsafe { libc::flock(self.file.as_raw_fd(), libc::LOCK_SH | libc::LOCK_NB) };
            if ret != 0 {
                let err = io::Error::last_os_error();
                if err.kind() == ErrorKind::WouldBlock {
                    return Ok(false);
                }
                return Err(err);
            }
            self.locked = true;
            Ok(true)
        }
        #[cfg(not(unix))]
        {
            return Err(io::Error::new(
                ErrorKind::Unsupported,
                "file locking not supported on this platform",
            ));
        }
    }
}

/// Guard that releases lock when dropped.
pub struct LockGuard<'a> {
    lock: &'a mut FileLock,
}

impl<'a> LockGuard<'a> {
    pub fn new(lock: &'a mut FileLock, exclusive: bool) -> io::Result<Self> {
        if exclusive {
            lock.lock_exclusive()?;
        } else {
            lock.lock_shared()?;
        }
        Ok(Self { lock })
    }
}

impl<'a> Drop for LockGuard<'a> {
    fn drop(&mut self) {
        let _ = self.lock.unlock();
    }
}

impl<'a> std::ops::Deref for LockGuard<'a> {
    type Target = File;

    fn deref(&self) -> &Self::Target {
        &self.lock.file
    }
}

impl<'a> std::ops::DerefMut for LockGuard<'a> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.lock.file
    }
}

/// Session-level lock manager for coordinating multi-process access.
pub struct SessionLockManager {
    locks_dir: PathBuf,
}

impl SessionLockManager {
    /// Create a new lock manager with the given locks directory.
    pub fn new(locks_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&locks_dir)
            .map_err(|e| Error::State(format!("Failed to create locks dir: {}", e)))?;
        Ok(Self { locks_dir })
    }

    /// Get lock file path for a session.
    fn lock_path(&self, session_id: &str) -> PathBuf {
        self.locks_dir
            .join("sessions")
            .join(format!("{}.lock", session_id))
    }

    /// Ensure the lock directory exists.
    fn ensure_lock_dir(&self) -> std::io::Result<()> {
        let dir = self.locks_dir.join("sessions");
        std::fs::create_dir_all(dir)
    }

    /// Acquire an exclusive session lock.
    pub fn lock_session(&self, session_id: &str) -> io::Result<FileLock> {
        self.ensure_lock_dir()?;
        let path = self.lock_path(session_id);
        let mut lock = FileLock::open(&path)?;
        lock.lock_exclusive()?;
        Ok(lock)
    }

    /// Try to acquire a session lock without blocking.
    pub fn try_lock_session(&self, session_id: &str) -> io::Result<Option<FileLock>> {
        self.ensure_lock_dir()?;
        let path = self.lock_path(session_id);
        let mut lock = FileLock::open(&path)?;
        if lock.try_lock_exclusive()? {
            Ok(Some(lock))
        } else {
            Ok(None)
        }
    }

    /// Execute a closure while holding an exclusive session lock.
    pub fn with_session_lock<F, T>(&self, session_id: &str, f: F) -> Result<T>
    where
        F: FnOnce() -> Result<T>,
    {
        let mut lock = self.lock_session(session_id)?;
        let result = f()?;
        lock.unlock()?;
        Ok(result)
    }

    /// Get the locks directory path.
    pub fn locks_dir(&self) -> &PathBuf {
        &self.locks_dir
    }
}

/// Read-write lock wrapper using mutex for in-process coordination.
pub struct RwLock<T> {
    inner: Mutex<T>,
}

impl<T> RwLock<T> {
    /// Create a new RwLock with the given initial value.
    pub fn new(value: T) -> Self {
        Self {
            inner: Mutex::new(value),
        }
    }

    /// Read the value (acquires shared lock).
    pub fn read<F, R>(&self, f: F) -> R
    where
        F: FnOnce(&T) -> R,
    {
        let guard = self.inner.lock().unwrap();
        f(&guard)
    }

    /// Write the value (acquires exclusive lock).
    pub fn write<F, R>(&self, f: F) -> R
    where
        F: FnOnce(&mut T) -> R,
    {
        let mut guard = self.inner.lock().unwrap();
        f(&mut guard)
    }
}

/// Synchronized transcript store that coordinates concurrent access.
pub struct SyncTranscriptStore {
    path: PathBuf,
    lock: RwLock<()>,
}

impl SyncTranscriptStore {
    /// Create a new synchronized transcript store.
    pub fn new(path: PathBuf) -> Result<Self> {
        Ok(Self {
            path,
            lock: RwLock::new(()),
        })
    }

    /// Append an event with locking.
    pub fn append(&self, event: &crate::transcript::TranscriptEvent) -> Result<()> {
        self.lock.write(|_| {
            let store = crate::transcript::TranscriptStore::new(self.path.clone())?;
            store.open()?;
            store.append(event)
        })
    }

    /// Read all events with locking.
    pub fn read_all(&self) -> Result<Vec<crate::transcript::TranscriptEvent>> {
        self.lock.read(|_| {
            let store = crate::transcript::TranscriptStore::new(self.path.clone())?;
            store.read_all()
        })
    }

    /// Get the path being managed.
    pub fn path(&self) -> &PathBuf {
        &self.path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn test_file_lock_shared() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("lock_test.txt");
        std::fs::write(&path, "").unwrap();

        let mut lock = FileLock::open(&path).unwrap();
        lock.lock_shared().unwrap();
        assert!(lock.is_locked());
        lock.unlock().unwrap();
        assert!(!lock.is_locked());
    }

    #[test]
    fn test_file_lock_exclusive() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("lock_test.txt");
        std::fs::write(&path, "").unwrap();

        let mut lock = FileLock::open(&path).unwrap();
        lock.lock_exclusive().unwrap();
        assert!(lock.is_locked());
        lock.unlock().unwrap();
        assert!(!lock.is_locked());
    }

    #[test]
    fn test_session_lock_manager() {
        let temp_dir = tempfile::tempdir().unwrap();
        let manager = SessionLockManager::new(temp_dir.path().join("locks")).unwrap();

        let mut lock = manager.lock_session("test-session").unwrap();
        assert!(lock.is_locked());
        lock.unlock().unwrap();
    }

    #[test]
    fn test_try_lock_session_success() {
        let temp_dir = tempfile::tempdir().unwrap();
        let manager = SessionLockManager::new(temp_dir.path().join("locks")).unwrap();

        let lock = manager.try_lock_session("test-session").unwrap();
        assert!(lock.is_some());
        lock.unwrap().unlock().unwrap();
    }

    #[test]
    fn test_with_session_lock() {
        let temp_dir = tempfile::tempdir().unwrap();
        let manager = SessionLockManager::new(temp_dir.path().join("locks")).unwrap();

        let result = manager
            .with_session_lock("test-session", || Ok(42))
            .unwrap();
        assert_eq!(result, 42);
    }

    #[test]
    fn test_rw_lock_read_write() {
        let lock = RwLock::new(42i32);

        let value = lock.read(|v| *v);
        assert_eq!(value, 42);

        let result = lock.write(|v| {
            *v = 100;
            *v * 2
        });
        assert_eq!(result, 200);

        let value = lock.read(|v| *v);
        assert_eq!(value, 100);
    }

    #[test]
    fn test_sync_transcript_store() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("sync_transcript.jsonl");
        std::fs::write(&path, "").unwrap();

        let store = SyncTranscriptStore::new(path.clone()).unwrap();
        store
            .append(&crate::transcript::TranscriptEvent::message(
                "user", "Hello",
            ))
            .unwrap();

        let events = store.read_all().unwrap();
        assert_eq!(events.len(), 1);
    }

    #[test]
    fn test_concurrent_reads() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("concurrent.jsonl");
        std::fs::write(
            &path,
            r#"{"type":"message","timestamp":"2024-01-01T00:00:00Z","role":"user","content":"Hello"}
{"type":"message","timestamp":"2024-01-01T00:00:01Z","role":"assistant","content":"Hi"}
"#,
        )
        .unwrap();

        let _store = SyncTranscriptStore::new(path.clone()).unwrap();

        let handles: Vec<_> = (0..4)
            .map(|_| {
                let store = SyncTranscriptStore::new(path.clone()).unwrap();
                thread::spawn(move || store.read_all().unwrap())
            })
            .collect();

        for handle in handles {
            let events = handle.join().unwrap();
            assert_eq!(events.len(), 2);
        }
    }

    #[test]
    fn test_lock_guard() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("guard_test.txt");
        std::fs::write(&path, "").unwrap();

        let mut lock = FileLock::open(&path).unwrap();
        {
            let _guard = LockGuard::new(&mut lock, true).unwrap();
            // Lock is held here
        }
        // Lock is released here when guard drops
        assert!(!lock.is_locked());
    }

    #[test]
    fn test_try_lock_exclusive_when_already_locked() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("contested.txt");
        std::fs::write(&path, "").unwrap();

        let mut lock1 = FileLock::open(&path).unwrap();
        lock1.lock_exclusive().unwrap();

        let mut lock2 = FileLock::open(&path).unwrap();
        let result = lock2.try_lock_exclusive().unwrap();
        assert!(!result);

        lock1.unlock().unwrap();
    }

    #[test]
    fn test_try_lock_shared_when_unlocked() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("shared.txt");
        std::fs::write(&path, "").unwrap();

        let mut lock = FileLock::open(&path).unwrap();
        let result = lock.try_lock_shared().unwrap();
        assert!(result);
        lock.unlock().unwrap();
    }

    #[test]
    fn test_concurrent_lock_acquisition() {
        use std::sync::Arc;

        let temp_dir = tempfile::tempdir().unwrap();
        let locks_dir = temp_dir.path().join("locks");
        std::fs::create_dir_all(&locks_dir).unwrap();

        let manager = Arc::new(SessionLockManager::new(locks_dir).unwrap());
        let manager2 = manager.clone();

        // First thread acquires lock and holds it
        let handle = thread::spawn(move || {
            let mut lock = manager2.lock_session("shared-session").unwrap();
            thread::sleep(std::time::Duration::from_millis(50));
            lock.unlock().unwrap();
        });

        // Give the other thread a chance to acquire the lock
        thread::sleep(std::time::Duration::from_millis(10));

        // Try to acquire - should fail because lock is already held
        let result = manager.try_lock_session("shared-session").unwrap();
        assert!(result.is_none());

        handle.join().unwrap();
    }
}

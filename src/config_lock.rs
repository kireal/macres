//! Serialize short, local settings updates across app windows and CLI calls.
//! The directory remains stable when a settings file is replaced by rename.
use std::{
    fs::{File, TryLockError},
    io,
    os::unix::fs::OpenOptionsExt,
    path::Path,
    time::{Duration, Instant},
};

pub(crate) struct ConfigLock(File);

impl ConfigLock {
    pub fn acquire(dir: &Path) -> io::Result<Self> {
        // Keep the UI's wait bounded while another window saves settings.
        Self::acquire_for(dir, Duration::from_millis(12))
    }

    pub fn acquire_for(dir: &Path, timeout: Duration) -> io::Result<Self> {
        let file = File::options()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
            .open(dir)?;
        let until = Instant::now() + timeout;
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(Self(file)),
                Err(TryLockError::WouldBlock) if Instant::now() < until => {
                    std::thread::sleep(Duration::from_millis(1));
                }
                Err(err) => return Err(err.into()),
            }
        }
    }
}

impl Drop for ConfigLock {
    fn drop(&mut self) {
        // A concurrently spawning subprocess can briefly share the open
        // description. Release now rather than waiting for its last close.
        let _ = self.0.unlock();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_duplicate_descriptor_does_not_extend_an_edit() {
        let path = std::env::temp_dir().join(format!("mr-lock-{}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        let first = ConfigLock::acquire(&path).unwrap();
        let duplicate = first.0.try_clone().unwrap();
        drop(first);
        let next = ConfigLock::acquire(&path).unwrap();
        drop(duplicate);
        drop(next);
        std::fs::remove_dir(path).unwrap();
    }
}

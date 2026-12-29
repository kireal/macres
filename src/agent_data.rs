//! Shared file and display-label rules for local agent submissions.
use std::{
    fs::{self, File},
    io::{self, ErrorKind, Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};

pub(crate) fn valid_label(s: &str) -> bool {
    !s.trim().is_empty()
        && s.chars().count() <= 120
        && !s.chars().any(|c| {
            c.is_control() || matches!(c, '\u{061c}' | '\u{200b}' | '\u{200e}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
        })
}

pub(crate) fn private(meta: &fs::Metadata) -> bool {
    // SAFETY: geteuid takes no arguments and returns a scalar.
    meta.uid() == unsafe { libc::geteuid() } && meta.mode() & 0o077 == 0
}

fn regular(meta: &fs::Metadata) -> bool {
    private(meta) && meta.is_file() && meta.nlink() == 1
}

pub(crate) fn read(path: &Path, limit: usize) -> io::Result<Option<Vec<u8>>> {
    let file = match File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
    {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        result => result?,
    };
    let meta = file.metadata()?;
    if !regular(&meta) || meta.len() > limit as u64 {
        return Err(ErrorKind::InvalidData.into());
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(ErrorKind::InvalidData.into());
    }
    Ok(Some(bytes))
}

/// Call while holding the parent directory's ConfigLock. Reclaim only our
/// own private staging file if a previous write was interrupted.
pub(crate) fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("json.tmp");
    if let Ok(meta) = tmp.symlink_metadata() {
        if !regular(&meta) {
            return Err(ErrorKind::InvalidData.into());
        }
        fs::remove_file(&tmp)?;
    }
    let mut file = File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = file
        .write_all(bytes)
        .and_then(|_| file.sync_all())
        .and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

//! The only code that moves files. It can never replace an existing file.

use crate::config::split_name;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// Moves `from` to `to`, failing if `to` exists. The check and the move are a
/// single operating system call, so nothing can slip in between.
#[cfg(windows)]
pub fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
    let wide = |p: &Path| -> Vec<u16> { p.as_os_str().encode_wide().chain([0]).collect() };
    let (from, to) = (wide(from), wide(to));
    // SAFETY: both buffers are NUL-terminated and outlive the call.
    // Flags 0: no replacing, and no copy-then-delete across drives.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    fs::hard_link(from, to)?; // Fails if `to` exists; rename() would replace it.
    fs::remove_file(from)
}

/// True if another program has the file open.
#[cfg(windows)]
pub fn in_use(path: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    const ERROR_SHARING_VIOLATION: i32 = 32;
    match fs::OpenOptions::new().read(true).share_mode(0).open(path) {
        Ok(_) => false,
        Err(e) => e.raw_os_error() == Some(ERROR_SHARING_VIOLATION),
    }
}

#[cfg(not(windows))]
pub fn in_use(_path: &Path) -> bool {
    false
}

/// True if the browser has added its "came from the internet" mark. Browsers do
/// that last, after giving the file its final name.
#[cfg(windows)]
pub fn has_web_mark(path: &Path) -> bool {
    let mut mark = path.as_os_str().to_owned();
    mark.push(":Zone.Identifier");
    fs::metadata(mark).is_ok_and(|m| m.len() > 0)
}

#[cfg(not(windows))]
pub fn has_web_mark(_path: &Path) -> bool {
    false
}

/// True if the error means another program has the file open.
pub fn is_in_use_error(e: &io::Error) -> bool {
    cfg!(windows) && e.raw_os_error() == Some(32)
}

/// First free name in `dir`: "a.txt", "a (1).txt", "a (2).txt"...
pub fn free_name(dir: &Path, name: &str) -> io::Result<PathBuf> {
    let (stem, ext) = split_name(name);
    let dot = if stem.len() < name.len() { "." } else { "" };
    for n in 0..10_000 {
        let candidate = match n {
            0 => dir.join(name),
            _ => dir.join(format!("{stem} ({n}){dot}{ext}")),
        };
        match fs::symlink_metadata(&candidate) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(candidate),
            Err(e) => return Err(e),
            Ok(_) => {}
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "too many files with this name",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_new_refuses_to_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        fs::write(&a, "new").unwrap();
        fs::write(&b, "precious").unwrap();
        assert!(move_new(&a, &b).is_err());
        assert_eq!(fs::read_to_string(&a).unwrap(), "new");
        assert_eq!(fs::read_to_string(&b).unwrap(), "precious");
    }
}

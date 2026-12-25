//! Sleeps until something changes in a folder, using no processor time.

use std::{io, path::Path, time::Duration};

#[cfg(windows)]
pub struct FolderWatch(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl FolderWatch {
    pub fn new(folder: &Path) -> io::Result<Self> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::{Foundation::INVALID_HANDLE_VALUE, Storage::FileSystem::*};
        let path: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
        let what =
            FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE;
        // SAFETY: `path` is NUL-terminated and outlives the call.
        let handle = unsafe { FindFirstChangeNotificationW(path.as_ptr(), 0, what) };
        if handle == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(handle))
    }

    /// Returns true if the folder changed, false if `longest` passed first.
    /// Changes made between two calls are remembered, not missed.
    pub fn wait(&self, longest: Duration) -> io::Result<bool> {
        use windows_sys::Win32::{
            Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT},
            Storage::FileSystem::FindNextChangeNotification,
            System::Threading::WaitForSingleObject,
        };
        let ms = longest.as_millis().min(60_000) as u32;
        // SAFETY: the handle is open until `self` is dropped.
        match unsafe { WaitForSingleObject(self.0, ms) } {
            WAIT_TIMEOUT => Ok(false),
            // SAFETY: as above.
            WAIT_OBJECT_0 if unsafe { FindNextChangeNotification(self.0) } != 0 => Ok(true),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

#[cfg(windows)]
impl Drop for FolderWatch {
    fn drop(&mut self) {
        // SAFETY: we own the handle and nothing uses it afterwards.
        unsafe { windows_sys::Win32::Storage::FileSystem::FindCloseChangeNotification(self.0) };
    }
}

/// Elsewhere, check once a second.
#[cfg(not(windows))]
pub struct FolderWatch;

#[cfg(not(windows))]
impl FolderWatch {
    pub fn new(_folder: &Path) -> io::Result<Self> {
        Ok(Self)
    }
    pub fn wait(&self, longest: Duration) -> io::Result<bool> {
        std::thread::sleep(longest.min(Duration::from_secs(1)));
        Ok(true)
    }
}

/// Waits for the next moment worth checking `folder`. The watch in `slot` is
/// opened when needed and reopened if it breaks, such as on an unplugged drive.
pub fn wait_for_change(slot: &mut Option<FolderWatch>, longest: Duration) {
    // Lets a burst of changes finish, and caps how often a busy folder is read.
    const PAUSE: Duration = Duration::from_millis(10);
    match slot.as_ref().map(|w| w.wait(longest)) {
        Some(Ok(_)) => std::thread::sleep(PAUSE),
        Some(Err(_)) | None => {
            *slot = None;
            std::thread::sleep(longest.max(PAUSE));
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::{fs, time::Instant};

    #[test]
    fn wakes_on_change_and_otherwise_sleeps() {
        let dir = tempfile::tempdir().unwrap();
        let watch = FolderWatch::new(dir.path()).unwrap();
        assert!(!watch.wait(Duration::from_millis(50)).unwrap());
        fs::write(dir.path().join("a.part"), "x").unwrap();
        fs::rename(dir.path().join("a.part"), dir.path().join("a")).unwrap();
        let start = Instant::now();
        assert!(watch.wait(Duration::from_secs(10)).unwrap());
        assert!(start.elapsed() < Duration::from_secs(2));
    }
}

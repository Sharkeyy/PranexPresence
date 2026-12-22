use std::io;

const MUTEX_NAME: &str = r"Local\PranexPresence.SingleInstance";

pub struct Guard {
    #[cfg(windows)]
    _handle: std::os::windows::io::OwnedHandle,
}

pub fn acquire() -> io::Result<Option<Guard>> {
    acquire_named(MUTEX_NAME)
}

#[cfg(windows)]
fn acquire_named(name: &str) -> io::Result<Option<Guard>> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::FromRawHandle;
    use std::ptr::null;

    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    let wide: Vec<u16> = OsStr::new(name)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: wide is NUL-terminated UTF-16. Handle ownership is transferred to OwnedHandle below.
    let raw = unsafe { CreateMutexW(null(), 0, wide.as_ptr()) };
    if raw.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: GetLastError immediately follows CreateMutexW on the same thread.
    let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    // SAFETY: raw is a valid, non-null kernel handle returned by CreateMutexW.
    let handle = unsafe { std::os::windows::io::OwnedHandle::from_raw_handle(raw) };
    if already_exists {
        return Ok(None);
    }
    Ok(Some(Guard { _handle: handle }))
}

#[cfg(not(windows))]
fn acquire_named(_name: &str) -> io::Result<Option<Guard>> {
    Ok(Some(Guard {}))
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn named_mutex_prevents_second_instance_until_released() -> io::Result<()> {
        let name = format!(r"Local\PranexPresence.Test.{}", std::process::id());
        let first = acquire_named(&name)?;
        assert!(first.is_some());
        assert!(acquire_named(&name)?.is_none());
        drop(first);
        assert!(acquire_named(&name)?.is_some());
        Ok(())
    }
}

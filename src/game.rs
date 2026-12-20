use std::io;
use std::time::SystemTime;

pub const CLIENT: &str = "PranexWorld-DW3.exe";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Session {
    pub pid: u32,
    pub started: SystemTime,
}

#[cfg(windows)]
pub fn detect() -> io::Result<Option<Session>> {
    windows::find(CLIENT)
}

#[cfg(not(windows))]
pub fn detect() -> io::Result<Option<Session>> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Live-Modus benötigt Windows.",
    ))
}

#[cfg(windows)]
mod windows {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::time::{Duration, UNIX_EPOCH};

    use windows_sys::Win32::{
        Foundation::{ERROR_NO_MORE_FILES, FILETIME, INVALID_HANDLE_VALUE},
        System::{
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
                TH32CS_SNAPPROCESS,
            },
            Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
        },
    };

    use super::*;

    fn matches_executable(name: &[u16], target: &str) -> bool {
        let name = name.split(|&c| c == 0).next().unwrap_or_default();
        name.len() == target.len() && String::from_utf16_lossy(name).eq_ignore_ascii_case(target)
    }

    pub(super) fn find(target: &str) -> io::Result<Option<Session>> {
        // SAFETY: Only the process list is requested. Transfer the valid snapshot to RAII.
        let raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if raw == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: A successful snapshot is a unique CloseHandle-compatible handle.
        let snapshot = unsafe { OwnedHandle::from_raw_handle(raw) };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        // SAFETY: The handle stays open and the sized entry is writable throughout enumeration.
        let mut found = unsafe { Process32FirstW(snapshot.as_raw_handle(), &mut entry) };
        while found != 0 {
            if matches_executable(&entry.szExeFile, target) {
                let pid = entry.th32ProcessID;
                return Ok(Some(Session {
                    pid,
                    started: start_time(pid)?,
                }));
            }
            // SAFETY: Same live snapshot and initialized output as in Process32FirstW.
            found = unsafe { Process32NextW(snapshot.as_raw_handle(), &mut entry) };
        }
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(ERROR_NO_MORE_FILES as i32) {
            Ok(None)
        } else {
            Err(error)
        }
    }

    fn start_time(pid: u32) -> io::Result<SystemTime> {
        // SAFETY: Only query limited process metadata, with no inheritance or memory access.
        let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: OpenProcess returned an owned, non-null handle.
        let process = unsafe { OwnedHandle::from_raw_handle(raw) };
        let [mut start, mut end, mut kernel, mut user] = [FILETIME::default(); 4];
        // SAFETY: All four outputs are valid, distinct and live for this call.
        if unsafe {
            GetProcessTimes(
                process.as_raw_handle(),
                &mut start,
                &mut end,
                &mut kernel,
                &mut user,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        // FILETIME counts 100 ns ticks since 1601-01-01 UTC.
        const UNIX_EPOCH_TICKS: u64 = 116_444_736_000_000_000;
        let ticks = (u64::from(start.dwHighDateTime) << 32) | u64::from(start.dwLowDateTime);
        let elapsed = ticks
            .checked_sub(UNIX_EPOCH_TICKS)
            .ok_or(io::ErrorKind::InvalidData)?;
        Ok(UNIX_EPOCH + Duration::new(elapsed / 10_000_000, (elapsed % 10_000_000) as u32 * 100))
    }

    #[test]
    fn only_the_exact_client_name_starts_a_session() {
        let matches =
            |name: &str| matches_executable(&name.encode_utf16().collect::<Vec<_>>(), CLIENT);
        assert!(matches("PranexWorld-DW3.exe"));
        assert!(matches("PRANEXWORLD-dw3.EXE\0"));
        assert!(!matches("PranexWorld DW3 Launcher.exe"));
        assert!(!matches("PranexWorld-DW3.exe.bak"));
        assert!(!matches("PranexWorld-DW3"));
    }

    #[test]
    fn finds_current_process_with_real_creation_time() -> io::Result<()> {
        let path = std::env::current_exe()?;
        let name = path.file_name().expect("test binary").to_string_lossy();
        let process = find(&name.to_ascii_uppercase())?.expect("running test binary");
        assert_eq!(process.pid, std::process::id());
        assert!(process.started <= SystemTime::now());
        assert_eq!(find(&format!("{name} Launcher"))?, None);
        Ok(())
    }
}

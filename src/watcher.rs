use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::time::SystemTime;

use encoding_rs::{Encoding, UTF_8, UTF_16BE, UTF_16LE, WINDOWS_1252};

use crate::{parser, state::GameState};

const MAX_LINE_BYTES: usize = 64 * 1024;
const CHECKPOINT_BYTES: usize = 128;

#[derive(Default)]
struct Lines {
    encoding: Option<&'static Encoding>,
    pending: Vec<u8>,
    skipping: bool,
}

impl Lines {
    fn push(&mut self, bytes: &[u8], mut on_line: impl FnMut(&str)) {
        self.pending.extend_from_slice(bytes);
        if self.pending.len() < 2 && self.encoding.is_none() {
            return;
        }
        let encoding = *self.encoding.get_or_insert_with(|| {
            Encoding::for_bom(&self.pending).map_or(UTF_8, |(encoding, _)| encoding)
        });
        let newline: &[u8] = if encoding == UTF_16LE {
            b"\n\0"
        } else if encoding == UTF_16BE {
            b"\0\n"
        } else {
            b"\n"
        };

        // Split on complete code units, even if a write ended halfway through one.
        let width = newline.len();
        let mut start = 0;
        for (index, unit) in self.pending.chunks_exact(width).enumerate() {
            if unit != newline {
                continue;
            }
            let end = index * width;
            if !self.skipping && end - start <= MAX_LINE_BYTES {
                let raw = &self.pending[start..end];
                let text = encoding
                    .decode_without_bom_handling_and_without_replacement(raw)
                    .or_else(|| {
                        (encoding == UTF_8).then(|| WINDOWS_1252.decode_without_bom_handling(raw).0)
                    });
                if let Some(line) = text {
                    on_line(line.trim_start_matches('\u{feff}').trim_end_matches('\r'));
                }
            }
            start = end + width;
            self.skipping = false;
        }
        if self.pending.len() - start > MAX_LINE_BYTES {
            self.skipping = true;
            start = self.pending.len() / width * width;
        }
        self.pending.drain(..start);
    }
}

#[derive(Default)]
struct Stream {
    lines: Lines,
    state: GameState,
}

impl Stream {
    fn read(
        &mut self,
        mut reader: impl Read,
        mut report: impl FnMut(&GameState),
    ) -> io::Result<()> {
        let mut buffer = [0; 16 * 1024];
        loop {
            let count = reader.read(&mut buffer)?;
            if count == 0 {
                return Ok(());
            }
            self.lines.push(&buffer[..count], |line| {
                if let Some(event) = parser::parse(line)
                    && self.state.apply(event)
                {
                    report(&self.state);
                }
            });
        }
    }
}

pub fn replay(path: &Path, report: impl FnMut(&GameState)) -> io::Result<()> {
    Stream::default().read(File::open(path)?, report)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct FileId(u64, u64);

#[cfg(windows)]
fn file_id(file: &File) -> io::Result<FileId> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };

    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: File owns the live handle and info is a valid, writable output.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let index = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    Ok(FileId(u64::from(info.dwVolumeSerialNumber), index))
}

#[cfg(unix)]
fn file_id(file: &File) -> io::Result<FileId> {
    use std::os::unix::fs::MetadataExt;
    let metadata = file.metadata()?;
    Ok(FileId(metadata.dev(), metadata.ino()))
}

#[derive(Default)]
pub struct Watcher {
    file_id: Option<FileId>,
    stale: Option<(FileId, u64)>,
    offset: u64,
    checkpoint: Vec<u8>,
    stream: Stream,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Status {
    Waiting,
    Following,
}

impl Watcher {
    /// State after the last poll, including all changes in that batch.
    pub fn state(&self) -> &GameState {
        &self.stream.state
    }

    pub fn poll(
        &mut self,
        path: &Path,
        started: SystemTime,
        mut report: impl FnMut(&GameState),
    ) -> io::Result<Status> {
        // File::open is read-only and shares read, write and delete on Windows.
        // Drop it after each poll, including when rotation is in progress.
        let mut file = match File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                *self = Self::default();
                return Ok(Status::Waiting);
            }
            Err(error) => return Err(error),
        };
        let id = file_id(&file)?;
        let metadata = file.metadata()?;
        let size = metadata.len();
        if self.file_id.is_none() && metadata.modified()? < started {
            // Windows may defer timestamp updates while the writer is open.
            // A size change between polls also confirms activity.
            let previous = self.stale.replace((id, size));
            if previous.is_none() || previous == Some((id, size)) {
                return Ok(Status::Waiting);
            }
        }

        let rebuild = self.file_id != Some(id)
            || size < self.offset
            || !self.matches_checkpoint(&mut file)?;
        if rebuild {
            *self = Self {
                file_id: Some(id),
                ..Self::default()
            };
        } else if size == self.offset {
            return Ok(Status::Following);
        }

        // Stop at the observed end even when the game is still appending.
        file.seek(SeekFrom::Start(self.offset))?;
        let mut appended = (&mut file).take(size - self.offset);
        let read = self.stream.read(&mut appended, |state| {
            if !rebuild {
                report(state);
            }
        });
        if read.is_err() || appended.limit() != 0 {
            *self = Self::default();
            read?;
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.offset = size;
        self.checkpoint
            .resize(size.min(CHECKPOINT_BYTES as u64) as usize, 0);
        file.seek(SeekFrom::Start(size - self.checkpoint.len() as u64))?;
        file.read_exact(&mut self.checkpoint)?;
        if rebuild {
            report(&self.stream.state);
        }
        Ok(Status::Following)
    }

    fn matches_checkpoint(&self, file: &mut File) -> io::Result<bool> {
        // Detect a truncate-and-refill beyond the old offset between two polls.
        let len = self.checkpoint.len();
        let mut buffer = [0; CHECKPOINT_BYTES];
        file.seek(SeekFrom::Start(self.offset - len as u64))?;
        file.read_exact(&mut buffer[..len])?;
        Ok(buffer[..len] == self.checkpoint)
    }
}

#[cfg(test)]
mod tests {
    use std::fs::{self, OpenOptions};
    use std::io::Write;
    use std::time::{Duration, UNIX_EPOCH};

    use super::*;
    use crate::state::{Battle, Outcome};

    #[test]
    fn reconstructs_once_then_processes_only_new_complete_events() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("Player.log");
        fs::write(&path, include_bytes!("../tests/fixtures/session.txt"))?;
        let mut watcher = Watcher::default();
        let mut states = Vec::new();
        watcher.poll(&path, UNIX_EPOCH, |state| states.push(state.clone()))?;
        assert_eq!(states.len(), 1);
        assert_eq!(states[0].battle, Battle::Finished(Outcome::Defeat));
        assert_eq!(states[0].team[0].level, 4);
        let mut writer = OpenOptions::new().append(true).open(&path)?;
        writer.write_all(b"[cartel] East Sector / Forest")?;
        watcher.poll(&path, UNIX_EPOCH, |state| states.push(state.clone()))?;
        watcher.poll(&path, UNIX_EPOCH, |state| states.push(state.clone()))?;
        assert_eq!(states.len(), 1);
        writer.write_all(b" Inn\r\n[pelea] Arena: 0x02 (DEMO)\n")?;
        watcher.poll(&path, UNIX_EPOCH, |state| states.push(state.clone()))?;
        assert_eq!(states.len(), 3);
        assert_eq!(states[1].location.as_ref().unwrap().map, "Forest Inn");
        assert_eq!(
            states[2].battle,
            Battle::Active {
                enemy: None,
                coop: None,
            }
        );
        Ok(())
    }

    #[test]
    fn replacement_is_detected_even_with_identical_size_and_tail() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("Player.log");
        let mut watcher = Watcher::default();
        let tail = "x".repeat(CHECKPOINT_BYTES + 1);
        fs::write(&path, format!("[cartel] Area / Park\n{tail}\n"))?;
        watcher.poll(&path, UNIX_EPOCH, |_| {})?;
        fs::rename(&path, temp.path().join("Player-prev.log"))?;
        fs::write(&path, format!("[cartel] Area / Lake\n{tail}\n"))?;
        watcher.poll(&path, UNIX_EPOCH, |_| {})?;
        assert_eq!(watcher.stream.state.location.unwrap().map, "Lake");
        Ok(())
    }

    #[test]
    fn truncation_refill_and_deletion_clear_cached_data() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("Player.log");
        let mut watcher = Watcher::default();
        fs::write(
            &path,
            "[campo] partida: equipo Veemon Nv 2\n[cartel] Old / Unfinished",
        )?;
        watcher.poll(&path, UNIX_EPOCH, |_| {})?;
        assert_eq!(watcher.stream.state.team.len(), 1);
        fs::write(
            &path,
            "[cartel] East Sector / Forest Inn\n[pelea] Pelea desde el campo: dw3:0x001\n",
        )?;
        watcher.poll(&path, UNIX_EPOCH, |_| {})?;
        assert!(watcher.stream.state.team.is_empty());
        assert_eq!(
            watcher.stream.state.location.as_ref().unwrap().map,
            "Forest Inn"
        );
        fs::write(&path, "")?;
        watcher.poll(&path, UNIX_EPOCH, |_| {})?;
        assert_eq!(watcher.stream.state, GameState::default());
        fs::write(&path, "[cartel] City / Shop\n")?;
        watcher.poll(&path, UNIX_EPOCH, |_| {})?;
        assert!(watcher.stream.state.location.is_some());
        fs::remove_file(&path)?;
        assert_eq!(watcher.poll(&path, UNIX_EPOCH, |_| {})?, Status::Waiting);
        assert_eq!(watcher.stream.state, GameState::default());
        Ok(())
    }

    #[test]
    fn ignores_previous_session_until_activity() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("Player.log");
        let mut watcher = Watcher::default();
        fs::write(&path, "[cartel] Old / Lake\n")?;
        let start = fs::metadata(&path)?.modified()? + Duration::from_secs(60);
        for _ in 0..2 {
            assert_eq!(watcher.poll(&path, start, |_| {})?, Status::Waiting);
            assert_eq!(watcher.stream.state, GameState::default());
        }
        fs::write(&path, "[cartel] New / Central Park\n")?;
        assert_eq!(watcher.poll(&path, start, |_| {})?, Status::Following);
        assert_eq!(watcher.stream.state.location.unwrap().map, "Central Park");
        Ok(())
    }

    #[test]
    fn handles_bytewise_utf8_utf16_and_windows_1252() {
        let text = "[cartel] Area / Café\r\n";
        let unicode = format!("\u{feff}{text}");
        let mut legacy = WINDOWS_1252.encode(text).0.into_owned();
        legacy.extend_from_slice(b"[partial]");
        for bytes in [
            unicode.as_bytes().to_vec(),
            unicode.encode_utf16().flat_map(u16::to_le_bytes).collect(),
            unicode.encode_utf16().flat_map(u16::to_be_bytes).collect(),
            legacy,
        ] {
            let mut lines = Lines::default();
            let mut result = Vec::new();
            for byte in bytes {
                lines.push(&[byte], |line| result.push(line.to_owned()));
            }
            assert_eq!(result, [text.trim_end()]);
        }
    }

    #[test]
    fn drops_oversized_lines_and_resumes_at_next_newline() {
        let mut lines = Lines::default();
        let mut result = Vec::new();
        lines.push(&vec![b'x'; MAX_LINE_BYTES + 1], |line| {
            result.push(line.to_owned())
        });
        assert!(lines.pending.is_empty());
        lines.push(b"[cartel] A / B\n[cartel] C / D\n", |line| {
            result.push(line.to_owned())
        });
        assert_eq!(result, ["[cartel] C / D"]);
    }
}

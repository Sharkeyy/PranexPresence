//! Local Discord RPC v1, using the Windows named pipe transport.
//! https://docs.discord.com/developers/topics/rpc
use std::fs::File;
use std::io::{self, Read, Write};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::i18n::{self, Language};

const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;
const MAX_PAYLOAD: usize = 64 * 1024;
const TIMEOUT: Duration = Duration::from_secs(2);

pub(crate) trait Pipe: Read + Write {
    fn available(&self) -> io::Result<usize>;
}

#[cfg(windows)]
fn open_pipe(lang: Language) -> io::Result<File> {
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_READ_DATA, FILE_WRITE_DATA, SECURITY_IDENTIFICATION,
    };

    for index in 0..10 {
        if let Ok(file) = OpenOptions::new()
            .access_mode(FILE_READ_DATA | FILE_WRITE_DATA)
            .security_qos_flags(SECURITY_IDENTIFICATION)
            .open(format!(r"\\?\pipe\discord-ipc-{index}"))
        {
            return Ok(file);
        }
    }
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        i18n::err_discord_not_found(lang),
    ))
}

#[cfg(windows)]
impl Pipe for File {
    fn available(&self) -> io::Result<usize> {
        use std::{os::windows::io::AsRawHandle, ptr::null_mut};
        use windows_sys::Win32::System::Pipes::PeekNamedPipe;
        let mut count = 0;
        // SAFETY: The pipe stays open. Only the valid byte count output is requested.
        let ok = unsafe {
            PeekNamedPipe(
                self.as_raw_handle(),
                null_mut(),
                0,
                null_mut(),
                &mut count,
                null_mut(),
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(count as usize)
    }
}

#[cfg(not(windows))]
fn open_pipe(_lang: Language) -> io::Result<File> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Discord IPC requires Windows.",
    ))
}

#[cfg(not(windows))]
impl Pipe for File {
    fn available(&self) -> io::Result<usize> {
        Err(io::ErrorKind::Unsupported.into())
    }
}

pub(super) struct Client<P = File> {
    pipe: P,
    nonce: u64,
    lang: Language,
}

impl Client {
    pub fn connect(id: &str, lang: Language) -> io::Result<Self> {
        Self::handshake(open_pipe(lang)?, id, lang)
    }
}

impl<P: Pipe> Client<P> {
    pub(super) fn handshake(pipe: P, id: &str, lang: Language) -> io::Result<Self> {
        let mut client = Self {
            pipe,
            nonce: 0,
            lang,
        };
        client.send(HANDSHAKE, &json!({"v": 1, "client_id": id}))?;
        client.wait_for(None)?;
        Ok(client)
    }

    pub fn set_activity(&mut self, activity: Option<&Value>) -> io::Result<()> {
        self.nonce += 1;
        let nonce = self.nonce.to_string();
        self.send(
            FRAME,
            &json!({
                "cmd": "SET_ACTIVITY",
                "args": { "pid": std::process::id(), "activity": activity },
                "nonce": nonce,
            }),
        )?;
        self.wait_for(Some(&nonce))
    }

    // Check for a disconnected client even while the game state is unchanged.
    pub fn poll(&mut self) -> io::Result<()> {
        if self.pipe.available()? > 0 {
            self.receive(Instant::now() + TIMEOUT)?;
        }
        Ok(())
    }

    fn send(&mut self, opcode: u32, payload: &Value) -> io::Result<()> {
        let bytes = serde_json::to_vec(payload)?;
        let mut packet = Vec::with_capacity(8 + bytes.len());
        packet.extend_from_slice(&opcode.to_le_bytes());
        packet.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        packet.extend_from_slice(&bytes);
        self.pipe.write_all(&packet)
    }

    fn wait_for(&mut self, nonce: Option<&str>) -> io::Result<()> {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let Some(frame) = self.receive(deadline)? else {
                continue;
            };
            let matches = match nonce {
                None => frame["evt"] == "READY" && frame["cmd"] == "DISPATCH",
                Some(expected) => frame["cmd"] == "SET_ACTIVITY" && frame["nonce"] == expected,
            };
            if matches {
                return Ok(());
            }
        }
    }

    fn receive(&mut self, deadline: Instant) -> io::Result<Option<Value>> {
        let mut opcode = [0; 4];
        let mut size = [0; 4];
        self.read_until(&mut opcode, deadline)?;
        self.read_until(&mut size, deadline)?;
        let opcode = u32::from_le_bytes(opcode);
        let size = u32::from_le_bytes(size) as usize;
        if size > MAX_PAYLOAD {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut data = vec![0; size];
        self.read_until(&mut data, deadline)?;
        let frame: Value = serde_json::from_slice(&data).map_err(|_| io::ErrorKind::InvalidData)?;
        // Never log a response. READY includes the signed-in user's profile.
        if opcode == CLOSE || frame["evt"] == "ERROR" {
            let code = frame["code"]
                .as_i64()
                .or_else(|| frame["data"]["code"].as_i64());
            return Err(io::Error::other(match (opcode, code) {
                (CLOSE, Some(4000)) | (FRAME, Some(4007)) => {
                    i18n::err_discord_app_rejected(self.lang).to_owned()
                }
                (_, Some(code)) => i18n::err_discord_rpc_code(self.lang, code),
                (_, None) => i18n::err_discord_closed(self.lang).to_owned(),
            }));
        }
        match opcode {
            FRAME => Ok(Some(frame)),
            PING => {
                self.send(PONG, &frame)?;
                Ok(None)
            }
            PONG => Ok(None),
            _ => Err(io::ErrorKind::InvalidData.into()),
        }
    }

    fn read_until(&mut self, mut buffer: &mut [u8], deadline: Instant) -> io::Result<()> {
        while !buffer.is_empty() {
            if Instant::now() >= deadline {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    i18n::err_discord_timeout(self.lang),
                ));
            }
            let count = self.pipe.available()?.min(buffer.len());
            if count == 0 {
                thread::sleep(Duration::from_millis(15));
                continue;
            }
            self.pipe.read_exact(&mut buffer[..count])?;
            buffer = &mut buffer[count..];
        }
        Ok(())
    }
}

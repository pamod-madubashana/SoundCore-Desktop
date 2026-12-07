//! Single-instance guard + IPC so a second launch can open the UI without a
//! system tray. Unix domain socket under `XDG_RUNTIME_DIR`; the primary
//! process accepts `toggle` and forwards it to the GPUI main thread.

use std::io::{self, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

#[derive(Debug, Clone, Copy)]
pub enum ControlMsg {
    Toggle,
}

static CONTROL_TX: OnceLock<Mutex<Option<Sender<ControlMsg>>>> = OnceLock::new();
static CONTROL_RX: OnceLock<Mutex<Option<Receiver<ControlMsg>>>> = OnceLock::new();

fn socket_path() -> PathBuf {
    if let Some(dir) = dirs::runtime_dir() {
        return dir.join("soundcore-desktop.sock");
    }
    let uid = dirs::home_dir()
        .and_then(|h| std::fs::metadata(h).ok())
        .map(|m| m.uid())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("soundcore-desktop-{uid}.sock"))
}

/// Returns `Ok(false)` when another instance is already running (toggle was
/// sent); the caller must exit. `Ok(true)` means this process is primary.
pub fn init() -> io::Result<bool> {
    let (tx, rx) = mpsc::channel();
    let _ = CONTROL_TX.set(Mutex::new(Some(tx)));
    let _ = CONTROL_RX.set(Mutex::new(Some(rx)));

    let path = socket_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let listener = match UnixListener::bind(&path) {
        Ok(l) => l,
        Err(err) if err.kind() == io::ErrorKind::AddrInUse => {
            match UnixStream::connect(&path) {
                Ok(mut stream) => {
                    let _ = stream.write_all(b"toggle\n");
                    let mut buf = [0u8; 8];
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                    let _ = stream.read(&mut buf);
                    tracing::info!("another instance is running; sent toggle");
                    return Ok(false);
                }
                Err(_) => {
                    // Stale socket left by a crashed primary.
                    let _ = std::fs::remove_file(&path);
                    UnixListener::bind(&path).map_err(|err| {
                        io::Error::new(err.kind(), format!("bind {}: {err}", path.display()))
                    })?
                }
            }
        }
        Err(err) => {
            return Err(io::Error::new(
                err.kind(),
                format!("bind {}: {err}", path.display()),
            ));
        }
    };

    std::thread::Builder::new()
        .name("single-instance".into())
        .spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut buf = [0u8; 64];
                let n = stream.read(&mut buf).unwrap_or(0);
                if buf[..n].eq_ignore_ascii_case(b"toggle") {
                    if let Some(cell) = CONTROL_TX.get()
                        && let Ok(guard) = cell.lock()
                        && let Some(tx) = guard.as_ref()
                    {
                        let _ = tx.send(ControlMsg::Toggle);
                    }
                    let _ = stream.write_all(b"ok");
                }
            }
        })
        .map_err(|err| io::Error::other(err.to_string()))?;

    Ok(true)
}

/// Drain pending IPC messages without blocking. Called from a GPUI poll loop.
pub fn try_recv() -> impl Iterator<Item = ControlMsg> {
    struct Drain(Vec<ControlMsg>);
    impl Iterator for Drain {
        type Item = ControlMsg;
        fn next(&mut self) -> Option<ControlMsg> {
            self.0.pop()
        }
    }

    let mut out = Vec::new();
    if let Some(cell) = CONTROL_RX.get()
        && let Ok(guard) = cell.lock()
        && let Some(rx) = guard.as_ref()
    {
        while let Ok(msg) = rx.try_recv() {
            out.push(msg);
        }
    }
    Drain(out)
}

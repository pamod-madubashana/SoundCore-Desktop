//! Single-instance guard + IPC so a second launch can open the running
//! instance's UI instead of starting a new process. Linux: Unix domain
//! socket under `XDG_RUNTIME_DIR`. Windows: a named mutex (existence =
//! primary) plus a named auto-reset event the secondary sets to request a
//! show. The instance key is the executable file stem, so a renamed copy
//! (e.g. for A/B comparison) is a separate instance by design.

#[cfg(target_os = "linux")]
use std::io::{self, Read, Write};
#[cfg(target_os = "linux")]
use std::os::unix::fs::MetadataExt;
#[cfg(target_os = "linux")]
use std::os::unix::net::{UnixListener, UnixStream};
#[cfg(target_os = "linux")]
use std::path::PathBuf;
#[cfg(target_os = "linux")]
use std::sync::mpsc::{self, Receiver, Sender};
#[cfg(target_os = "linux")]
use std::sync::{Mutex, OnceLock};
#[cfg(target_os = "linux")]
use std::time::Duration;

#[derive(Debug, Clone, Copy)]
pub enum ControlMsg {
    Toggle,
}

#[cfg(target_os = "linux")]
static CONTROL_TX: OnceLock<Mutex<Option<Sender<ControlMsg>>>> = OnceLock::new();
#[cfg(target_os = "linux")]
static CONTROL_RX: OnceLock<Mutex<Option<Receiver<ControlMsg>>>> = OnceLock::new();

#[cfg(target_os = "linux")]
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
#[cfg(target_os = "linux")]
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
#[cfg(target_os = "linux")]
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

// ---- Windows: named mutex + auto-reset event (session-local namespace) ----

#[cfg(windows)]
static SHOW_PENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Keeps the primary's mutex/event handles open for the process lifetime.
#[cfg(windows)]
static PRIMARY_HANDLES: std::sync::OnceLock<(usize, usize)> = std::sync::OnceLock::new();

/// Instance key from the executable file stem (lowercased, non-alphanumerics
/// collapsed to '-'): `SoundCore-Desktop.exe` -> `soundcore-desktop`. A
/// renamed copy gets a different key and can run side-by-side (comparison
/// testing), while the normal binary name is strictly single-instance.
#[cfg(windows)]
fn instance_id() -> String {
    let stem = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "soundcore-desktop".into());
    stem.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect()
}

#[cfg(windows)]
fn wide(name: &str) -> Vec<u16> {
    format!("{name}\0").encode_utf16().collect()
}

/// Returns `Ok(false)` when another instance (same executable name) is
/// already running — after signaling it to show its window; the caller must
/// exit. `Ok(true)` means this process is the primary.
#[cfg(windows)]
pub fn init() -> std::io::Result<bool> {
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0,
    };
    use windows::Win32::System::Threading::{
        CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, OpenEventW, SetEvent, WaitForSingleObject,
    };
    use windows::core::PCWSTR;

    let id = instance_id();
    let mutex_name = wide(&format!("Local\\SoundCore-Desktop-{id}"));
    let event_name = wide(&format!("Local\\SoundCore-Desktop-{id}-Show"));

    let mutex = unsafe { CreateMutexW(None, false.into(), PCWSTR(mutex_name.as_ptr())) }
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        // Secondary: ask the primary to show its window, then exit. The
        // primary creates the event right after the mutex, so retry briefly.
        let _ = unsafe { CloseHandle(mutex) };
        for _ in 0..20 {
            match unsafe {
                OpenEventW(
                    EVENT_MODIFY_STATE,
                    false.into(),
                    PCWSTR(event_name.as_ptr()),
                )
            } {
                Ok(ev) => {
                    let _ = unsafe { SetEvent(ev) };
                    let _ = unsafe { CloseHandle(ev) };
                    tracing::info!("another instance is running; sent show signal");
                    return Ok(false);
                }
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(50)),
            }
        }
        tracing::warn!("primary instance found but its show event never appeared");
        return Ok(false);
    }

    let event = unsafe {
        CreateEventW(
            None,
            false.into(),
            false.into(),
            PCWSTR(event_name.as_ptr()),
        )
    }
    .map_err(|e| std::io::Error::other(e.to_string()))?;
    let _ = PRIMARY_HANDLES.set((mutex.0 as usize, event.0 as usize));

    // Waiter thread: each SetEvent from a secondary launch flips the pending
    // flag the GPUI poll loop drains. Handles are intentionally leaked
    // (kept in PRIMARY_HANDLES) for the process lifetime.
    let event_usize = event.0 as usize;
    std::thread::Builder::new()
        .name("single-instance-show".into())
        .spawn(move || {
            let ev = HANDLE(event_usize as *mut std::ffi::c_void);
            loop {
                if unsafe { WaitForSingleObject(ev, u32::MAX) } != WAIT_OBJECT_0 {
                    break;
                }
                SHOW_PENDING.store(true, std::sync::atomic::Ordering::SeqCst);
            }
        })
        .map_err(|e| std::io::Error::other(e.to_string()))?;

    Ok(true)
}

/// Drain pending show requests without blocking. Called from a GPUI poll loop.
#[cfg(windows)]
pub fn try_recv() -> impl Iterator<Item = ControlMsg> {
    struct Drain(Vec<ControlMsg>);
    impl Iterator for Drain {
        type Item = ControlMsg;
        fn next(&mut self) -> Option<ControlMsg> {
            self.0.pop()
        }
    }

    let out = if SHOW_PENDING.swap(false, std::sync::atomic::Ordering::SeqCst) {
        vec![ControlMsg::Toggle]
    } else {
        Vec::new()
    };
    Drain(out)
}

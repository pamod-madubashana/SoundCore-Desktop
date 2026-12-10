//! Display-backend selection for Wayland sessions.
//!
//! A Wayland toplevel is placed by the compositor, so the popup's bottom-right
//! position only holds when either the compositor implements
//! `zwlr_layer_shell_v1` (the client anchors the surface itself) or the window
//! is an X11 client under XWayland (the bounds are honored). Both are decided
//! before `Application::run`, because gpui picks its display backend once, at
//! connect time.

use std::os::unix::net::UnixStream;
use std::path::PathBuf;

use gpui::{Application, GraphicalEnvironment, WindowingRequest};
use wayland_client::{
    Connection, Dispatch, QueueHandle,
    globals::{GlobalListContents, registry_queue_init},
    protocol::wl_registry::{self, WlRegistry},
};

use crate::platform::shell;

struct RegistryProbe;

impl Dispatch<WlRegistry, GlobalListContents> for RegistryProbe {
    fn event(
        _state: &mut Self,
        _proxy: &WlRegistry,
        _event: wl_registry::Event,
        _data: &GlobalListContents,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

/// `WAYLAND_DISPLAY` as the socket path it names. `None` when unset: an
/// inherited `WAYLAND_SOCKET` is left alone, since gpui consumes it for its own
/// connection.
fn wayland_socket_path() -> Option<PathBuf> {
    let name = std::env::var_os("WAYLAND_DISPLAY")?;
    if name.is_empty() {
        return None;
    }
    let path = PathBuf::from(name);
    if path.is_absolute() {
        return Some(path);
    }
    let runtime_dir = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    if !runtime_dir.is_absolute() {
        return None;
    }
    Some(runtime_dir.join(path))
}

/// `Some(supported)` when the compositor answers, `None` when it can't be
/// reached at all.
fn probe_layer_shell() -> Option<bool> {
    let stream = UnixStream::connect(wayland_socket_path()?).ok()?;
    let connection = Connection::from_socket(stream).ok()?;
    let (globals, _queue) = registry_queue_init::<RegistryProbe>(&connection).ok()?;
    Some(globals.contents().with_list(|list| {
        list.iter()
            .any(|global| global.interface == "zwlr_layer_shell_v1")
    }))
}

/// Picks the display backend that can place the popup, and records whether
/// layer-shell is available for it. No-op outside a Wayland session.
pub fn choose_backend(application: Application) -> Application {
    let on_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty());
    if !on_wayland {
        return application;
    }
    match probe_layer_shell() {
        Some(true) => {
            shell::set_layer_shell_enabled(true);
            tracing::info!("compositor supports layer-shell; anchoring the popup bottom-right");
            application
        }
        Some(false) => {
            let on_x11 = std::env::var_os("DISPLAY").is_some_and(|name| !name.is_empty());
            if !on_x11 {
                tracing::warn!(
                    "no layer-shell and no X11 display; the popup will be placed by the compositor"
                );
                return application;
            }
            let mut environment = GraphicalEnvironment::detect();
            environment.wayland_display = None;
            tracing::info!("no layer-shell; running on XWayland so the popup can be placed");
            application.with_windowing(WindowingRequest::Windowed(environment))
        }
        None => {
            tracing::warn!("could not probe the Wayland registry; keeping the default backend");
            application
        }
    }
}

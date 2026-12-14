//! SoundCore-Desktop (GPUI shell). The tray + popup UI is Rust in `src/ui`;
//! this file bridges it to the background worker that talks to devices via OpenSCQ30.
// Hide the console window in release builds (it's a tray app). Keep it in debug for logs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod device;
mod platform;
mod services;

pub mod ui;

use config::autostart;
use device::images as device_images;
use platform::shell;
use services::{updater, worker};

pub use services::updater::{UpdateInfo, UpdateProgress};

use std::{
    path::PathBuf,
    str::FromStr,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use config::Config;
use gpui::{
    App, Window, WindowBackgroundAppearance, WindowBounds, WindowKind, WindowOptions, point,
    prelude::*, px, size,
};
use macaddr::MacAddr6;
use serde::Serialize;
use services::worker::{Command, WorkerHandle};
use soundcore_protocol::analysis::CapturedFrameDto;
use soundcore_protocol::vendor::{
    DeviceModel,
    settings::{Setting, SettingId},
};
use tray_icon::{
    Icon, TrayIconBuilder,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};

const AUTO_HIDE_ARM_DELAY: Duration = Duration::from_millis(750);
const NOTIFICATION_DURATION: Duration = Duration::from_millis(3200);
const NOTIFICATION_W: f32 = 360.0;
const NOTIFICATION_H: f32 = 110.0;

#[cfg(all(windows, feature = "hot-reload"))]
fn fix_redirect_thunks() {
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn VirtualProtect(
            lpaddress: *mut c_void,
            dwsize: usize,
            flnewprotect: u32,
            lpfloldprotect: *mut u32,
        ) -> i32;
        fn GetModuleHandleW(lpmodulename: *const u16) -> *mut c_void;
        fn GetModuleHandleExW(
            dwflags: u32,
            lpmodulename: *const c_void,
            phmodule: *mut *mut c_void,
        ) -> i32;
    }

    const PAGE_EXECUTE_READWRITE: u32 = 0x40;
    const FROM_ADDRESS: u32 = 0x4;
    const UNCHANGED_REFCOUNT: u32 = 0x2;

    unsafe fn image_size(base: *const c_void) -> u64 {
        unsafe {
            let b = base as *const u8;
            if std::ptr::read_unaligned(b) != b'M' || std::ptr::read_unaligned(b.add(1)) != b'Z' {
                return 0;
            }
            let e_lfanew = std::ptr::read_unaligned(b.add(0x3c).cast::<u32>()) as usize;
            let opt = b.add(e_lfanew + 4 + 20);
            std::ptr::read_unaligned(opt.add(56).cast::<u32>()) as u64
        }
    }

    let jt = match unsafe { gpui::subsecond::get_jump_table() } {
        Some(jt) => jt,
        None => return,
    };
    let dll_addr = jt.map.values().next().copied().unwrap_or(0) as *const c_void;
    let mut dll_mod = std::ptr::null_mut();
    let exe_mod = unsafe { GetModuleHandleW(std::ptr::null()) };
    let ok =
        unsafe { GetModuleHandleExW(FROM_ADDRESS | UNCHANGED_REFCOUNT, dll_addr, &mut dll_mod) }
            != 0;
    if !ok || dll_mod.is_null() || exe_mod.is_null() {
        tracing::warn!("hotreload: could not resolve patch DLL / EXE modules");
        return;
    }

    let dll_lo = dll_mod as u64;
    let dll_hi = dll_lo.wrapping_add(unsafe { image_size(dll_mod) });
    let exe_lo = exe_mod as u64;
    let exe_hi = exe_lo.wrapping_add(unsafe { image_size(exe_mod) });

    let mut fixed = 0usize;
    let mut p = dll_lo;
    while p + 12 <= dll_hi {
        let bytes = unsafe { std::slice::from_raw_parts(p as *const u8, 12) };
        // mov rax, imm64 (48 b8 ..) ; jmp rax (ff e0)
        if bytes[0] == 0x48 && bytes[1] == 0xb8 && bytes[10] == 0xff && bytes[11] == 0xe0 {
            let target = u64::from_le_bytes(bytes[2..10].try_into().unwrap());
            if (exe_lo..exe_hi).contains(&target) {
                let mut old_prot = 0u32;
                if unsafe {
                    VirtualProtect(p as *mut c_void, 14, PAGE_EXECUTE_READWRITE, &mut old_prot)
                } != 0
                {
                    let t = target.to_le_bytes();
                    // mov r11, imm64 ; jmp r11  (+NOP)
                    let patch: [u8; 14] = [
                        0x49, 0xbb, t[0], t[1], t[2], t[3], t[4], t[5], t[6], t[7], 0x41, 0xff,
                        0xe3, 0x90,
                    ];
                    unsafe {
                        std::ptr::copy_nonoverlapping(patch.as_ptr(), p as *mut u8, patch.len());
                        let mut tmp = 0u32;
                        VirtualProtect(p as *mut c_void, 14, old_prot, &mut tmp);
                    }
                    fixed += 1;
                }
            }
        }
        p += 1;
    }
    tracing::info!("hotreload: fixed {fixed} redirect thunks");
}

// ---- shared app state ----

pub struct AppState {
    pub worker: WorkerHandle,
    pub config: Mutex<Config>,
    pub config_path: PathBuf,
    pub pending_notification: Mutex<Option<PendingNotification>>,
    pub show_epoch: AtomicU64,
    pub auto_hide_armed: AtomicBool,
    /// Latest update progress for the UI to poll (set by `start_update`).
    pub update_progress: Mutex<Option<updater::UpdateProgress>>,
    /// Runtime for async commands (bluetooth status, update check/download).
    pub runtime: tokio::runtime::Runtime,
    /// Whether the main window is currently on screen. The app-level
    /// connection watcher uses it to toast connect/disconnect only while the
    /// window is gone (destroyed on hide); the visible RootView toasts itself.
    pub window_visible: AtomicBool,
}

/// Process-wide state, set once in `run()`. Tray callbacks and UI poll loops
/// read this; GPUI contexts are not `Send`, so we never store them here.
static STATE: OnceLock<Arc<AppState>> = OnceLock::new();

pub fn state() -> &'static Arc<AppState> {
    STATE.get().expect("AppState not initialized")
}

/// Main window handle, set after `open_window`. Tray toggle / hide commands
/// drive show/hide through this.
static MAIN_WINDOW: OnceLock<Mutex<Option<gpui::WindowHandle<ui::RootView>>>> = OnceLock::new();

fn main_window() -> &'static Mutex<Option<gpui::WindowHandle<ui::RootView>>> {
    MAIN_WINDOW.get_or_init(|| Mutex::new(None))
}

static NOTIFICATION_WINDOW: OnceLock<
    Mutex<Option<gpui::WindowHandle<ui::notification::NotificationView>>>,
> = OnceLock::new();
static NOTIFICATION_EPOCH: AtomicU64 = AtomicU64::new(0);

fn notification_window()
-> &'static Mutex<Option<gpui::WindowHandle<ui::notification::NotificationView>>> {
    NOTIFICATION_WINDOW.get_or_init(|| Mutex::new(None))
}

/// Single write path for window visibility: the GPUI watcher reads
/// `AppState::window_visible`, the worker's poll cadence reads its mirror in
/// `SharedState`.
fn set_window_visible(visible: bool) {
    let st = state();
    st.window_visible.store(visible, Ordering::SeqCst);
    st.worker.state.ui_visible.store(visible, Ordering::SeqCst);
}

fn cancel_pending_hide() {
    let st = state();
    st.show_epoch.fetch_add(1, Ordering::SeqCst);
    st.auto_hide_armed.store(false, Ordering::SeqCst);
}

#[derive(Clone, Serialize)]
pub struct PendingNotification {
    pub name: String,
    /// Shared data URL (base64 PNG cached per model/color) — cloning is a
    /// refcount bump, not a ~300 KB string copy per poll/render.
    pub image: Option<Arc<str>>,
    pub status: String,
    pub battery: Option<BatteryInfo>,
}

#[derive(Clone, Serialize)]
pub struct BatteryInfo {
    pub left: Option<i32>,
    pub right: Option<i32>,
    pub combined: Option<i32>,
    pub case: Option<i32>,
}

// ---- DTOs sent to the UI ----

#[derive(Clone, Serialize)]
pub struct DeviceStateDto {
    pub name: String,
    pub mac_address: String,
    pub model: String,
    pub poll_seconds: u64,
    pub apply_delay_seconds: u64,
    pub connected: bool,
    pub message: String,
    /// Shared data URL (see `PendingNotification::image`).
    pub image: Option<Arc<str>>,
    pub color: Option<String>,
    pub categories: Vec<CategoryDto>,
    pub capabilities: Option<soundcore_protocol::DeviceCapabilities>,
    pub profile_ids: Vec<String>,
    pub battery_left: Option<i32>,
    pub battery_right: Option<i32>,
    pub battery_combined: Option<i32>,
    pub battery_case: Option<i32>,
}

#[derive(Clone, PartialEq, Serialize)]
pub struct CategoryDto {
    pub id: String,
    pub settings: Vec<SettingDto>,
}

#[derive(Clone, PartialEq, Serialize)]
pub struct SettingDto {
    pub id: String,
    #[serde(flatten)]
    pub setting: Setting,
}

#[derive(Clone, Serialize)]
pub struct ScanDto {
    pub scanning: bool,
    pub results: Vec<ScanItemDto>,
}

#[derive(Clone, Serialize)]
pub struct ScanItemDto {
    pub name: String,
    pub mac_address: String,
}

#[derive(Clone, Serialize)]
pub struct EqPresetDto {
    pub id: i64,
    pub name: String,
    pub bands: String,
    pub model: String,
}

fn build_categories(snapshot: &worker::Snapshot) -> Vec<CategoryDto> {
    snapshot
        .iter()
        .map(|(cat, settings)| CategoryDto {
            id: cat.to_string(),
            settings: settings
                .iter()
                .map(|(id, setting)| SettingDto {
                    id: id.to_string(),
                    setting: setting.clone(),
                })
                .collect(),
        })
        .collect()
}

// ---- command implementations (plain functions over AppState) ----

fn battery_pct_from_setting(setting: &Setting) -> Option<i32> {
    if let Setting::Information {
        translated_value,
        value,
        ..
    } = setting
    {
        if let Some(stripped) = translated_value.trim().strip_suffix('%') {
            if let Ok(n) = stripped.trim().parse::<i32>() {
                return Some(n.min(100));
            }
        }
        if let Some((num, den)) = value.split_once('/') {
            let a: i32 = num.trim().parse().ok()?;
            let b: i32 = den.trim().parse().ok()?;
            if b <= 1 {
                return Some(100);
            }
            return Some((a * 100 / b).min(100));
        }
        if let Ok(n) = value.trim().parse::<i32>() {
            return Some(n.min(100));
        }
    }
    None
}

fn extract_battery_from_snapshot(
    snapshot: &worker::Snapshot,
) -> (Option<i32>, Option<i32>, Option<i32>, Option<i32>) {
    let mut left = None;
    let mut right = None;
    let mut combined = None;
    let mut case = None;
    for (_cat, settings) in snapshot {
        for (id, setting) in settings {
            // Match the enum directly: `id.to_string()` allocated a String for
            // every setting on every 900ms poll.
            match id {
                SettingId::BatteryLevelLeft => left = battery_pct_from_setting(setting),
                SettingId::BatteryLevelRight => right = battery_pct_from_setting(setting),
                SettingId::BatteryLevel => combined = battery_pct_from_setting(setting),
                SettingId::CaseBatteryLevel => case = battery_pct_from_setting(setting),
                _ => {}
            }
        }
    }
    (left, right, combined, case)
}

pub fn get_models() -> Vec<String> {
    use strum::VariantArray;
    DeviceModel::VARIANTS
        .iter()
        .map(|m| m.to_string())
        .collect()
}

pub fn get_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Resolve a device's display image as a shared data URL. Bundled/downloaded
/// images are cached by (model, color) inside `device::images`, so per-poll
/// resolution is a hash lookup + `Arc` clone instead of a fresh base64 encode
/// of a ~200 KB PNG every 900ms.
fn resolve_device_image(d: &config::DeviceConfig) -> Option<Arc<str>> {
    if let Some(custom) = &d.image {
        return Some(Arc::<str>::from(custom.as_str()));
    }
    let color = d.color.as_deref().unwrap_or("1");
    device_images::image_url_arc(&d.model, color)
}

/// Strip a leading "soundcore " prefix (preserving the original casing of the
/// remainder); fall back to the model when the name is empty. Shared by the
/// DTO path (`ui::data::display_device_name`) and the connection watcher.
pub fn display_device_name(raw: &str, model: &str) -> String {
    let n = raw.trim();
    let lower = n.to_lowercase();
    if let Some(rest) = lower.strip_prefix("soundcore ") {
        let skip = n.len() - rest.len();
        n[skip..].trim().to_string()
    } else if n.is_empty() {
        model.to_string()
    } else {
        n.to_string()
    }
}

pub fn get_states(state: &AppState) -> Vec<DeviceStateDto> {
    // Clone only the device list (not the whole Config incl. EQ presets) —
    // this runs on every UI poll.
    let mut devices = state.config.lock().unwrap().devices.clone();
    config::sort_devices_by_recency(&mut devices);
    let map = state.worker.state.devices.lock().unwrap();
    devices
        .iter()
        .map(|d| {
            let live = MacAddr6::from_str(d.mac_address.trim())
                .ok()
                .and_then(|m| map.get(&m));
            let (connected, message, categories, capabilities, battery) = match live {
                Some(s) => {
                    let cats = s
                        .snapshot
                        .as_ref()
                        .map(build_categories)
                        .unwrap_or_default();
                    let bat = s
                        .snapshot
                        .as_ref()
                        .map(extract_battery_from_snapshot)
                        .unwrap_or((None, None, None, None));
                    (
                        s.connected,
                        s.message.clone(),
                        cats,
                        s.capabilities.clone(),
                        bat,
                    )
                }
                None => (
                    false,
                    String::new(),
                    Vec::new(),
                    None,
                    (None, None, None, None),
                ),
            };
            DeviceStateDto {
                name: d.name.clone(),
                mac_address: d.mac_address.clone(),
                model: d.model.clone(),
                poll_seconds: d.poll_seconds,
                apply_delay_seconds: d.apply_delay_seconds,
                connected,
                message,
                image: resolve_device_image(d),
                color: d.color.clone(),
                categories,
                capabilities,
                profile_ids: d.profile.iter().map(|e| e.id.clone()).collect(),
                battery_left: battery.0,
                battery_right: battery.1,
                battery_combined: battery.2,
                battery_case: battery.3,
            }
        })
        .collect()
}

/// Minimal per-device connection snapshot for the app-level watcher: no
/// category clones, no settings serialization — just identity, connection,
/// battery, and the shared image URL.
#[derive(Clone)]
#[allow(dead_code)] // `connected` is informational; the watcher keys off OS state
struct LightDevice {
    mac: String,
    name: String,
    image: Option<Arc<str>>,
    connected: bool,
    battery: (Option<i32>, Option<i32>, Option<i32>, Option<i32>),
}

fn light_devices(state: &AppState) -> Vec<LightDevice> {
    let devices = state.config.lock().unwrap().devices.clone();
    let map = state.worker.state.devices.lock().unwrap();
    devices
        .iter()
        .map(|d| {
            let live = MacAddr6::from_str(d.mac_address.trim())
                .ok()
                .and_then(|m| map.get(&m));
            match live {
                Some(s) => LightDevice {
                    mac: d.mac_address.clone(),
                    name: display_device_name(&d.name, &d.model),
                    image: resolve_device_image(d),
                    connected: s.connected,
                    battery: s
                        .snapshot
                        .as_ref()
                        .map(extract_battery_from_snapshot)
                        .unwrap_or((None, None, None, None)),
                },
                None => LightDevice {
                    mac: d.mac_address.clone(),
                    name: display_device_name(&d.name, &d.model),
                    image: resolve_device_image(d),
                    connected: false,
                    battery: (None, None, None, None),
                },
            }
        })
        .collect()
}

/// Per-device OS-level connectivity (cached Bluetooth device list — no
/// signals sent to the device) paired with the light snapshot used for toast
/// name/image/battery. The blocking OS probe runs on GPUI's background
/// executor, never the main thread.
async fn os_state_map(
    executor: &gpui::BackgroundExecutor,
) -> std::collections::HashMap<String, (bool, LightDevice)> {
    use std::collections::HashMap;
    let devices_cfg = state().config.lock().unwrap().devices.clone();
    let lights: HashMap<String, LightDevice> = light_devices(state())
        .into_iter()
        .map(|d| (d.mac.clone(), d))
        .collect();
    executor
        .spawn(async move {
            let mut map: HashMap<String, (bool, LightDevice)> = HashMap::new();
            for d in &devices_cfg {
                if let Ok(mac) = MacAddr6::from_str(d.mac_address.trim()) {
                    let conn = worker::os_connected_blocking(mac);
                    if let Some(light) = lights.get(&d.mac_address) {
                        map.insert(d.mac_address.clone(), (conn, light.clone()));
                    }
                }
            }
            map
        })
        .await
}

/// Toasts connect/disconnect while the main window is not on screen.
///
/// The window now exists only while visible (created on show, destroyed on
/// hide — see `show_window_now`/`hide_window_now`), so the RootView poll that
/// used to detect these changes is gone while hidden. Connectivity here is
/// OS-level only (`os_connected_blocking`, cached device list — no Bluetooth
/// signals to the device), checked once per 5 minutes while hidden. While
/// the window is visible this watcher only keeps its baseline in sync,
/// silently: the RootView's own diff owns toasts then.
fn spawn_connection_watcher(cx: &mut App) {
    use std::collections::HashMap;
    cx.spawn(async move |cx| {
        let mut prev: HashMap<String, (bool, LightDevice)> =
            os_state_map(cx.background_executor()).await;
        let mut was_visible = state().window_visible.load(Ordering::SeqCst);
        loop {
            // Sleep in 5s slices up to the 5-minute cadence, waking early on
            // a visibility flip so the baseline resyncs promptly on hide/show.
            let mut waited = Duration::ZERO;
            loop {
                cx.background_executor().timer(Duration::from_secs(5)).await;
                waited += Duration::from_secs(5);
                let vis = state().window_visible.load(Ordering::SeqCst);
                if vis != was_visible || waited >= Duration::from_secs(300) {
                    was_visible = vis;
                    break;
                }
            }

            let cur = os_state_map(cx.background_executor()).await;
            let st = state();
            let notify = !was_visible && st.config.lock().unwrap().notify_connect;
            let mut toasts: Vec<(String, Option<Arc<str>>, String, LightDevice)> = Vec::new();
            if notify {
                for (mac, (conn, light)) in &cur {
                    if prev.get(mac).map(|(c, _)| *c) != Some(*conn) {
                        toasts.push((
                            light.name.clone(),
                            light.image.clone(),
                            if *conn {
                                "Connected".into()
                            } else {
                                "Disconnected".into()
                            },
                            light.clone(),
                        ));
                    }
                }
                for (mac, (was_conn, old)) in &prev {
                    if !cur.contains_key(mac) && *was_conn {
                        toasts.push((
                            old.name.clone(),
                            old.image.clone(),
                            "Disconnected".into(),
                            old.clone(),
                        ));
                    }
                }
            }
            prev = cur;

            if !toasts.is_empty() {
                let _ = cx.update(|cx| {
                    for (name, image, status, d) in toasts {
                        let _ = show_notification(
                            cx,
                            name,
                            image,
                            status,
                            d.battery.0,
                            d.battery.1,
                            d.battery.2,
                            d.battery.3,
                        );
                    }
                });
            }
        }
    })
    .detach();
}

pub fn save_config(state: &AppState, new_config: Config) -> Result<(), String> {
    new_config
        .save(&state.config_path)
        .map_err(|e| e.to_string())?;
    autostart::reconcile(new_config.autostart);
    let _ = state
        .worker
        .tx
        .send(Command::UpdateConfig(new_config.clone()));
    *state.config.lock().unwrap() = new_config;
    Ok(())
}

pub fn get_config(state: &AppState) -> Config {
    state.config.lock().unwrap().clone()
}

pub fn get_capture(state: &AppState) -> Vec<soundcore_protocol::analysis::CapturedFrameDto> {
    state
        .worker
        .state
        .capture_frames
        .lock()
        .unwrap()
        .iter()
        .map(|frame| CapturedFrameDto {
            direction: frame.direction.clone(),
            timestamp_ms: frame.timestamp_ms,
            hex: frame.hex.clone(),
        })
        .collect()
}

pub fn start_capture(state: &AppState) {
    let _ = state.worker.tx.send(Command::StartCapture);
}

pub fn stop_capture(state: &AppState) {
    let _ = state.worker.tx.send(Command::StopCapture);
}

pub fn capture_progress(state: &AppState) -> Option<u8> {
    const DURATION_SECS: u64 = 10;
    let started = (*state.worker.state.capture_started.lock().unwrap())?;
    let elapsed = started.elapsed().as_secs_f64();
    Some((elapsed / DURATION_SECS as f64 * 100.0).clamp(0.0, 100.0) as u8)
}

pub fn clear_capture(state: &AppState) {
    let _ = state.worker.tx.send(Command::ClearCapture);
}

pub fn pair_device(state: &AppState, mac: String, model: String) -> Result<(), String> {
    let mac = MacAddr6::from_str(mac.trim()).map_err(|e| e.to_string())?;
    let model =
        DeviceModel::from_str(model.trim()).map_err(|_| format!("invalid model '{model}'"))?;
    let _ = state.worker.tx.send(Command::Pair { mac, model });
    Ok(())
}

pub fn set_setting(state: &AppState, mac: String, id: String, raw: String) -> Result<(), String> {
    let mac = MacAddr6::from_str(mac.trim()).map_err(|e| e.to_string())?;
    let setting_id = SettingId::from_str(&id).map_err(|_| format!("unknown setting '{id}'"))?;
    let setting = {
        let map = state.worker.state.devices.lock().unwrap();
        map.get(&mac)
            .and_then(|d| d.snapshot.as_ref())
            .and_then(|snap| {
                snap.iter()
                    .flat_map(|(_, list)| list.iter())
                    .find(|(sid, _)| *sid == setting_id)
                    .map(|(_, s)| s.clone())
            })
    }
    .ok_or("setting not currently available")?;
    let value = worker::parse_value(&setting, &raw).map_err(|e| e.to_string())?;
    let _ = state.worker.tx.send(Command::SetSetting {
        mac,
        id: setting_id,
        value,
    });

    {
        let mut cfg = state.config.lock().unwrap();
        if let Some(d) = cfg
            .devices
            .iter_mut()
            .find(|d| MacAddr6::from_str(d.mac_address.trim()).ok() == Some(mac))
        {
            config::upsert_entry(&mut d.profile, id, raw);
            let _ = cfg.save(&state.config_path);
        }
    }
    Ok(())
}

pub fn list_eq_presets(state: &AppState, model: &str) -> Vec<EqPresetDto> {
    let cfg = state.config.lock().unwrap();
    cfg.eq_presets
        .iter()
        .filter(|p| p.model.is_empty() || p.model == model)
        .map(|p| EqPresetDto {
            id: p.id,
            name: p.name.clone(),
            bands: p.bands.clone(),
            model: p.model.clone(),
        })
        .collect()
}

pub fn save_eq_preset(
    state: &AppState,
    name: String,
    bands: String,
    model: String,
) -> Result<EqPresetDto, String> {
    let mut cfg = state.config.lock().unwrap();
    let next_id = cfg.eq_presets.iter().map(|p| p.id).max().unwrap_or(0) + 1;
    let entry = config::EqPresetEntry {
        id: next_id,
        name: name.clone(),
        bands: bands.clone(),
        model: model.clone(),
    };
    cfg.eq_presets.push(entry);
    cfg.save(&state.config_path).map_err(|e| e.to_string())?;
    Ok(EqPresetDto {
        id: next_id,
        name,
        bands,
        model,
    })
}

pub fn rename_eq_preset(state: &AppState, id: i64, name: String) -> Result<(), String> {
    let mut cfg = state.config.lock().unwrap();
    let entry = cfg
        .eq_presets
        .iter_mut()
        .find(|p| p.id == id)
        .ok_or("preset not found")?;
    entry.name = name;
    cfg.save(&state.config_path).map_err(|e| e.to_string())
}

pub fn delete_eq_preset(state: &AppState, id: i64) -> Result<(), String> {
    let mut cfg = state.config.lock().unwrap();
    cfg.eq_presets.retain(|p| p.id != id);
    cfg.save(&state.config_path).map_err(|e| e.to_string())
}

pub fn scan(state: &AppState, model: String) -> Result<(), String> {
    let model =
        DeviceModel::from_str(model.trim()).map_err(|_| format!("invalid model '{model}'"))?;
    let _ = state.worker.tx.send(Command::Scan { model });
    Ok(())
}

pub fn get_scan(state: &AppState) -> ScanDto {
    let scanning = *state.worker.state.scanning.lock().unwrap();
    let results = state
        .worker
        .state
        .scan_results
        .lock()
        .unwrap()
        .iter()
        .map(|r| ScanItemDto {
            name: r.name.clone(),
            mac_address: r.mac_address.clone(),
        })
        .collect();
    ScanDto { scanning, results }
}

/// OS Bluetooth radio power for the idle screen's footer dot; fail-open true
/// on platforms/errors that can't tell (see `worker::bluetooth_is_on`).
pub fn get_bluetooth_status(state: &AppState) -> bool {
    // Run on the command runtime so `spawn_blocking` inside has a context.
    let (tx, rx) = std::sync::mpsc::channel();
    state.runtime.spawn(async move {
        let ok = worker::bluetooth_is_on().await;
        let _ = tx.send(ok);
    });
    rx.recv_timeout(Duration::from_secs(5)).unwrap_or(true)
}

pub fn open_url(url: String) {
    #[cfg(target_os = "windows")]
    {
        std::thread::spawn(move || {
            use windows::Win32::UI::Shell::ShellExecuteW;
            use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

            let verb: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
            let target: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
            let result = unsafe {
                ShellExecuteW(
                    None,
                    windows::core::PCWSTR(verb.as_ptr()),
                    windows::core::PCWSTR(target.as_ptr()),
                    None,
                    None,
                    SW_SHOWNORMAL,
                )
            };
            if (result.0 as usize) <= 32 {
                tracing::warn!("ShellExecuteW failed for {url}: {}", result.0 as usize);
            }
        });
    }

    #[cfg(not(target_os = "windows"))]
    let _ = std::process::Command::new(match std::env::consts::OS {
        "macos" => "open",
        _ => "xdg-open",
    })
    .arg(&url)
    .spawn();
}

/// Hide the main window with the slide animation. Must run on the GPUI main thread.
#[cfg(windows)]
pub fn hide_window_now(cx: &mut App) {
    cancel_pending_hide();
    // Mark hidden up front: the worker cadence / connection watcher key off
    // this flag, and `schedule_window_destroy` must not mistake the leaving
    // window for a re-shown one (it previously checked this flag while it
    // was still true, so the destroy always aborted and the hidden window —
    // with its renderer/GPU heaps — lived for the whole session).
    set_window_visible(false);
    let handle = *main_window().lock().unwrap();
    let Some(h) = handle else { return };
    if let Some(snap) = shell::snapshot(h, cx) {
        shell::animate(snap, shell::Anim::Hide);
    }
    // Destroy the window once the slide-out animation finishes (350ms in
    // `shell::Snap::hide_blocking`) so a hidden tray app retains no GPUI
    // renderer/DirectX surfaces — those mapped GPU sections and driver
    // heaps were the bulk of the steady-state footprint. A show before the
    // delay fires bumps `show_epoch` (via `cancel_pending_hide`) and aborts
    // the destroy. Mirrors the Linux hide path, which destroys immediately.
    schedule_window_destroy(cx, h, Duration::from_millis(400));
}

/// Destroy `h` after `delay` unless the window was shown in the meantime
/// (epoch bumped by `show_window_now` via `cancel_pending_hide`).
#[cfg(windows)]
fn schedule_window_destroy(cx: &mut App, h: gpui::WindowHandle<ui::RootView>, delay: Duration) {
    let epoch = state().show_epoch.load(Ordering::SeqCst);
    cx.spawn(async move |cx| {
        cx.background_executor().timer(delay).await;
        let _ = cx.update(|cx| {
            if epoch != state().show_epoch.load(Ordering::SeqCst) {
                return;
            }
            set_window_visible(false);
            let _ = h.update(cx, |_, window, _| window.remove_window());
            *main_window().lock().unwrap() = None;
            tracing::debug!("main window destroyed (idle footprint released)");
        });
    })
    .detach();
}

/// Hide the main window by destroying its surface.
///
/// Wayland has no client-side hide: the only way to take a window off screen is
/// to drop it. `shell::show`/`set_pos` are no-ops on Linux for the same reason,
/// so the Windows show/animate path cannot be reused here.
#[cfg(not(windows))]
pub fn hide_window_now(cx: &mut App) {
    cancel_pending_hide();
    set_window_visible(false);
    state().auto_hide_armed.store(false, Ordering::SeqCst);
    let handle = main_window().lock().unwrap().take();
    if let Some(h) = handle {
        let _ = h.update(cx, |_, window, _| window.remove_window());
    }
}

/// Show the main window by creating it. Mapping the surface *is* showing it.
#[cfg(not(windows))]
pub fn show_window_now(cx: &mut App) {
    cancel_pending_hide();
    if main_window().lock().unwrap().is_some() {
        return; // already on screen
    }
    let epoch = state().show_epoch.load(Ordering::SeqCst);
    match open_main_window(cx) {
        Ok(h) => {
            let _ = h.update(cx, |view, window, cx| {
                view.begin_device_entrance();
                view.focus_handle.focus(window, cx);
                window.activate_window();
            });
            set_window_visible(true);
        }
        Err(err) => {
            tracing::error!("failed to open main window: {err:#}");
            return;
        }
    }
    cx.spawn(async move |cx| {
        cx.background_executor().timer(AUTO_HIDE_ARM_DELAY).await;
        let _ = cx.update(|_| {
            if epoch == state().show_epoch.load(Ordering::SeqCst) {
                state().auto_hide_armed.store(true, Ordering::SeqCst);
            }
        });
    })
    .detach();
}

/// Show the main window with the slide animation. Must run on the GPUI main thread.
#[cfg(windows)]
pub fn show_window_now(cx: &mut App) {
    cancel_pending_hide();
    let epoch = state().show_epoch.load(Ordering::SeqCst);
    let handle = *main_window().lock().unwrap();
    // The window only exists while visible (destroyed on hide), so a show
    // after hiding recreates it — same lifecycle as Linux.
    let h = match handle {
        Some(h) => h,
        None => match open_main_window(cx) {
            Ok(h) => h,
            Err(err) => {
                tracing::error!("failed to open main window: {err:#}");
                return;
            }
        },
    };

    // Position off-screen below + show (one main-thread update).
    // Topmost/bottom-right run once in finish_show after the show
    // animation â€” doing them here too re-enters GPUI's window RefCell
    // via activate_window().
    let prepared = h.update(cx, |view, window, cx| {
        let (target_x, target_y) =
            shell::position_bottom_right(window).unwrap_or_else(|| shell::outer_pos(window));
        let start_y = target_y + 80;
        shell::set_pos(window, target_x, start_y);
        shell::show(window);
        view.begin_device_entrance();
        view.focus_handle.focus(window, cx);
        // SW_SHOWNOACTIVATE skips WM_ACTIVATE; bring to foreground explicitly
        // so focus-loss auto-hide can fire. Deferred initial_placement is
        // flushed here; finish_show re-asserts bottom-right after.
        window.activate_window();
        shell::set_pos(window, target_x, start_y);
    });
    if prepared.is_err() {
        return;
    }
    set_window_visible(true);

    cx.spawn(async move |cx| {
        cx.background_executor().timer(AUTO_HIDE_ARM_DELAY).await;
        let _ = cx.update(|_| {
            if epoch == state().show_epoch.load(Ordering::SeqCst) {
                state().auto_hide_armed.store(true, Ordering::SeqCst);
            }
        });
    })
    .detach();

    // Snapshot for the animation worker (second main-thread hop).
    if let Some(mut snap) = shell::snapshot(h, cx) {
        if let Some((x, _)) = shell::position_bottom_right_from_snap(&snap) {
            snap.x = x;
        }
        let target = snap.target_y();
        snap.y = target + 80;
        shell::animate(snap, shell::Anim::Show);
        shell::finish_show(h, cx);
    }
}

pub fn get_notification(state: &AppState) -> Option<PendingNotification> {
    state.pending_notification.lock().unwrap().clone()
}

pub fn get_update_progress(state: &AppState) -> Option<updater::UpdateProgress> {
    state.update_progress.lock().unwrap().clone()
}

pub fn set_update_progress(state: &AppState, progress: Option<updater::UpdateProgress>) {
    *state.update_progress.lock().unwrap() = progress;
}

pub fn quit_app(cx: &mut App) {
    let st = state();
    let _ = st.worker.tx.send(Command::Quit);
    cx.quit();
}

// ---- updater ----

pub fn check_update(state: &AppState) -> Result<updater::UpdateInfo, String> {
    if cfg!(not(windows)) {
        return Err("No update available".to_string());
    }
    state.runtime.block_on(updater::check_for_update())
}

pub fn start_update(state: &std::sync::Arc<AppState>) -> Result<(), String> {
    let info = state.runtime.block_on(updater::check_for_update())?;
    let current = semver::Version::parse(
        info.current_version
            .trim()
            .strip_prefix('v')
            .unwrap_or(info.current_version.trim()),
    )
    .map_err(|e| format!("Invalid current version: {e}"))?;
    let latest = semver::Version::parse(
        info.latest_version
            .trim()
            .strip_prefix('v')
            .unwrap_or(info.latest_version.trim()),
    )
    .map_err(|e| format!("Invalid latest version: {e}"))?;
    if latest <= current {
        return Err(format!(
            "Already up to date (current v{current}, latest v{latest}); refusing no-op install"
        ));
    }

    let st = state.clone();
    let on_progress = move |p: updater::UpdateProgress| {
        *st.update_progress.lock().unwrap() = Some(p);
    };

    if updater::needs_elevated_installer() {
        let installer_path = state
            .runtime
            .block_on(updater::download_installer(&info, &on_progress))?;
        on_progress(updater::UpdateProgress {
            phase: "restarting".to_string(),
            percent: 100.0,
            message: "Launching installer...".to_string(),
        });
        updater::launch_installer_elevated(&installer_path)?;
        std::process::exit(0);
    }

    let download_path = state
        .runtime
        .block_on(updater::download_update(&info, &on_progress))?;
    updater::install_update(&download_path, &info.latest_version, &on_progress)?;
    Ok(())
}

pub fn is_update_restart(_state: &AppState) -> bool {
    let mut cfg = config::load();
    if cfg.update_restart {
        cfg.update_restart = false;
        if let Err(err) = config::save(&cfg) {
            tracing::warn!("failed to clear update_restart flag: {err}");
        }
        true
    } else {
        false
    }
}

// ---- platform commands ----

pub fn get_platform() -> String {
    platform::get_platform()
}

pub fn get_windows_accent() -> Option<String> {
    platform::get_windows_accent()
}

pub fn get_platform_info() -> platform::PlatformInfo {
    platform::get_platform_info()
}

// ---- notification ----

pub fn show_notification(
    cx: &mut App,
    name: String,
    image: Option<Arc<str>>,
    status: String,
    battery_left: Option<i32>,
    battery_right: Option<i32>,
    battery_combined: Option<i32>,
    battery_case: Option<i32>,
) -> Result<(), String> {
    tracing::debug!("show_notification called: name={name}, status={status}");
    let battery = if battery_left.is_some()
        || battery_right.is_some()
        || battery_combined.is_some()
        || battery_case.is_some()
    {
        Some(BatteryInfo {
            left: battery_left,
            right: battery_right,
            combined: battery_combined,
            case: battery_case,
        })
    } else {
        None
    };
    let notification = PendingNotification {
        name,
        image,
        status,
        battery,
    };
    *state().pending_notification.lock().unwrap() = Some(notification.clone());
    let epoch = NOTIFICATION_EPOCH.fetch_add(1, Ordering::SeqCst) + 1;

    cx.spawn(async move |cx| {
        cx.update(|cx| {
            if epoch != NOTIFICATION_EPOCH.load(Ordering::SeqCst) {
                return;
            }
            present_notification(cx, &notification, epoch);
        });
    })
    .detach();
    Ok(())
}

fn present_notification(cx: &mut App, notification: &PendingNotification, epoch: u64) {
    if let Some(handle) = *notification_window().lock().unwrap() {
        let updated = handle
            .update(cx, |view, _window, cx| {
                view.set_notification(notification.clone());
                cx.notify();
            })
            .is_ok();
        if updated {
            schedule_notification_close(handle, epoch, cx);
            return;
        }
    }

    match open_notification_window(cx, notification.clone()) {
        Ok(handle) => {
            *notification_window().lock().unwrap() = Some(handle);
            schedule_notification_close(handle, epoch, cx);
        }
        Err(err) => tracing::warn!("failed to open notification window: {err:#}"),
    }
}

fn open_notification_window(
    cx: &mut App,
    notification: PendingNotification,
) -> gpui::Result<gpui::WindowHandle<ui::notification::NotificationView>> {
    let display = cx
        .primary_display()
        .or_else(|| cx.displays().into_iter().next());
    let (origin, display_id) = match display {
        Some(d) => {
            let b = d.bounds();
            let o = point(
                (b.origin.x + b.size.width - px(NOTIFICATION_W) - px(shell::MARGIN_X))
                    .max(b.origin.x),
                (b.origin.y + b.size.height - px(NOTIFICATION_H) - px(shell::MARGIN_Y + 40.0))
                    .max(b.origin.y),
            );
            (o, Some(d.id()))
        }
        None => (point(px(100.), px(100.)), None),
    };
    let bounds = gpui::Bounds::new(origin, size(px(NOTIFICATION_W), px(NOTIFICATION_H)));

    let options = |kind: WindowKind| WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        focus: false,
        show: true,
        kind,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        display_id,
        window_background: WindowBackgroundAppearance::Transparent,
        app_id: Some("soundcore-notification".into()),
        window_min_size: Some(size(px(NOTIFICATION_W), px(NOTIFICATION_H))),
        ..Default::default()
    };
    let build = |notification: PendingNotification| {
        move |window: &mut Window, cx: &mut App| {
            window.set_rem_size(ui::scale::rem_base());
            shell::remove_dwm_border(window);
            cx.new(|_| ui::notification::NotificationView::new(notification))
        }
    };

    let layer_kind = shell::placement_kind("soundcore-notification", shell::MARGIN_Y);
    let handle = match cx.open_window(
        options(layer_kind.clone().unwrap_or(WindowKind::PopUp)),
        build(notification.clone()),
    ) {
        Ok(handle) => handle,
        Err(err) if layer_kind.is_some() && shell::is_layer_shell_unsupported(&err) => {
            shell::set_layer_shell_enabled(false);
            tracing::info!("compositor rejected layer-shell; falling back to positioned popup");
            cx.open_window(options(WindowKind::PopUp), build(notification))?
        }
        Err(err) => return Err(err),
    };

    let _ = handle.update(cx, |_, window, _| shell::apply_topmost(window));
    Ok(handle)
}

fn schedule_notification_close(
    handle: gpui::WindowHandle<ui::notification::NotificationView>,
    epoch: u64,
    cx: &mut App,
) {
    cx.spawn(async move |cx| {
        cx.background_executor().timer(NOTIFICATION_DURATION).await;
        let _ = cx.update(|cx| {
            if epoch != NOTIFICATION_EPOCH.load(Ordering::SeqCst) {
                return;
            }
            let _ = handle.update(cx, |_, window, _| window.remove_window());
            *notification_window().lock().unwrap() = None;
        });
    })
    .detach();
}

// ---- tray + window wiring ----

fn load_tray_icon() -> Option<Icon> {
    let bytes = include_bytes!("../assets/tray-icon.png");
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().ok()?;
    let buf_size = reader.output_buffer_size()?;
    let mut buf = vec![0u8; buf_size];
    let info = reader.next_frame(&mut buf).ok()?;
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf[..info.buffer_size()].to_vec(),
        png::ColorType::Rgb => {
            let raw = &buf[..info.buffer_size()];
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for px in raw.chunks_exact(3) {
                out.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
            out
        }
        _ => {
            tracing::warn!("tray icon has unsupported color type {:?}", info.color_type);
            return None;
        }
    };
    Icon::from_rgba(rgba, info.width, info.height).ok()
}

#[cfg(windows)]
fn toggle_window(cx: &mut App) {
    let handle = *main_window().lock().unwrap();
    let Some(h) = handle else {
        // No window (destroyed on hide): showing recreates it.
        show_window_now(cx);
        return;
    };
    // Visibility, not focus: SW_SHOWNOACTIVATE leaves the window inactive
    // after show, so is_window_active() would stay false (matches Tauri
    // is_visible()).
    let visible = h
        .update(cx, |_, window, _| shell::is_visible(window))
        .unwrap_or(false);
    if visible {
        hide_window_now(cx);
    } else {
        show_window_now(cx);
    }
}

/// On Linux the window only exists while it is on screen, so its presence is
/// the visibility flag. `shell::is_visible` is a stub returning `false` there,
/// which would make every toggle a show.
#[cfg(not(windows))]
fn toggle_window(cx: &mut App) {
    if main_window().lock().unwrap().is_some() {
        hide_window_now(cx);
    } else {
        show_window_now(cx);
    }
}

fn setup_tray(cx: &mut App) {
    let Some(icon) = load_tray_icon() else {
        tracing::warn!("failed to load tray icon");
        return;
    };

    let menu = Menu::new();
    let open = MenuItem::with_id("open", "Open", true, None);
    let quit = MenuItem::with_id("quit", "Quit", true, None);
    let open_id = open.id().clone();
    let quit_id = quit.id().clone();
    if let Err(err) = menu
        .append(&open)
        .and_then(|_| menu.append(&PredefinedMenuItem::separator()))
        .and_then(|_| menu.append(&quit))
    {
        tracing::warn!("failed to build tray menu: {err}");
        return;
    }

    let tray = TrayIconBuilder::new()
        .with_id("main")
        .with_icon(icon)
        .with_tooltip("SoundCore-Desktop")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build();
    let tray = match tray {
        Ok(tray) => tray,
        Err(err) => {
            tracing::warn!("failed to create tray icon: {err}");
            return;
        }
    };

    // Poll tray + menu events on a background loop; hop to the main thread
    // to act. GPUI's Win32 pump dispatches tray messages onto this thread's
    // queue, so try_recv will see them after a short delay.
    // Keep `tray` alive inside the task (TrayIcon is !Send on Windows).
    let open_id = open_id;
    let quit_id = quit_id;
    cx.spawn(async move |cx| {
        let _keep_alive = &tray;
        loop {
            // 100ms poll (was 50ms): tray-click latency stays imperceptible
            // while halving idle wakeups for the life of the tray process.
            cx.background_executor()
                .timer(Duration::from_millis(100))
                .await;
            let mut toggle = false;
            let mut quit = false;
            while let Ok(ev) = tray_icon::TrayIconEvent::receiver().try_recv() {
                if let tray_icon::TrayIconEvent::Click {
                    button: tray_icon::MouseButton::Left,
                    button_state: tray_icon::MouseButtonState::Up,
                    ..
                } = ev
                {
                    toggle = true;
                }
            }
            while let Ok(ev) = MenuEvent::receiver().try_recv() {
                if ev.id == open_id {
                    toggle = true;
                } else if ev.id == quit_id {
                    quit = true;
                }
            }
            if toggle || quit {
                let _ = cx.update(|cx| {
                    if quit {
                        quit_app(cx);
                    } else if toggle {
                        toggle_window(cx);
                    }
                });
            }
        }
    })
    .detach();
}

fn open_main_window(cx: &mut App) -> gpui::Result<gpui::WindowHandle<ui::RootView>> {
    // Bottom-right placement: open hidden at a computed position, show later.
    let display = cx
        .primary_display()
        .or_else(|| cx.displays().into_iter().next());
    let (origin, display_id) = match display {
        Some(d) => {
            let b = d.bounds();
            let w = px(shell::MAIN_W);
            let h = px(shell::MAIN_H);
            let margin_x = px(shell::MARGIN_X);
            let margin_y = px(shell::MARGIN_Y + 48.0); // gap above taskbar reserve
            let o = point(
                (b.origin.x + b.size.width - w - margin_x).max(b.origin.x),
                (b.origin.y + b.size.height - h - margin_y).max(b.origin.y),
            );
            (o, Some(d.id()))
        }
        None => (point(px(100.), px(100.)), None),
    };

    let bounds = gpui::Bounds::new(origin, size(px(shell::MAIN_W), px(shell::MAIN_H)));
    let options = |kind: WindowKind| WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        focus: false,
        show: false, // hidden until tray/UI shows it (Windows only; ignored on Linux)
        kind,        // PopUp: skip-taskbar + no decorations on Windows
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        display_id,
        window_background: WindowBackgroundAppearance::Transparent,
        app_id: Some("soundcore-desktop".into()),
        window_min_size: Some(size(px(shell::MAIN_W), px(shell::MAIN_H))),
        ..Default::default()
    };
    let build = |window: &mut Window, cx: &mut App| {
        // Match React: html 14.5px rem root * popup zoom 0.9.
        window.set_rem_size(ui::scale::rem_base());
        // No DWM border/shadow/corner â€” PNG mask owns the rounded shape.
        shell::remove_dwm_border(window);
        let view = cx.new(|cx| ui::RootView::new(cx));
        // Focus-loss auto-hide (matches Tauri Focused(false) + 100ms delay).
        let focus_handle = view.read(cx).focus_handle.clone();
        focus_handle.focus(window, cx);
        // detach(): keep the listener until the window/focus emitter dies.
        // Dropping the Subscription (e.g. `let _ =`) unsubscribes at once.
        window
            .on_focus_out(&focus_handle, cx, |_, _, cx| {
                let st = state();
                if !st.auto_hide_armed.load(Ordering::SeqCst) {
                    return;
                }
                st.auto_hide_armed.store(false, Ordering::SeqCst);
                let epoch = st.show_epoch.load(Ordering::SeqCst);
                let handle = *main_window().lock().unwrap();
                cx.spawn(async move |cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(100))
                        .await;
                    let _ = cx.update(|cx| {
                        if epoch != state().show_epoch.load(Ordering::SeqCst) {
                            return;
                        }
                        let visible = handle
                            .and_then(|h| {
                                h.update(cx, |_, window, _| shell::is_visible(window)).ok()
                            })
                            .unwrap_or(false);
                        if visible {
                            hide_window_now(cx);
                        }
                    });
                })
                .detach();
            })
            .detach();
        view
    };

    // A Wayland session whose compositor has layer-shell opens as a layer
    // surface anchored to the work area; everywhere else the bounds above are
    // what place the window.
    let layer_kind = shell::placement_kind("soundcore-desktop", shell::MARGIN_Y);
    let started = std::time::Instant::now();
    let handle = match cx.open_window(
        options(layer_kind.clone().unwrap_or(WindowKind::PopUp)),
        &build,
    ) {
        Ok(handle) => handle,
        Err(err) if layer_kind.is_some() && shell::is_layer_shell_unsupported(&err) => {
            shell::set_layer_shell_enabled(false);
            tracing::info!("compositor rejected layer-shell; falling back to positioned popup");
            cx.open_window(options(WindowKind::PopUp), &build)?
        }
        Err(err) => return Err(err),
    };
    tracing::info!("open_main_window created in {:?}", started.elapsed());

    // Window exists but is still hidden. Topmost is safe early;
    // finish_show re-asserts it after the show animation.
    let _ = handle.update(cx, |_, window, _| {
        shell::apply_topmost(window);
    });

    *main_window().lock().unwrap() = Some(handle);
    Ok(handle)
}

fn spawn_auto_detect(cx: &App) {
    let st = state().clone();
    // Dedicated thread + current-thread runtime: the loop is sleep + mutex
    // work; no need for the worker's multi-thread runtime.
    let _ = cx;
    std::thread::Builder::new()
        .name("auto-detect".into())
        .spawn(move || {
            use strum::VariantArray;
            let any_model = DeviceModel::VARIANTS[0];
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_time()
                .build()
                .expect("auto-detect runtime");
            rt.block_on(async move {
                loop {
                    let scan_sent = {
                        if *st.worker.state.scanning.lock().unwrap() {
                            false
                        } else {
                            let _ = st.worker.tx.send(Command::Scan { model: any_model });
                            true
                        }
                    };
                    if scan_sent {
                        tokio::time::sleep(Duration::from_millis(2500)).await;
                        let results = st.worker.state.scan_results.lock().unwrap().clone();
                        let mut cfg = st.config.lock().unwrap().clone();
                        let mut changed = false;
                        for r in results {
                            if let Some(model) = worker::infer_model(&r.name) {
                                let known = cfg
                                    .devices
                                    .iter()
                                    .any(|d| d.mac_address.eq_ignore_ascii_case(&r.mac_address));
                                if !known {
                                    cfg.devices.push(config::DeviceConfig {
                                        name: r.name.clone(),
                                        mac_address: r.mac_address.clone(),
                                        model: model.to_string(),
                                        poll_seconds: 5,
                                        apply_delay_seconds: 2,
                                        profile: Vec::new(),
                                        image: None,
                                        color: None,
                                        last_connected: None,
                                    });
                                    changed = true;
                                }
                            }
                        }
                        if changed {
                            let _ = cfg.save(&st.config_path);
                            *st.config.lock().unwrap() = cfg.clone();
                            let _ = st.worker.tx.send(Command::UpdateConfig(cfg));
                        }
                    }
                    // Scan cadence: every 10s while the window is open; once
                    // per 5 minutes while hidden (BT inquiry scans are radio
                    // activity). Sliced in 5s steps so opening the window
                    // resumes discovery promptly.
                    let mut waited = Duration::ZERO;
                    loop {
                        let target = if st.window_visible.load(Ordering::SeqCst) {
                            Duration::from_secs(10)
                        } else {
                            Duration::from_secs(300)
                        };
                        if waited >= target {
                            break;
                        }
                        let step = Duration::from_secs(5).min(target - waited);
                        tokio::time::sleep(step).await;
                        waited += step;
                    }
                }
            });
        })
        .ok();
}

pub fn run() {
    init_logging();

    // Second launch (Linux socket / Windows named mutex+event): signal the
    // primary to show its window and exit. Must run before worker/config
    // side effects so menu re-clicks stay cheap.
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    match platform::single_instance::init() {
        Ok(true) => {}
        Ok(false) => return,
        Err(err) => {
            tracing::warn!("single-instance guard failed: {err}; continuing without IPC");
        }
    }

    // `--hidden` (XDG autostart): start background-only. Interactive launches
    // (menu/terminal, no flag) show the window — needed without a system tray.
    let launch_hidden = std::env::args().any(|a| a == "--hidden");

    // Fix a subsecond/dx bug on Windows x64 that crashes the app on every hot patch.
    // The patch DLL's redirect thunks for unchanged functions are `mov rax, <addr>; jmp rax`.
    // Clobbering RAX breaks `_chkstk`, which takes the stack-probe size in RAX, so patched
    // code with a large stack frame probes far past the guard page and overflows the stack.
    // Rewrite each such thunk to `mov r11, <addr>; jmp r11` (R11 is volatile and preserved by
    // `_chkstk` itself), leaving RAX intact.
    // Only with gpui's `hot-reload` feature (`gpui::subsecond` doesn't exist
    // without it): shipped builds skip the subsecond runtime entirely.
    #[cfg(feature = "hot-reload")]
    gpui::subsecond::register_handler(std::sync::Arc::new(|| {
        #[cfg(windows)]
        fix_redirect_thunks();
    }));

    let config_path = config::resolve_path(None);
    let config = Config::load(&config_path).unwrap_or_else(|err| {
        tracing::warn!(
            "could not load {}: {err:#}; using empty config",
            config_path.display()
        );
        Config::default()
    });
    autostart::reconcile(config.autostart);
    let worker = worker::spawn(config.clone());

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("command runtime");

    let state = Arc::new(AppState {
        worker,
        config: Mutex::new(config),
        config_path,
        pending_notification: Mutex::new(None),
        show_epoch: AtomicU64::new(0),
        auto_hide_armed: AtomicBool::new(false),
        update_progress: Mutex::new(None),
        runtime,
        window_visible: AtomicBool::new(false),
    });
    let _ = STATE.set(state);
    if is_update_restart(crate::state()) {
        tracing::info!("update applied successfully");
    }

    updater::cleanup_old_exe();

    platform::choose_backend(gpui_platform::application()).run(move |cx: &mut App| {
        spawn_auto_detect(cx);
        setup_tray(cx);
        spawn_connection_watcher(cx);
        // Menu/second-launch IPC: hop show requests onto the main thread.
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        spawn_single_instance_poll(cx);
        // Hiding on Linux destroys the window (Wayland has no client-side
        // hide), and the default quit mode off macOS is LastWindowClosed -
        // which would make the first hide terminate the whole tray app. A tray
        // app exits only via its own Quit item. This must be Explicit on
        // Windows too: the window is now destroyed on hide there as well, and
        // LastWindowClosed would quit the process on the first hide (or when
        // a notification window closes while the main window is gone).
        cx.set_quit_mode(gpui::QuitMode::Explicit);
        // The main window is created on first show (and destroyed on hide) on
        // every platform: a hidden tray app must not retain a GPUI renderer,
        // DirectX surfaces, or the Intel driver heaps they pull in. Opening
        // it up front here (Windows `show: false` used to) kept all of that
        // resident for the whole session.
        // Interactive Linux launch (no --hidden): show the UI. Windows keeps
        // tray-only startup (window already open, held hidden).
        #[cfg(not(windows))]
        let show_on_launch = !launch_hidden;
        #[cfg(windows)]
        let show_on_launch = {
            let _ = launch_hidden;
            false
        };
        // SOUNDCORE_AUTOSHOW=1: show immediately (screenshot/dev loop).
        // Keeps focus so focus-loss auto-hide won't race the capture.
        if show_on_launch || std::env::var("SOUNDCORE_AUTOSHOW").is_ok() {
            cx.spawn(async move |cx| {
                // Wait until a supported device is connected (or a short
                // timeout) so the first visible frame is Control, not My
                // Devices. Tray re-open skips this: RootView seeds from
                // live state and maps straight to Control.
                let has_devices = {
                    let cfg = crate::state().config.lock().unwrap();
                    !cfg.devices.is_empty()
                };
                if has_devices {
                    let deadline = std::time::Instant::now() + Duration::from_millis(2500);
                    loop {
                        let ready = get_states(crate::state())
                            .iter()
                            .any(|d| d.connected && !d.categories.is_empty());
                        if ready || std::time::Instant::now() >= deadline {
                            break;
                        }
                        cx.background_executor()
                            .timer(Duration::from_millis(100))
                            .await;
                    }
                } else {
                    cx.background_executor()
                        .timer(Duration::from_millis(300))
                        .await;
                }
                let _ = cx.update(|cx| {
                    show_window_now(cx);
                });
            })
            .detach();
        } else {
            // Start hidden: GPUI show:false already; nothing to activate.
            cx.activate(false);
        }
    });
}

/// Drain single-instance IPC and show the main window on the GPUI thread.
/// A second launch means "open the running app", not toggle: show when
/// hidden, activate (raise/focus) when already visible.
#[cfg(any(target_os = "windows", target_os = "linux"))]
fn spawn_single_instance_poll(cx: &mut App) {
    use platform::single_instance::ControlMsg;

    cx.spawn(async move |cx| {
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(100))
                .await;
            let show =
                platform::single_instance::try_recv().any(|msg| matches!(msg, ControlMsg::Toggle));
            if show {
                let _ = cx.update(|cx| show_window_from_ipc(cx));
            }
        }
    })
    .detach();
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
fn show_window_from_ipc(cx: &mut App) {
    #[cfg(windows)]
    if let Some(h) = *main_window().lock().unwrap() {
        let visible = h
            .update(cx, |_, window, _| shell::is_visible(window))
            .unwrap_or(false);
        if visible {
            let _ = h.update(cx, |_, window, _| window.activate_window());
            return;
        }
    }
    show_window_now(cx);
}

// ---- logging (ported from Tauri shell) ----

struct CappedLog {
    path: PathBuf,
    max_bytes: u64,
    file: Mutex<std::fs::File>,
}

impl CappedLog {
    fn open(path: PathBuf, max_bytes: u64) -> std::io::Result<Self> {
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)?;
        Ok(Self {
            path,
            max_bytes,
            file: Mutex::new(file),
        })
    }

    fn write(&self, buf: &[u8]) -> std::io::Result<()> {
        use std::io::Write as _;
        let mut file = self
            .file
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let over_cap = file.metadata()?.len().saturating_add(buf.len() as u64) > self.max_bytes;
        if over_cap {
            let _ = std::fs::rename(&self.path, self.path.with_extension("log.1"));
            *file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.path)?;
        }
        file.write_all(buf)?;
        file.flush()
    }
}

struct CappedWriter<'a>(&'a CappedLog);

impl std::io::Write for CappedWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.write(buf)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for CappedLog {
    type Writer = CappedWriter<'a>;

    fn make_writer(&'a self) -> Self::Writer {
        CappedWriter(self)
    }
}

fn init_logging() {
    use tracing_subscriber::{EnvFilter, fmt, prelude::*};

    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,soundcore_desktop=debug,openscq30_lib=trace"));

    let stdout = fmt::layer().with_target(false).with_filter(filter.clone());

    let file_layer = crate::config::resolve_path(None)
        .parent()
        .map(|dir| dir.join("soundcore.log"))
        .and_then(
            |path| match CappedLog::open(path.clone(), 5 * 1024 * 1024) {
                Ok(log) => Some(
                    fmt::layer()
                        .with_writer(log)
                        .with_target(false)
                        .with_filter(filter.clone()),
                ),
                Err(err) => {
                    eprintln!("cannot open {} for logging: {err}", path.display());
                    None
                }
            },
        );

    let _ = tracing_subscriber::registry()
        .with(stdout)
        .with(file_layer)
        .try_init();
}

fn main() {
    run();
}

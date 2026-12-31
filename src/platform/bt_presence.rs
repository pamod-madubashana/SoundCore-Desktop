//! Event-driven Bluetooth connected-device list (no BT polling).
//!
//! Windows: a single WinRT `DeviceWatcher` over the Bluetooth adapter's
//! connected-devices AQS filter maintains an in-memory set of connected MAC
//! addresses. `Added`/`Removed`/`Updated`/`EnumerationCompleted` events refresh
//! the set from the cached OS list and broadcast a change, so connect and
//! disconnect are detected immediately without any timer-driven BT queries.
//!
//! Other platforms keep their existing OS-specific checks; `is_connected`
//! returns `None` until the watcher has completed its initial enumeration.

use std::{
    collections::HashSet,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

use macaddr::MacAddr6;
use tokio::sync::broadcast;

const CHANGE_CAPACITY: usize = 64;

pub struct BtPresence {
    connected: Mutex<HashSet<MacAddr6>>,
    ready: AtomicBool,
    tx: broadcast::Sender<()>,
}

static INSTANCE: OnceLock<BtPresence> = OnceLock::new();

impl BtPresence {
    fn new() -> Self {
        let (tx, _) = broadcast::channel(CHANGE_CAPACITY);
        Self {
            connected: Mutex::new(HashSet::new()),
            ready: AtomicBool::new(false),
            tx,
        }
    }

    pub fn get() -> &'static Self {
        INSTANCE.get_or_init(Self::new)
    }

    pub fn init() {
        let presence = Self::get();
        #[cfg(windows)]
        platform::start(presence);
        #[cfg(not(windows))]
        let _ = presence;
    }

    /// Instant cached answer, or `None` while the initial OS enumeration has
    /// not completed (callers then fall back to a one-shot OS query).
    pub fn is_connected(&self, mac: MacAddr6) -> Option<bool> {
        if !self.ready.load(Ordering::Acquire) {
            return None;
        }
        Some(self.connected.lock().unwrap().contains(&mac))
    }

    pub fn ready(&self) -> bool {
        self.ready.load(Ordering::Acquire)
    }

    pub fn subscribe(&self) -> broadcast::Receiver<()> {
        self.tx.subscribe()
    }

    /// Replaces the connected set and broadcasts iff it changed.
    pub fn replace_all(&self, next: HashSet<MacAddr6>) {
        let changed = {
            let mut current = self.connected.lock().unwrap();
            if *current == next {
                false
            } else {
                *current = next;
                true
            }
        };
        self.ready.store(true, Ordering::Release);
        if changed {
            tracing::debug!("bt adapter connected devices changed");
            let _ = self.tx.send(());
        }
    }
}

#[cfg(windows)]
mod platform {
    use std::{collections::HashSet, sync::mpsc as std_mpsc};

    use macaddr::MacAddr6;
    use windows::{
        Devices::{
            Bluetooth::{BluetoothConnectionStatus, BluetoothDevice},
            Enumeration::DeviceInformation,
        },
        Foundation::TypedEventHandler,
        Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx},
        core::HSTRING,
    };

    use super::BtPresence;

    const IS_PRESENT_FILTER: &str =
        "System.Devices.Aep.IsPresent:=System.StructuredQueryType.Boolean#True";

    fn mac_from_windows_u64(value: u64) -> MacAddr6 {
        let bytes: [u8; 6] = value.to_be_bytes()[2..8].try_into().expect("6 MAC bytes");
        MacAddr6::from(bytes)
    }

    fn connected_filter() -> windows::core::Result<HSTRING> {
        let selector = BluetoothDevice::GetDeviceSelectorFromConnectionStatus(
            BluetoothConnectionStatus::Connected,
        )?;
        Ok(HSTRING::from(format!("{selector} AND {IS_PRESENT_FILTER}")))
    }

    /// Reads the OS Bluetooth adapter's cached connected-device list (no radio
    /// inquiry, no RFCOMM traffic) and returns the MAC addresses.
    fn connected_macs(filter: &HSTRING) -> HashSet<MacAddr6> {
        let mut out = HashSet::new();
        let Ok(collection) =
            DeviceInformation::FindAllAsyncAqsFilter(filter).and_then(|op| op.join())
        else {
            return out;
        };
        let size = collection.Size().unwrap_or(0);
        for i in 0..size {
            let Ok(info) = collection.GetAt(i) else {
                continue;
            };
            let Ok(id) = info.Id() else { continue };
            let Ok(device) = BluetoothDevice::FromIdAsync(&id).and_then(|op| op.join()) else {
                continue;
            };
            if let Ok(address) = device.BluetoothAddress() {
                out.insert(mac_from_windows_u64(address));
            }
        }
        out
    }

    pub fn start(presence: &'static BtPresence) {
        let Ok(filter) = connected_filter() else {
            tracing::warn!("bt presence: could not build connected-device AQS filter");
            return;
        };

        let (tx, rx) = std_mpsc::channel::<()>();
        let filter_for_events = filter.clone();
        let _ = std::thread::Builder::new()
            .name("bt-presence-watcher".into())
            .spawn(move || {
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                }
                let Ok(watcher) = DeviceInformation::CreateWatcherAqsFilter(&filter_for_events)
                else {
                    tracing::warn!("bt presence: DeviceWatcher creation failed");
                    return;
                };

                let h_added = TypedEventHandler::new({
                    let tx = tx.clone();
                    move |_, _| {
                        let _ = tx.send(());
                        Ok(())
                    }
                });
                let h_removed = TypedEventHandler::new({
                    let tx = tx.clone();
                    move |_, _| {
                        let _ = tx.send(());
                        Ok(())
                    }
                });
                let h_updated = TypedEventHandler::new({
                    let tx = tx.clone();
                    move |_, _| {
                        let _ = tx.send(());
                        Ok(())
                    }
                });
                let h_completed = TypedEventHandler::new({
                    let tx = tx.clone();
                    move |_, _| {
                        let _ = tx.send(());
                        Ok(())
                    }
                });

                let _t_added = watcher.Added(&h_added);
                let _t_removed = watcher.Removed(&h_removed);
                let _t_updated = watcher.Updated(&h_updated);
                let _t_completed = watcher.EnumerationCompleted(&h_completed);
                if let Err(err) = watcher.Start() {
                    tracing::warn!("bt presence: DeviceWatcher start failed: {err}");
                    return;
                }
                tracing::debug!("bt presence: DeviceWatcher started");

                // Keep the COM/watcher objects alive for the process lifetime.
                std::thread::park();
            });

        let _ = std::thread::Builder::new()
            .name("bt-presence-refresh".into())
            .spawn(move || {
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                }
                presence.replace_all(connected_macs(&filter));
                while rx.recv().is_ok() {
                    presence.replace_all(connected_macs(&filter));
                }
            });
    }
}

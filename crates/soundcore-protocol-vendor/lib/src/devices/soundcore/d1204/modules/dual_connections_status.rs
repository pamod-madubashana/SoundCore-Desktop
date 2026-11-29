use async_trait::async_trait;
use tokio::sync::watch;

use crate::{
    api::device,
    devices::soundcore::common::{
        packet::{self, Command},
        packet_manager::PacketHandler,
    },
};

/// The Liberty 5 Pro Max pushes `[0x0b, 0x02]` unsolicited whenever its
/// multipoint ("dual connections") link state changes. Captured bodies:
///
/// ```text
/// [0]                         -> no second device attached
/// [1, m0, m1, m2, m3, m4, m5] -> one attached, followed by its address
/// ```
///
/// Whether the first byte is a boolean or a device count is not settled - every
/// capture so far fits both readings, and no `[2, mac, mac]` has been seen. The
/// surrounding `0x0b` family is dual connections (`[0x0b, 0x01]` requests the
/// device list), which is where the interpretation comes from.
///
/// This handler deliberately only logs. D1204 registers no dual-connections
/// module, so there is no state to update, and the write side of that family
/// (`0x0b81`..`0x0b84`) can drop or unpair the user's phone - not something to
/// trigger from an incoming notification. Registering it keeps a packet the
/// device sends constantly from being reported as unhandled.
pub struct DualConnectionsStatusPacketHandler;

impl DualConnectionsStatusPacketHandler {
    pub const COMMAND: Command = Command([0x0b, 0x02]);
}

#[async_trait]
impl<T> PacketHandler<T> for DualConnectionsStatusPacketHandler
where
    T: Send + Sync,
{
    async fn handle_packet(
        &self,
        _state: &watch::Sender<T>,
        packet: &packet::Inbound,
    ) -> device::Result<()> {
        match packet.body.as_slice() {
            [attached] => {
                tracing::debug!("dual connections status: {attached}, no address");
            }
            [attached, mac @ ..] if mac.len() == 6 => {
                tracing::debug!(
                    "dual connections status: {attached}, address \
                     {:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
                    mac[0],
                    mac[1],
                    mac[2],
                    mac[3],
                    mac[4],
                    mac[5],
                );
            }
            other => {
                tracing::debug!("dual connections status: unrecognized body {other:?}");
            }
        }
        Ok(())
    }
}

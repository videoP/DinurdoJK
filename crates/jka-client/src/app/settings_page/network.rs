//! Setup > Network, natively. Rows carry literal label, help and cvar text
//! for the build-time Settings search index (`settings_search_codegen.rs`).
use super::{Id, Rows, Value};
use crate::app::App;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum NetworkId {
    HttpDownloads,
    LegacyDownloads,
    Rate,
    Snaps,
    MaxPackets,
    PacketDup,
    TimeNudge,
    RestoreDefaults,
}

impl From<NetworkId> for Id {
    fn from(id: NetworkId) -> Self {
        Id::Network(id)
    }
}

impl App {
    pub(super) fn network_rows(&self, rows: &mut Rows) -> (String, String) {
        use NetworkId::*;
        let net = &self.network;
        rows.section("Automatic downloads");
        rows.switch(HttpDownloads, "HTTP downloads",
            "Download missing maps over HTTP. Uses mvhttp/mvhttpurl endpoints and takes priority over legacy downloads when the server advertises it. DinurdoJK always asks before downloading.",
            "cl_allowHttpDownload", net.allow_http_downloads);
        rows.switch(LegacyDownloads, "Legacy server downloads",
            "Fall back to the stock in-game download. The Jedi Academy svc_download / nextdl transport, used when HTTP is unavailable or a transfer fails.",
            "cl_allowDownload", net.allow_legacy_downloads);

        rows.section("Packet settings");
        rows.slider(Rate, "Rate",
            "Bytes per second you ask the server to send. The server may cap it (sv_maxRate); also sent to the server you are on.",
            "rate", net.rate as f32, 1000.0, 90_000.0, 250.0);
        rows.slider(Snaps, "Snapshots",
            "Server updates per second you ask for. Higher is smoother and needs more rate.",
            "snaps", net.snaps as f32, 1.0, 125.0, 1.0);
        rows.slider(MaxPackets, "Max packets",
            "Packets per second your client sends. It cannot exceed your frame rate.",
            "cl_maxpackets", net.max_packets as f32, 15.0, 1000.0, 1.0);
        rows.slider(PacketDup, "Packet duplication",
            "Resend recent commands to survive packet loss. Repeats your last N packets' movement commands in every packet; 0 sends each command once.",
            "cl_packetdup", net.packet_dup as f32, 0.0, 5.0, 1.0);
        rows.slider(TimeNudge, "Time nudge",
            "Shift your view of server time, in milliseconds. Negative shows the world slightly ahead (less latency, more visible correction); positive smooths a jittery connection.",
            "cl_timeNudge", net.time_nudge as f32, -900.0, 900.0, 1.0);
        rows.buttons("Restore rate, snapshots, max packets, packet duplication and time nudge to their defaults.", &[
            (Id::from(RestoreDefaults), "Restore defaults", false),
        ]);

        ("Network".to_owned(), "Map download policy and packet pacing.".to_owned())
    }

    pub(super) fn apply_network_setting(&mut self, id: NetworkId, value: Value) {
        use NetworkId::*;
        let cvar = match id {
            HttpDownloads => "cl_allowHttpDownload",
            LegacyDownloads => "cl_allowDownload",
            Rate => "rate",
            Snaps => "snaps",
            MaxPackets => "cl_maxpackets",
            PacketDup => "cl_packetdup",
            TimeNudge => "cl_timeNudge",
            RestoreDefaults => {
                let defaults = crate::net::NetworkSettings::default();
                for (name, value) in [
                    ("rate", defaults.rate.to_string()),
                    ("snaps", defaults.snaps.to_string()),
                    ("cl_maxpackets", defaults.max_packets.to_string()),
                    ("cl_packetdup", defaults.packet_dup.to_string()),
                    ("cl_timeNudge", defaults.time_nudge.to_string()),
                ] {
                    let _ = self.set_console_cvar(name, &value);
                }
                return;
            }
        };
        let text = match value {
            Value::Bool(on) => if on { "1" } else { "0" }.to_owned(),
            Value::Number(n) => format!("{}", n.round() as i64),
            _ => return,
        };
        let _ = self.set_console_cvar(cvar, &text);
    }
}

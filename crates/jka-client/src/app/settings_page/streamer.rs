//! Setup > Streamer mode, natively: a separate, privacy-filtered OBS picture.
//! The game view and retained logs stay unchanged.
use super::{Id, Rows, Value};
use crate::app::App;
use crate::ui::kit::Tone;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum StreamerId {
    LocalPreview,
}

impl From<StreamerId> for Id {
    fn from(id: StreamerId) -> Self {
        Id::Streamer(id)
    }
}

impl App {
    pub(super) fn streamer_rows(&self, rows: &mut Rows) -> (String, String) {
        let on = self.streamer.enabled;
        rows.section("Stream output");
        rows.cvar_switch("Streamer OBS output",
            "Send a filtered picture to OBS. A separate composition with its own HUD and chat; your game window stays unfiltered.",
            "cl_streamerMode", on);

        rows.section("Hide from the stream");
        rows.cvar_switch("Hide private messages",
            "Mask jaPRO private messages. Covers chat, console scrollback and console notifications in the stream picture.",
            "cl_streamerHidePrivate", self.streamer.hide_private_messages);
        rows.disable_last(!on);
        rows.cvar_switch("Hide team chat",
            "Mask team chat, including location chat. Covers chat, console scrollback, notifications and your own team-chat input in the stream picture.",
            "cl_streamerHideTeamChat", self.streamer.hide_team_chat);
        rows.disable_last(!on);
        rows.cvar_switch("Hide console text",
            "Mask everything the console shows. Output, commands, suggestions, search and status, including the translucent notify lines.",
            "cl_streamerHideConsole", self.streamer.hide_console);
        rows.disable_last(!on);

        rows.section("Testing");
        rows.switch(StreamerId::LocalPreview, "Local redaction preview",
            "Preview the filtered UI on your own screen. Diagnostic only and temporary: turn it off for normal play. It is not an OBS output.",
            "", self.streamer_preview_local);

        rows.section("OBS setup");
        rows.note("In OBS, install Spout2 Capture, add a Spout2 Capture source and pick 'DinurdoJK Stream'.", Tone::Text);
        rows.note("Don't use Game or Window Capture for privacy: they show the unfiltered window.", Tone::Warning);
        rows.note("DX12: D3D11On12. Vulkan: driver external memory. 60 FPS SDR; unsupported GPUs fail closed.", Tone::Faint);

        ("Streamer mode".to_owned(), "A separate, privacy-filtered picture for OBS. The game view and logs stay unchanged.".to_owned())
    }

    pub(super) fn apply_streamer_setting(&mut self, id: StreamerId, value: Value) {
        match (id, value) {
            (StreamerId::LocalPreview, Value::Bool(on)) => {
                self.streamer_preview_local = on;
                self.publish_ui();
            }
            _ => {}
        }
    }
}

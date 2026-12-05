//! Native DOWNLOADS menu page: a searchable icon grid of the model repository.
//! Geometry is shared by drawing and hit testing;
//! `app::settings_page::downloads` builds the view. No egui.
use super::{
    flex::{self, Bounds},
    kit::{alpha, size, FieldView, Painter, Scrollbar},
    settings_page::{button_width, neon_button, Hit, SettingsView},
};

/// Tiles per grid row.
pub const COLUMNS: usize = 7;
/// Tiles sent to the view from the first visible row on.
pub const WINDOW: usize = 56;
pub const KINDS: [&str; 5] = ["All", "JKA", "JK2", "Unreal", "Source"];
const BAR_H: f32 = 34.0;
const ROW_H: f32 = 148.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TileState {
    #[default]
    Available,
    Downloading,
    Update,
    Downloaded,
    /// Present in the player's own files.
    Installed,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DownloadTile {
    pub name: String,
    pub kind: &'static str,
    /// Second line: size or what a click does.
    pub detail: String,
    pub state: TileState,
    pub in_use: bool,
    /// Key into the shared portrait atlas.
    pub icon: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DownloadsView {
    pub search: FieldView,
    pub repository: FieldView,
    /// Index into [`KINDS`], and which of them the list actually has.
    pub kind: usize,
    pub kinds: [bool; 5],
    pub mine: bool,
    pub hide_installed: bool,
    pub auto: bool,
    pub summary: String,
    pub status: Option<String>,
    /// Shown instead of the grid when it has no tiles.
    pub empty: String,
    /// Tiles from `first_row * COLUMNS` on, out of `total` matches.
    pub tiles: Vec<DownloadTile>,
    pub first_row: usize,
    pub total: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadsHit {
    Search,
    SearchClear,
    Repository,
    Kind(usize),
    Mine,
    HideInstalled,
    Auto,
    Refresh,
    /// Absolute index into the filtered list.
    Tile(usize),
    Remove(usize),
    /// Elsewhere over the grid (wheel target).
    Grid,
}

#[derive(Clone, Debug, Default)]
pub struct DownloadsLayout {
    pub search: Bounds,
    pub kinds: [Bounds; 5],
    pub refresh: Bounds,
    pub repository_label: Bounds,
    pub repository: Bounds,
    pub auto: Bounds,
    pub mine: Bounds,
    pub hide_installed: Bounds,
    pub summary: Bounds,
    pub grid: Bounds,
    pub row_h: f32,
    scale: f32,
}

impl DownloadsLayout {
    /// Whole rows that fit.
    pub fn visible_rows(&self) -> usize {
        ((self.grid[3] / self.row_h.max(1.0)).floor() as usize).max(1)
    }

    fn tile(&self, slot: usize) -> Bounds {
        let w = (self.grid[2] - 10.0 * self.scale) / COLUMNS as f32;
        [self.grid[0] + (slot % COLUMNS) as f32 * w + 3.0 * self.scale,
            self.grid[1] + (slot / COLUMNS) as f32 * self.row_h + 3.0 * self.scale,
            w - 6.0 * self.scale, self.row_h - 6.0 * self.scale]
    }

    fn remove(&self, tile: Bounds) -> Bounds {
        let d = 20.0 * self.scale;
        [tile[0] + tile[2] - d - 4.0 * self.scale, tile[1] + 4.0 * self.scale, d, d]
    }

    fn shown(&self, view: &DownloadsView) -> usize {
        view.tiles.len().min(self.visible_rows() * COLUMNS)
    }

    pub(crate) fn scrollbar(&self, view: &DownloadsView) -> Option<Scrollbar> {
        let g = self.grid;
        let track = [g[0] + g[2] - 3.0 * self.scale, g[1], 3.0 * self.scale, g[3]];
        Scrollbar::rows(track, 20.0 * self.scale, view.first_row, view.total.div_ceil(COLUMNS), self.visible_rows())
    }
}

pub fn layout(v: &DownloadsView, content: Bounds, card: Bounds, s: f32) -> DownloadsLayout {
    let x = content[0] + 36.0 * s;
    let w = (content[2] - 72.0 * s).max(1.0);
    let y = card[1] + 92.0 * s;
    let bh = BAR_H * s;
    let search = [x, y, (300.0 * s).min(w * 0.35), bh];
    let mut at = search[0] + search[2] + 12.0 * s;
    let mut kinds = [[0.0; 4]; 5];
    for (k, label) in KINDS.iter().enumerate() {
        if v.kinds[k] {
            let bw = button_width(label, s) - 14.0 * s;
            kinds[k] = [at, y, bw, bh];
            at += bw + 4.0 * s;
        }
    }
    let refresh_w = button_width("Refresh", s);
    let refresh = [x + w - refresh_w, y, refresh_w, bh];
    let y2 = y + bh + 8.0 * s;
    let repository_label = [x, y2, 92.0 * s, bh];
    let repository = [x + 96.0 * s, y2, (300.0 * s).min(w * 0.3), bh];
    let auto_w = button_width("Auto-download: Off", s);
    let auto = [repository[0] + repository[2] + 12.0 * s, y2, auto_w, bh];
    let mine_w = button_width("Downloaded only", s);
    let mine = [x + w - mine_w, y2, mine_w, bh];
    let hide_w = button_width("Hide installed", s);
    let hide_installed = [mine[0] - 8.0 * s - hide_w, y2, hide_w, bh];
    let summary = [x, y2 + bh + 6.0 * s, w, 22.0 * s];
    let top = summary[1] + summary[3] + 6.0 * s;
    let grid = [x, top, w, (card[1] + card[3] - 12.0 * s - top).max(ROW_H * s)];
    DownloadsLayout { search, kinds, refresh, repository_label, repository, auto, mine, hide_installed, summary, grid,
        row_h: ROW_H * s, scale: s }
}

pub fn hit(l: &DownloadsLayout, v: &DownloadsView, p: [f32; 2]) -> Option<DownloadsHit> {
    let on = |b: Bounds| b[2] > 0.0 && flex::contains(b, p);
    if on(l.search) {
        let clear = Painter::field_clear_rect(l.search, l.scale);
        return Some(if !v.search.text.is_empty() && on(clear) { DownloadsHit::SearchClear } else { DownloadsHit::Search });
    }
    if let Some(k) = l.kinds.iter().position(|b| on(*b)) {
        return Some(DownloadsHit::Kind(k));
    }
    for (b, hit) in [(l.refresh, DownloadsHit::Refresh), (l.repository, DownloadsHit::Repository),
        (l.auto, DownloadsHit::Auto), (l.mine, DownloadsHit::Mine), (l.hide_installed, DownloadsHit::HideInstalled)]
    {
        if on(b) {
            return Some(hit);
        }
    }
    if !on(l.grid) {
        return None;
    }
    for slot in 0..l.shown(v) {
        let tile = l.tile(slot);
        if on(tile) {
            let index = v.first_row * COLUMNS + slot;
            let removable = matches!(v.tiles[slot].state, TileState::Downloaded | TileState::Update);
            return Some(if removable && on(l.remove(tile)) { DownloadsHit::Remove(index) }
                else { DownloadsHit::Tile(index) });
        }
    }
    Some(DownloadsHit::Grid)
}

pub(in crate::ui) fn draw(p: &mut Painter, v: &SettingsView, view: &DownloadsView, l: &DownloadsLayout) {
    let c = p.c;
    let s = l.scale;
    let hover = match v.hover { Some(Hit::Downloads(hit)) => Some(hit), _ => None };

    p.field(l.search, &view.search, "Search models...", false);
    for (k, label) in KINDS.iter().enumerate() {
        if view.kinds[k] {
            neon_button(p, l.kinds[k], label, view.kind == k, true, hover == Some(DownloadsHit::Kind(k)));
        }
    }
    neon_button(p, l.refresh, "Refresh", false, true, hover == Some(DownloadsHit::Refresh));
    p.text(l.repository_label, "Repository", size::SMALL, c.dim);
    p.field(l.repository, &view.repository, "https://...", false);
    neon_button(p, l.auto, if view.auto { "Auto-download: On" } else { "Auto-download: Off" }, view.auto, true,
        hover == Some(DownloadsHit::Auto));
    neon_button(p, l.mine, "Downloaded only", view.mine, true, hover == Some(DownloadsHit::Mine));
    neon_button(p, l.hide_installed, "Hide installed", view.hide_installed, true,
        hover == Some(DownloadsHit::HideInstalled));
    p.text(l.summary, &view.summary, size::BODY, c.dim);
    if let Some(status) = &view.status {
        let w = p.width(&view.summary, size::BODY) + 24.0 * s;
        p.text([l.summary[0] + w, l.summary[1], (l.summary[2] - w).max(0.0), l.summary[3]], status, size::SMALL, c.amber);
    }
    if view.tiles.is_empty() {
        p.text([l.grid[0] + 4.0 * s, l.grid[1] + 8.0 * s, l.grid[2], 24.0 * s], &view.empty, size::BODY, c.faint);
        return;
    }
    for (slot, tile) in view.tiles.iter().take(l.shown(view)).enumerate() {
        let index = view.first_row * COLUMNS + slot;
        let b = l.tile(slot);
        let hot = matches!(hover, Some(DownloadsHit::Tile(i) | DownloadsHit::Remove(i)) if i == index);
        p.fill(b, if hot { alpha(c.cyan, 0.09) } else { [0.55, 0.75, 1.0, 0.028] });
        p.outline(b, 1.0, if tile.in_use { alpha(c.cyan, 0.9) } else if hot { alpha(c.cyan, 0.6) }
            else { alpha(c.faint, 0.20) });
        let side = (b[3] - 50.0 * s).min(b[2] - 12.0 * s).max(8.0);
        let icon = [b[0] + (b[2] - side) * 0.5, b[1] + 6.0 * s, side, side];
        p.fill(icon, [0.0, 0.0, 0.0, 1.0]);
        if !p.portrait(icon, &tile.icon) {
            p.text_center(icon, "?", size::PANE, c.faint);
        }
        if !tile.kind.is_empty() {
            p.text([b[0] + 5.0 * s, b[1] + 3.0 * s, b[2] * 0.5, 14.0 * s], tile.kind, size::MICRO, alpha(c.dim, 0.9));
        }
        let name = [b[0] + 6.0 * s, icon[1] + side + 3.0 * s, b[2] - 12.0 * s, 18.0 * s];
        p.text_center(name, &tile.name, size::SMALL, if hot { c.bright } else { c.text });
        let tone = match tile.state {
            TileState::Available => c.cyan,
            TileState::Update => c.amber,
            TileState::Downloading => c.faint,
            TileState::Downloaded | TileState::Installed => if tile.in_use { c.cyan } else { c.dim },
        };
        p.text_center([name[0], name[1] + 18.0 * s, name[2], 16.0 * s], &tile.detail, size::MICRO, tone);
        if hot && matches!(tile.state, TileState::Downloaded | TileState::Update) {
            let x = l.remove(b);
            let over = hover == Some(DownloadsHit::Remove(index));
            p.fill(x, if over { alpha(c.danger, 0.55) } else { [0.0, 0.0, 0.0, 0.7] });
            p.outline(x, 1.0, alpha(c.danger, 0.8));
            p.text_center(x, "X", size::MICRO, c.bright);
        }
    }
    if let Some(bar) = l.scrollbar(view) {
        p.fill(bar.track, alpha(c.faint, 0.18));
        p.fill(bar.thumb, alpha(c.cyan, 0.7));
    }
}

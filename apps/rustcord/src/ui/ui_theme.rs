//! Whole-UI themes (Settings → Appearance → UI Themes): how RustCord's
//! interface is shaped and how it moves, on top of its colour theme.
//!
//! Classic is Discord's own look and the default. macOS turns the server
//! list into a Dock that magnifies under the pointer (see `dock.rs`), gives
//! buttons, rows and fields rounder corners (not the chat), and makes the
//! window see-through where the system can blur what is behind it (see
//! `backdrop.rs`), as see-through as its card's cog sets.

use std::sync::atomic::{AtomicU8, Ordering};

use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Sense, Stroke, Ui};

use crate::style::{icon, icon_font, Theme};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UiTheme {
    #[default]
    Classic,
    MacOs,
    /// Crimson red-accented controls, without importing Discord CSS.
    Crimson,
}

impl UiTheme {
    /// In the order Settings shows them.
    pub const ALL: [UiTheme; 3] = [UiTheme::Classic, UiTheme::MacOs, UiTheme::Crimson];

    /// The name saved in prefs.json.
    fn key(self) -> &'static str {
        match self {
            UiTheme::Classic => "classic",
            UiTheme::MacOs => "macos",
            UiTheme::Crimson => "crimson",
        }
    }

    fn from_key(key: &str) -> Self {
        match key {
            "macos" => UiTheme::MacOs,
            "crimson" | "chillax" => UiTheme::Crimson,
            _ => UiTheme::Classic,
        }
    }

    /// Its name in Settings ("macOS" is a name and stays as it is).
    pub fn name(self) -> String {
        match self {
            UiTheme::Classic => crate::i18n::tr("Classic").to_string(),
            UiTheme::MacOs => "macOS".to_string(),
            UiTheme::Crimson => "Crimson".to_string(),
        }
    }

    fn description(self) -> &'static str {
        match self {
            UiTheme::Classic => "Discord's own look.",
            UiTheme::MacOs => "A see-through window, pill-shaped controls and a server list that magnifies like the Dock.",
            UiTheme::Crimson => "A rounded interface with red accents and optional wallpaper.",
        }
    }

    /// The server list magnifies under the pointer like macOS's Dock.
    pub fn dock(self) -> bool {
        self == UiTheme::MacOs
    }

    /// Buttons, list rows and fields are rounder (the chat excepted).
    pub fn pills(self) -> bool {
        matches!(self, UiTheme::MacOs | UiTheme::Crimson)
    }

    /// The window is see-through where the system can blur what's behind it.
    pub fn see_through(self) -> bool {
        self == UiTheme::MacOs
    }
}

impl serde::Serialize for UiTheme {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.key())
    }
}

impl<'de> serde::Deserialize<'de> for UiTheme {
    /// A theme this version doesn't know (saved by a newer RustCord) reads as
    /// Classic instead of making the whole prefs file unreadable.
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = serde_json::Value::deserialize(d)?;
        Ok(v.as_str().map(UiTheme::from_key).unwrap_or_default())
    }
}

/// The theme in use, for drawing code that has no preferences at hand.
static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn current() -> UiTheme {
    match CURRENT.load(Ordering::Relaxed) {
        1 => UiTheme::MacOs,
        2 => UiTheme::Crimson,
        _ => UiTheme::Classic,
    }
}

pub fn set_current(theme: UiTheme) {
    CURRENT.store(theme as u8, Ordering::Relaxed);
}

/// The corners of a control with `short` as its short side: one-third
/// for macOS and a full pill for Crimson, never less round than `was`.
fn soft_corner(theme: UiTheme, short: f32, was: f32) -> f32 {
    // Crimson's filled buttons use a 45 px radius: make native controls
    // fully pill-shaped. macOS keeps its softer one-third corner treatment.
    let preferred = if theme == UiTheme::Crimson { short / 2.0 } else { short / 3.0 };
    preferred.max(was).min(short / 2.0)
}

/// The short side up to which a rounded box counts as a control (a button,
/// a list row, a field, a tab, a chip, a one-line tooltip).
const PILL_MAX: f32 = 44.0;

/// Where the pill pass leaves the shapes alone this frame: (layer, area).
fn kept_id() -> egui::Id {
    egui::Id::new("ui_theme_kept")
}

/// Keeps what `ui` draws on its layer within its clip rect as it is under
/// a pill theme: the chat (messages and message box) keeps Discord's
/// corners, only the rest of RustCord gets rounder.
pub fn keep_as_is(ui: &Ui) {
    if current().pills() {
        let area = (ui.layer_id(), ui.clip_rect());
        ui.ctx().data_mut(|d| d.get_temp_mut_or_default::<Vec<(egui::LayerId, Rect)>>(kept_id()).push(area));
    }
}

/// Under a pill theme every control drawn this frame gets rounder: one pass
/// over the frame's shapes just before they are drawn, rather than the
/// theme in each of the few hundred places that round a corner. Left as
/// they are: the chat (`keep_as_is`), pictures, boxes with square corners
/// or only some corners rounded (they join something), small squares
/// (checkboxes) and anything bigger than a control (cards, dialogs, embeds).
pub fn round_into_pills(ctx: &egui::Context) {
    let kept: Vec<(egui::LayerId, Rect)> = ctx.data_mut(|d| d.remove_temp(kept_id())).unwrap_or_default();
    let mut layers: Vec<egui::LayerId> = ctx.memory(|m| m.layer_ids().collect());
    if !layers.contains(&egui::LayerId::background()) {
        layers.push(egui::LayerId::background());
    }
    ctx.graphics_mut(|g| {
        for layer in layers {
            let keep: Vec<Rect> = kept.iter().filter(|(l, _)| *l == layer).map(|(_, r)| *r).collect();
            let list = g.entry(layer);
            for i in 0..list.next_idx().0 {
                list.mutate_shape(egui::layers::ShapeIdx(i), |s| pill(&mut s.shape, s.clip_rect, &keep));
            }
        }
    });
}

fn pill(shape: &mut egui::Shape, clip: Rect, keep: &[Rect]) {
    match shape {
        egui::Shape::Vec(shapes) => shapes.iter_mut().for_each(|s| pill(s, clip, keep)),
        egui::Shape::Rect(r) => {
            let c = r.rounding;
            if r.fill_texture_id != egui::TextureId::default() || c.nw <= 0.0 || c.nw != c.ne || c.nw != c.sw || c.nw != c.se {
                return;
            }
            let (short, long) = (r.rect.width().min(r.rect.height()), r.rect.width().max(r.rect.height()));
            if short > PILL_MAX || (long < 26.0 && long - short < 4.0) {
                return;
            }
            // In the chat when what shows of it lies there.
            let seen = r.rect.intersect(clip);
            if keep.iter().any(|k| k.contains_rect(seen)) {
                return;
            }
            r.rounding = egui::Rounding::same(soft_corner(current(), short, c.nw));
        }
        _ => {}
    }
}

/// The macOS theme's transparency out of the box, in percent.
pub const TRANSPARENCY: f32 = 50.0;

/// What the UI Themes picker did this frame.
#[derive(Default)]
pub struct Picked {
    /// The card clicked.
    pub theme: Option<UiTheme>,
    /// The transparency slider moved (show it now) / was let go (save it).
    pub transparency_moved: bool,
    pub transparency_done: bool,
    /// "Stay see-through when unfocused" was flipped.
    pub unfocused_changed: bool,
}

/// The see-through theme's own settings, under its card's cog.
pub struct GlassSettings<'a> {
    /// How see-through, in percent.
    pub transparency: &'a mut f32,
    /// See-through while another window is active too.
    pub unfocused: &'a mut bool,
    /// This system can't show it.
    pub unavailable: bool,
}

/// Settings → Appearance → UI Themes: a card per theme with a picture of
/// RustCord in it, its name and what it changes. The see-through theme's
/// card has a cog for how see-through it is and whether it stays so while
/// another window is active (`glass`).
pub fn picker(ui: &mut Ui, t: &Theme, selected: UiTheme, mut glass: GlassSettings) -> Picked {
    const GAP: f32 = 16.0;
    // Three to a row, like the colour swatches leave room for more themes.
    let card_w = ((ui.available_width() - 2.0 * GAP) / 3.0).floor().max(120.0);
    let preview_h = (card_w * 0.66).round();
    let mut out = Picked::default();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        for theme in UiTheme::ALL {
            let (resp, cog) = card(ui, t, theme, theme == selected, vec2(card_w, preview_h));
            if resp.clicked() && theme != selected {
                out.theme = Some(theme);
            }
            if let Some(cog) = cog {
                glass_popover(ui, t, &cog, &mut glass, &mut out);
            }
        }
    });
    out
}

/// One theme's card: the picture, then its name and description, centred.
/// Also returns its cog, on a see-through theme.
fn card(ui: &mut Ui, t: &Theme, theme: UiTheme, selected: bool, preview: egui::Vec2) -> (egui::Response, Option<egui::Response>) {
    let name = theme.name();
    let desc = crate::i18n::tr(theme.description());
    let name_galley = ui.painter().layout(name, crate::style::medium(16.0), t.header_primary, preview.x);
    let desc_galley = ui.painter().layout(desc.to_string(), egui::FontId::proportional(12.0), t.text_muted, preview.x - 8.0);
    let height = preview.y + 10.0 + name_galley.size().y + 2.0 + desc_galley.size().y;
    let (rect, resp) = ui.allocate_exact_size(vec2(preview.x, height), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if !ui.is_rect_visible(rect) {
        return (resp, None);
    }
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    let frame = Rect::from_min_size(rect.min, preview);
    let window = frame.shrink(8.0);
    // (Its own click target, on top of the card's.)
    let cog = theme.see_through().then(|| {
        let at = Rect::from_center_size(pos2(window.right() - 16.0, window.top() + 16.0), vec2(26.0, 26.0));
        ui.interact(at, resp.id.with("cog"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(crate::i18n::tr("Settings"))
    });
    let p = ui.painter();
    // The card, as the Default Themes swatches draw theirs: a hairline that
    // lightens on hover, the theme's accent with a check when picked.
    p.rect_filled(frame, 8.0, t.bg_secondary_alt);
    paint_picture(ui, theme, window);
    // Hovered: the picture brightens a touch.
    if hover > 0.0 && !selected {
        p.rect_filled(window, 6.0, Color32::from_white_alpha((10.0 * hover) as u8));
    }
    let stroke = if selected {
        Stroke::new(2.0_f32, t.accent)
    } else {
        Stroke::new(1.0_f32, crate::style::overlay(0.24).lerp_to_gamma(t.interactive_hover, hover))
    };
    p.rect_stroke(frame, 8.0, stroke);
    if selected {
        let c = frame.right_top() + vec2(-2.0, 2.0);
        p.circle_filled(c, 10.0, t.accent);
        p.text(c, Align2::CENTER_CENTER, icon::CHECK, icon_font(11.0), Color32::WHITE);
    }
    if let Some(cog) = &cog {
        let open = ui.memory(|m| m.is_popup_open(popover_id(cog)));
        let c = cog.rect.center();
        p.circle_filled(c, 13.0, Color32::from_black_alpha(if cog.hovered() || open { 210 } else { 150 }));
        p.text(c, Align2::CENTER_CENTER, icon::SETTINGS, icon_font(15.0), Color32::WHITE);
    }
    let name_at = pos2(rect.center().x - name_galley.size().x / 2.0, frame.bottom() + 10.0);
    let desc_at = pos2(rect.center().x - desc_galley.size().x / 2.0, name_at.y + name_galley.size().y + 2.0);
    p.galley(name_at, name_galley, t.header_primary);
    p.galley(desc_at, desc_galley, t.text_muted);
    (resp, cog)
}

/// The size of the theme pictures, in pixels (a 1300 × 800 window).
const PICTURE: egui::Vec2 = vec2(640.0, 394.0);

/// The theme's picture. Classic and macOS use captured RustCord windows;
/// Crimson is drawn natively so its preview reflects the native palette and
/// rounded controls rather than showing a misleading Classic screenshot.
fn paint_picture(ui: &Ui, theme: UiTheme, window: Rect) {
    if theme == UiTheme::Crimson {
        paint_crimson_preview(ui, window);
        return;
    }
    let (uri, bytes): (&str, &'static [u8]) = match theme {
        UiTheme::Classic => ("bytes://ui-theme-classic.webp", include_bytes!("../../assets/ui-themes/classic.webp")),
        UiTheme::MacOs => ("bytes://ui-theme-macos.webp", include_bytes!("../../assets/ui-themes/macos.webp")),
        UiTheme::Crimson => unreachable!("Crimson has its own native preview"),
    };
    let (picture, shown) = (PICTURE.x / PICTURE.y, window.width() / window.height().max(1.0));
    let uv = if shown < picture { vec2(shown / picture, 1.0) } else { vec2(1.0, picture / shown) };
    egui::Image::new(egui::ImageSource::Bytes { uri: uri.into(), bytes: egui::load::Bytes::Static(bytes) })
        .uv(Rect::from_min_size(egui::Pos2::ZERO, uv))
        .rounding(6.0)
        .paint_at(ui, window);
}

/// A compact, deliberately non-interactive mock of RustCord's native layout.
/// It gives the Crimson card its own look without shipping a fake screenshot.
fn paint_crimson_preview(ui: &Ui, window: Rect) {
    if window.width() < 80.0 || window.height() < 50.0 {
        return;
    }

    let p = ui.painter().with_clip_rect(window);
    let bg = Color32::from_rgb(18, 18, 18);
    let rail = Color32::from_rgb(36, 36, 36);
    let panel = Color32::from_rgb(36, 36, 36);
    let raised = Color32::from_rgb(51, 49, 53);
    let border = Color32::from_rgb(78, 78, 82);
    let red = Color32::from_rgb(251, 84, 84);
    let muted = Color32::from_rgb(157, 157, 157);
    let text = Color32::from_rgb(220, 221, 222);
    let soft_text = Color32::from_rgb(185, 187, 190);

    let w = window.width();
    let h = window.height();
    let server_w = w * 0.105;
    let channel_w = w * 0.255;
    let chat_left = window.left() + server_w + channel_w;
    let header_h = h * 0.145;
    let message_left = chat_left + w * 0.035;

    p.rect_filled(window, 6.0, bg);
    p.rect_filled(Rect::from_min_max(window.min, pos2(window.left() + server_w, window.bottom())), 0.0, rail);
    p.rect_filled(Rect::from_min_max(pos2(window.left() + server_w, window.top()), pos2(chat_left, window.bottom())), 0.0, panel);
    p.rect_filled(Rect::from_min_max(pos2(chat_left, window.top()), pos2(window.right(), window.top() + header_h)), 0.0, panel);
    p.line_segment([pos2(chat_left, window.top()), pos2(chat_left, window.bottom())], Stroke::new(0.7, border));
    p.line_segment([pos2(chat_left, window.top() + header_h), pos2(window.right(), window.top() + header_h)], Stroke::new(0.7, border));

    // Server rail: one active red server among muted round icons.
    let server_r = (server_w * 0.29).max(3.0);
    for i in 0..6 {
        let center = pos2(window.left() + server_w * 0.5, window.top() + h * (0.14 + i as f32 * 0.145));
        let color = if i == 1 { red } else { Color32::from_rgb(64, 64, 64) };
        p.circle_filled(center, server_r, color);
        if i == 1 {
            p.circle_stroke(center, server_r + 1.5, Stroke::new(1.0, Color32::WHITE));
        }
    }
    p.rect_filled(
        Rect::from_min_max(pos2(window.left() + server_w * 0.22, window.top() + h * 0.045), pos2(window.left() + server_w * 0.78, window.top() + h * 0.055)),
        2.0,
        red,
    );

    // Channel column.
    p.text(
        pos2(window.left() + server_w + channel_w * 0.12, window.top() + h * 0.095),
        Align2::LEFT_CENTER,
        "CRIMSON",
        egui::FontId::proportional((h * 0.052).max(7.0)),
        text,
    );
    p.line_segment(
        [pos2(window.left() + server_w + 5.0, window.top() + header_h), pos2(chat_left - 5.0, window.top() + header_h)],
        Stroke::new(0.7, border),
    );
    let channel_names = ["general", "announcements", "memes", "screenshots", "voice lounge"];
    for (i, name) in channel_names.iter().enumerate() {
        let y = window.top() + header_h + h * (0.12 + i as f32 * 0.105);
        if i == 0 {
            let row = Rect::from_min_size(
                pos2(window.left() + server_w + 5.0, y - h * 0.045),
                vec2(channel_w - 10.0, h * 0.09),
            );
            p.rect_filled(row, 4.0, Color32::from_rgba_unmultiplied(251, 84, 84, 34));
        }
        p.text(
            pos2(window.left() + server_w + channel_w * 0.16, y),
            Align2::LEFT_CENTER,
            format!("# {name}"),
            egui::FontId::proportional((h * 0.043).max(6.0)),
            if i == 0 { Color32::from_rgb(255, 116, 116) } else { muted },
        );
    }

    // Chat header and a few abstract message groups.
    p.text(
        pos2(chat_left + w * 0.035, window.top() + header_h * 0.5),
        Align2::LEFT_CENTER,
        "#  general",
        egui::FontId::proportional((h * 0.058).max(8.0)),
        text,
    );
    p.circle_filled(pos2(window.right() - w * 0.055, window.top() + header_h * 0.5), (h * 0.022).max(2.0), red);

    let rows = [
        (0.235, Color32::from_rgb(111, 143, 202), "Nova", 0.56, 0.39),
        (0.425, Color32::from_rgb(188, 123, 158), "Mika", 0.72, 0.48),
        (0.625, Color32::from_rgb(115, 166, 139), "You", 0.47, 0.31),
    ];
    for (fraction, avatar, name, line_a, line_b) in rows {
        let y = window.top() + h * fraction;
        let radius = (h * 0.038).max(3.0);
        p.circle_filled(pos2(message_left + radius, y), radius, avatar);
        p.text(
            pos2(message_left + radius * 2.5, y - h * 0.025),
            Align2::LEFT_CENTER,
            name,
            egui::FontId::proportional((h * 0.047).max(6.5)),
            text,
        );
        let line_y = y + h * 0.035;
        p.rect_filled(
            Rect::from_min_size(pos2(message_left + radius * 2.5, line_y), vec2(w * line_a * 0.58, (h * 0.018).max(2.0))),
            2.0,
            soft_text,
        );
        p.rect_filled(
            Rect::from_min_size(pos2(message_left + radius * 2.5, line_y + h * 0.035), vec2(w * line_b * 0.58, (h * 0.016).max(2.0))),
            2.0,
            muted,
        );
    }

    // Message composer, separated from the chat by a red-accented focus edge.
    let input = Rect::from_min_max(
        pos2(chat_left + w * 0.025, window.bottom() - h * 0.145),
        pos2(window.right() - w * 0.025, window.bottom() - h * 0.045),
    );
    p.rect_filled(input, 5.0, raised);
    p.rect_stroke(input, 5.0, Stroke::new(0.8, border));
    p.text(
        pos2(input.left() + w * 0.025, input.center().y),
        Align2::LEFT_CENTER,
        "Message #general",
        egui::FontId::proportional((h * 0.043).max(6.0)),
        muted,
    );
    p.circle_filled(pos2(input.right() - w * 0.035, input.center().y), (h * 0.022).max(2.0), red);
    p.rect_stroke(window, 6.0, Stroke::new(0.8, border));
}

fn popover_id(cog: &egui::Response) -> egui::Id {
    cog.id.with("transparency")
}

/// Under the cog: how see-through the window is, on Discord's slider, and
/// whether it stays see-through while another window is active. Closes on a
/// click elsewhere or Esc.
fn glass_popover(ui: &Ui, t: &Theme, cog: &egui::Response, glass: &mut GlassSettings, out: &mut Picked) {
    let id = popover_id(cog);
    if cog.clicked() {
        // (An egui popup, so the Settings window lets it stay on top.)
        ui.memory_mut(|m| m.toggle_popup(id));
    }
    if !ui.memory(|m| m.is_popup_open(id)) {
        return;
    }
    const WIDTH: f32 = 280.0;
    let at = pos2(cog.rect.right() + 8.0 - WIDTH, cog.rect.bottom() + 8.0);
    let area = egui::Area::new(id).order(egui::Order::Foreground).fixed_pos(at).constrain(true).show(ui.ctx(), |ui| {
        egui::Frame::none()
            .fill(t.bg_floating)
            .rounding(8.0)
            .stroke(Stroke::new(1.0_f32, t.border_subtle))
            .shadow(egui::epaint::Shadow { offset: vec2(0.0, 6.0), blur: 20.0, spread: 0.0, color: Color32::from_black_alpha(100) })
            .inner_margin(egui::Margin { left: 8.0, right: 8.0, top: 4.0, bottom: 12.0 })
            .show(ui, |ui| {
                ui.set_width(WIDTH - 16.0);
                let (moved, done) = super::voice_menu::slider_row(ui, t, id.with("slider"), "Transparency", glass.transparency, 100.0);
                out.transparency_moved |= moved;
                out.transparency_done |= done;
                let note = |ui: &mut Ui, text: &str| {
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        ui.add(egui::Label::new(egui::RichText::new(crate::i18n::tr(text)).size(12.0).color(t.text_muted)).wrap());
                    });
                };
                note(ui, "How much of what is behind RustCord shows through its window.");
                ui.add_space(14.0);
                ui.horizontal_top(|ui| {
                    ui.add_space(8.0);
                    let text_w = ui.available_width() - 40.0 - 16.0;
                    ui.vertical(|ui| {
                        ui.set_width(text_w);
                        let label = egui::RichText::new(crate::i18n::tr("Stay see-through when unfocused")).font(crate::style::medium(14.0)).color(t.text_normal);
                        ui.add(egui::Label::new(label).wrap());
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        ui.add_space(8.0);
                        out.unfocused_changed |= super::settings::switch(ui, t, glass.unfocused).changed();
                    });
                });
                ui.add_space(4.0);
                note(ui, "When off, RustCord turns solid while you use another window, like Windows' own see-through windows.");
                if glass.unavailable {
                    ui.add_space(6.0);
                    note(ui, "The see-through window needs Windows 11 22H2 or later, so here the panels stay opaque.");
                }
            });
    });
    let pressed_elsewhere = ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !area.response.rect.contains(p) && !cog.rect.contains(p)));
    if pressed_elsewhere || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui.memory_mut(|m| m.close_popup());
    }
}

const CRIMSON_WALLPAPER_MAX_BYTES: u64 = 20 * 1024 * 1024;
const CRIMSON_WALLPAPER_MAX_PIXELS: u64 = 16 * 1024 * 1024;
const CRIMSON_WALLPAPER_MAX_WIDTH: u32 = 3840;
const CRIMSON_WALLPAPER_MAX_HEIGHT: u32 = 2160;

/// The decoded Crimson wallpaper, cached against its file identity.
#[derive(Clone)]
struct CachedCrimsonWallpaper {
    path: String,
    byte_len: u64,
    modified: Option<std::time::SystemTime>,
    texture: egui::TextureHandle,
}

/// egui cache key for the selected Crimson wallpaper.
fn crimson_wallpaper_id() -> egui::Id {
    egui::Id::new("crimson_wallpaper_texture")
}

/// Decode a user-selected local image once and keep its GPU texture with the
/// egui context. The file and decoded dimensions are bounded before upload.
pub fn load_crimson_wallpaper(ctx: &egui::Context, path: &std::path::Path) -> Result<(), String> {
    let metadata = std::fs::metadata(path).map_err(|e| format!("Couldn't read that image: {e}"))?;
    if !metadata.is_file() {
        return Err("Choose an image file.".into());
    }
    if metadata.len() > CRIMSON_WALLPAPER_MAX_BYTES {
        return Err("The wallpaper file must be 20 MB or smaller.".into());
    }

    let (width, height) = image::image_dimensions(path).map_err(|e| format!("Couldn't read the image dimensions: {e}"))?;
    let pixels = u64::from(width) * u64::from(height);
    if width == 0 || height == 0 || pixels > CRIMSON_WALLPAPER_MAX_PIXELS {
        return Err("The wallpaper must be no larger than 16 megapixels.".into());
    }

    let decoded = image::open(path).map_err(|e| format!("Couldn't decode that image: {e}"))?;
    // Bound GPU memory even for large but otherwise acceptable photographs.
    let rgba = decoded.thumbnail(CRIMSON_WALLPAPER_MAX_WIDTH, CRIMSON_WALLPAPER_MAX_HEIGHT).to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    let pixels = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    let texture = ctx.load_texture("crimson-wallpaper", pixels, egui::TextureOptions::LINEAR);
    let saved_path = path.to_string_lossy().into_owned();
    let modified = metadata.modified().ok();
    let cached = CachedCrimsonWallpaper { path: saved_path, byte_len: metadata.len(), modified, texture };
    ctx.data_mut(|d| d.insert_temp(crimson_wallpaper_id(), cached));
    Ok(())
}

/// Load the saved wallpaper at startup (or after a preference file was
/// edited). Returns true only when a usable texture is cached.
pub fn ensure_crimson_wallpaper(ctx: &egui::Context, path: Option<&str>) -> bool {
    let Some(path) = path else {
        clear_crimson_wallpaper(ctx);
        return false;
    };
    let metadata = match std::fs::metadata(path) {
        Ok(metadata) if metadata.is_file() && metadata.len() <= CRIMSON_WALLPAPER_MAX_BYTES => metadata,
        _ => {
            clear_crimson_wallpaper(ctx);
            return false;
        }
    };
    let modified = metadata.modified().ok();
    if ctx.data(|d| d.get_temp::<CachedCrimsonWallpaper>(crimson_wallpaper_id()))
        .is_some_and(|cached| cached.path == path && cached.byte_len == metadata.len() && cached.modified == modified)
    {
        return true;
    }
    match load_crimson_wallpaper(ctx, std::path::Path::new(path)) {
        Ok(()) => true,
        Err(_) => {
            clear_crimson_wallpaper(ctx);
            false
        }
    }
}

/// Whether the saved path currently has a decoded texture in this window.
pub fn has_crimson_wallpaper(ctx: &egui::Context, path: Option<&str>) -> bool {
    ensure_crimson_wallpaper(ctx, path)
}

/// Forget the current wallpaper texture. The user-selected file itself is
/// never changed or deleted.
pub fn clear_crimson_wallpaper(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.remove_temp::<CachedCrimsonWallpaper>(crimson_wallpaper_id());
    });
}

/// Paint the selected image behind the native panels, preserving its aspect
/// ratio and centring the crop. The panel transparency is handled by the
/// native surface renderer; this overlay only controls image dimming.
pub fn paint_crimson_backdrop(ctx: &egui::Context, dim: f32) {
    let rect = ctx.screen_rect();
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let painter = ctx.layer_painter(egui::LayerId::background());
    if let Some(cached) = ctx.data(|d| d.get_temp::<CachedCrimsonWallpaper>(crimson_wallpaper_id())) {
        let texture = &cached.texture;
        let size = texture.size_vec2();
        if size.x > 0.0 && size.y > 0.0 {
            let image_aspect = size.x / size.y;
            let view_aspect = rect.width() / rect.height();
            let uv = if view_aspect < image_aspect {
                let visible = view_aspect / image_aspect;
                Rect::from_min_max(pos2((1.0 - visible) * 0.5, 0.0), pos2((1.0 + visible) * 0.5, 1.0))
            } else {
                let visible = image_aspect / view_aspect;
                Rect::from_min_max(pos2(0.0, (1.0 - visible) * 0.5), pos2(1.0, (1.0 + visible) * 0.5))
            };
            painter.image(texture.id(), rect, uv, Color32::WHITE);
        } else {
            paint_crimson_gradient(&painter, rect);
        }
    } else {
        paint_crimson_gradient(&painter, rect);
    }

    let alpha = (dim.clamp(0.0, 80.0) * 2.55).round() as u8;
    if alpha > 0 {
        painter.rect_filled(rect, 0.0, Color32::from_black_alpha(alpha));
    }
}

/// An original, built-in Crimson backdrop for users who haven't selected a
/// local image. A small interpolated mesh gives a soft red-charcoal glow
/// without bundling the upstream remote wallpaper or any third-party artwork.
fn paint_crimson_gradient(painter: &egui::Painter, rect: Rect) {
    let colors = [
        [Color32::from_rgb(15, 17, 24), Color32::from_rgb(39, 19, 26), Color32::from_rgb(20, 18, 27)],
        [Color32::from_rgb(23, 18, 27), Color32::from_rgb(73, 32, 42), Color32::from_rgb(41, 21, 29)],
        [Color32::from_rgb(16, 21, 28), Color32::from_rgb(36, 23, 34), Color32::from_rgb(17, 18, 24)],
    ];
    let mut mesh = egui::Mesh::default();
    for (y, row) in colors.iter().enumerate() {
        for (x, color) in row.iter().enumerate() {
            let at = pos2(rect.left() + rect.width() * x as f32 * 0.5, rect.top() + rect.height() * y as f32 * 0.5);
            mesh.colored_vertex(at, *color);
        }
    }
    for y in 0..2u32 {
        for x in 0..2u32 {
            let top_left = y * 3 + x;
            let top_right = top_left + 1;
            let bottom_left = top_left + 3;
            let bottom_right = bottom_left + 1;
            mesh.add_triangle(top_left, top_right, bottom_left);
            mesh.add_triangle(top_right, bottom_right, bottom_left);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Dev aid (`RUSTCORD_DEV_WALLPAPER=1`): a soft wallpaper of four colours
/// behind the see-through window, which a window capture then shows (the
/// system's blur never reaches one). For the UI Themes picture.
pub fn dev_wallpaper(ctx: &egui::Context) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| crate::diagnostics::dev_var_os("RUSTCORD_DEV_WALLPAPER").is_some()) {
        return;
    }
    let r = ctx.screen_rect();
    let corners = [
        Color32::from_rgb(58, 92, 196),
        Color32::from_rgb(132, 74, 178),
        Color32::from_rgb(214, 112, 96),
        Color32::from_rgb(92, 64, 150),
    ];
    let mut mesh = egui::Mesh::default();
    for (i, q) in [r.left_top(), r.right_top(), r.left_bottom(), r.right_bottom()].into_iter().enumerate() {
        mesh.colored_vertex(q, corners[i]);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    ctx.layer_painter(egui::LayerId::background()).add(egui::Shape::mesh(mesh));
}


#[cfg(test)]
mod crimson_tests {
    use super::*;

    #[test]
    fn crimson_theme_is_persisted_and_restored() {
        assert_eq!(UiTheme::Crimson.key(), "crimson");
        assert_eq!(UiTheme::from_key("crimson"), UiTheme::Crimson);
        assert_eq!(UiTheme::from_key("chillax"), UiTheme::Crimson, "legacy preference keys remain readable");
        let encoded = serde_json::to_string(&UiTheme::Crimson).unwrap();
        assert_eq!(encoded, "\"crimson\"");
        assert_eq!(serde_json::from_str::<UiTheme>(&encoded).unwrap(), UiTheme::Crimson);
        assert_eq!(serde_json::from_str::<UiTheme>(r#""chillax""#).unwrap(), UiTheme::Crimson);
    }

    #[test]
    fn crimson_uses_pills_without_enabling_glass_or_dock() {
        assert!(UiTheme::Crimson.pills());
        assert!(!UiTheme::Crimson.see_through());
        assert!(!UiTheme::Crimson.dock());
    }

    #[test]
    fn crimson_controls_are_rounder_than_the_macos_control_pass() {
        assert_eq!(soft_corner(UiTheme::Crimson, 36.0, 0.0), 18.0);
        assert_eq!(soft_corner(UiTheme::MacOs, 36.0, 0.0), 12.0);
        assert_eq!(soft_corner(UiTheme::Crimson, 36.0, 15.0), 18.0);
    }

    #[test]
    fn crimson_uses_a_native_gradient_when_no_wallpaper_is_selected() {
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| paint_crimson_backdrop(ctx, 28.0));
    }

    #[test]
    fn crimson_wallpaper_roundtrips_through_the_texture_cache() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("rustcord-crimson-wallpaper-{}-{nonce}.png", std::process::id()));
        image::RgbaImage::from_pixel(8, 4, image::Rgba([32, 64, 128, 255])).save(&path).unwrap();

        let ctx = egui::Context::default();
        assert!(load_crimson_wallpaper(&ctx, &path).is_ok());
        let saved = path.to_string_lossy().into_owned();
        assert!(has_crimson_wallpaper(&ctx, Some(&saved)));

        paint_crimson_backdrop(&ctx, 28.0);
        clear_crimson_wallpaper(&ctx);
        assert!(!has_crimson_wallpaper(&ctx, Some(&saved)));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_missing_saved_crimson_wallpaper_drops_the_stale_texture() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("rustcord-crimson-stale-{}-{nonce}.png", std::process::id()));
        image::RgbaImage::from_pixel(2, 2, image::Rgba([12, 24, 36, 255])).save(&path).unwrap();

        let ctx = egui::Context::default();
        load_crimson_wallpaper(&ctx, &path).unwrap();
        let saved = path.to_string_lossy().into_owned();
        assert!(has_crimson_wallpaper(&ctx, Some(&saved)));

        std::fs::remove_file(&path).unwrap();
        assert!(!ensure_crimson_wallpaper(&ctx, Some(&saved)));
        assert!(!has_crimson_wallpaper(&ctx, Some(&saved)));
    }

    #[test]
    fn crimson_wallpaper_rejects_oversized_files_before_decoding() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("rustcord-crimson-oversize-{}-{nonce}.png", std::process::id()));
        let file = std::fs::File::create(&path).unwrap();
        file.set_len(20 * 1024 * 1024 + 1).unwrap();

        let ctx = egui::Context::default();
        let error = load_crimson_wallpaper(&ctx, &path).unwrap_err();
        std::fs::remove_file(path).unwrap();
        assert!(error.contains("20 MB"));
    }

    #[test]
    fn crimson_is_available_in_the_appearance_picker() {
        assert!(UiTheme::ALL.contains(&UiTheme::Crimson));
        assert_eq!(UiTheme::Crimson.name(), "Crimson");
    }
}

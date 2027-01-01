//! The gallery of an app group from the bar (Games, Office…): its apps in
//! one of the looks of [`Look`], opened beside the group's tile. The apps the bar has no room for come out as a second, thin bar.

use norbanner_config::{BarFolder, Config};
use norbanner_core::geom::Rect;
use norbanner_theme::Color;

use crate::{
    actions::Action,
    icons,
    render::paint::TextStyle,
    state::{DesktopApp, SystemState},
    strings::word,
    ui::{Ctx, Ui},
};

/// Beyond this many rows the gallery grows wider instead of taller.
const MAX_ROWS: usize = 5;

/// How an open folder shows its apps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// Each on a tile of its own icon's colour.
    Colour,
    /// Icon and name side by side on a wide card.
    Cards,
    /// Large icons alone; the header names the one pointed at.
    Icons,
    /// Grey tiles, all alike.
    Classic,
}

impl Look {
    pub fn of(config: &Config) -> Self {
        match config.bar.folder_style.as_str() {
            "cards" => Self::Cards,
            "icons" => Self::Icons,
            "classic" => Self::Classic,
            _ => Self::Colour,
        }
    }

    /// How many apps a row holds: close to a square, so a few apps show
    /// large side by side and many do not make a long strip.
    fn columns(self, apps: usize) -> usize {
        match self {
            // A card is as wide as three icons.
            Self::Cards => apps.div_ceil(MAX_ROWS).max(1),
            Self::Icons => match apps {
                0..=3 => 3,
                4 | 7 | 8 => 4,
                5 | 6 | 9 => 3,
                _ => apps.div_ceil(MAX_ROWS).max(4),
            },
            Self::Colour | Self::Classic => match apps {
                0..=2 | 4 => 2,
                3 | 5..=9 => 3,
                _ => apps.div_ceil(MAX_ROWS).max(4),
            },
        }
    }

    /// An app's place in the grid, and the side of its tile. `long`: some
    /// name takes two lines.
    fn cell(self, ctx: &Ctx, long: bool) -> (f32, f32, f32) {
        let t = ctx.t;
        let tile = t.folder_tile;
        let (w, h, side) = match self {
            Self::Colour => (
                tile * 1.6,
                tile * 1.06 + name_height(ctx, long) + t.spacing.medium,
                tile * 1.06,
            ),
            Self::Cards => (tile * 3.1, tile * 0.98, tile * 0.86),
            Self::Icons => (tile * 1.12, tile * 1.12, tile),
            Self::Classic => (
                tile * 1.65,
                tile + label_height(ctx) + t.spacing.small,
                tile,
            ),
        };
        (w.round(), h.round(), side.round())
    }
}

fn label_height(ctx: &Ctx) -> f32 {
    ctx.t.font.smaller * 1.9
}

/// The room for the names under the tiles, of one line or two.
fn name_height(ctx: &Ctx, long: bool) -> f32 {
    ctx.t.font.small * if long { 2.9 } else { 1.7 }
}

fn header_height(ctx: &Ctx) -> f32 {
    ctx.t.font.normal * 2.6
}

/// Whether some app's name needs a second line under its tile.
fn long_names(ctx: &Ctx, folder: &BarFolder) -> bool {
    folder
        .apps
        .iter()
        .any(|id| app_name(ctx.state, id).chars().count() > 13)
}

/// The gallery's size for `folder`, or for none.
pub fn size(ctx: &Ctx, folder: Option<&BarFolder>) -> (f32, f32) {
    let look = Look::of(ctx.config);
    let apps = folder.map_or(0, |f| f.apps.len());
    let (cw, ch, _) = look.cell(ctx, folder.is_some_and(|f| long_names(ctx, f)));
    let columns = look.columns(apps);
    let rows = apps.div_ceil(columns).max(1);
    let pad = ctx.t.padding.medium * 2.0;
    (
        columns as f32 * cw + pad,
        header_height(ctx) + rows as f32 * ch + pad,
    )
}

/// The name of the app `id`: the Start menu's, else the file's.
fn app_name(state: &SystemState, id: &str) -> String {
    let name = state
        .apps
        .iter()
        .find(|a| a.id.eq_ignore_ascii_case(id))
        .map(|a| a.name.clone())
        .or_else(|| state.icons.name(id))
        .unwrap_or_else(|| id.rsplit(['\\', '/']).next().unwrap_or(id).to_string());
    plain_name(&name).to_string()
}

/// "WoW.exe - Shortcut" (what Windows names a new shortcut) reads "WoW".
fn plain_name(name: &str) -> &str {
    const SHORTCUT: [&str; 4] = [
        " - Shortcut",
        " - Acceso directo",
        " - Raccourci",
        " - Atalho",
    ];
    // The shortcut's own ending first, then what is before it.
    let name = without_ending(name, &["lnk", "url"]);
    let name = SHORTCUT
        .iter()
        .find_map(|end| name.strip_suffix(end))
        .unwrap_or(name);
    without_ending(name, &["exe"])
}

/// `name` without its extension, when it is one of `endings`.
fn without_ending<'a>(name: &'a str, endings: &[&str]) -> &'a str {
    match name.rsplit_once('.') {
        Some((stem, end))
            if !stem.is_empty() && endings.iter().any(|e| end.eq_ignore_ascii_case(e)) =>
        {
            stem
        }
        _ => name,
    }
}

/// The colour an app's tile takes from its icon, made to stand out on the
/// theme's surface; the theme's own for a grey icon.
fn tile_colour(ui: &Ui, id: &str) -> Color {
    let ground = ui.pal.surface.with_alpha(1.0);
    match ui.state.icons.tint(id) {
        Some(tint) if tint.stands_out_on(ground) => tint,
        Some(tint) => tint.towards_ink_of(ground, 0.3),
        None => ui.pal.on_surface_variant.with_alpha(1.0),
    }
}

/// A tile in the app's own colour, brighter at the top and edged with it,
/// with its icon in the middle at `share` of its side. `over`: the pointer
/// is on it, and it glows.
pub fn colour_tile(ui: &mut Ui, id: &str, tile: Rect, share: f32, over: bool) {
    let radius = tile.w * 0.3;
    let colour = tile_colour(ui, id);
    if over {
        ui.p.glow(tile, radius, colour.with_alpha(0.45), 12.0);
    }
    let (top, bottom, edge) = if over {
        (0.52, 0.26, 0.75)
    } else {
        (0.34, 0.13, 0.32)
    };
    ui.p.rect_vgradient(
        tile,
        radius,
        colour.with_alpha(top),
        colour.with_alpha(bottom),
    );
    ui.p.outline(tile.inset(0.5), radius, 1.0, colour.with_alpha(edge));
    let side = tile.w * if over { share * 1.08 } else { share };
    app_icon(ui, id, tile.centered(side, side));
}

fn app_icon(ui: &mut Ui, id: &str, rect: Rect) {
    let rounded = ui.config.bar.workspaces.round_app_icons;
    if !ui.shaped_app_icon(id, rect, &ui.config.bar.icon_theme, 1.0, rounded) {
        let (cx, cy) = rect.center();
        ui.p.icon(icons::APPS, cx, cy, rect.w * 0.8, 0.0, ui.pal.outline);
    }
}

/// The group's name, and how many apps it has in a chip on the right. With
/// large icons alone, the name of the app pointed at takes its place.
fn header(ui: &mut Ui, area: Rect, look: Look, folder: &BarFolder, pointed: Option<&str>) {
    let t = *ui.t;
    let pal = *ui.pal;
    let style = TextStyle::new(t.font.normal).weight(700.0);
    if look == Look::Classic {
        ui.p.text(&folder.name, area, style.center(), pal.on_surface);
        return;
    }
    let area = area.inset_xy(t.padding.small, 0.0);
    let count = folder.apps.len().to_string();
    let small = TextStyle::new(t.font.small).weight(700.0);
    let h = t.font.small * 1.6;
    let w = (ui.p.measure(&count, small).0 + h * 0.8).max(h);
    let chip = Rect::new(area.right() - w, area.y + (area.h - h) / 2.0, w, h);
    ui.p.rect(chip, h / 2.0, pal.primary.with_alpha(0.18));
    ui.p.text(&count, chip, small.center(), pal.primary);
    let room = Rect::new(area.x, area.y, chip.x - area.x - t.spacing.small, area.h);
    match pointed.filter(|_| look == Look::Icons) {
        Some(name) => ui.p.text(name, room, style, pal.primary),
        None => ui.p.text(&folder.name, room, style, pal.on_surface),
    }
}

pub fn draw(ui: &mut Ui, rect: Rect, folder: Option<&BarFolder>) {
    let Some(folder) = folder else { return };
    let t = *ui.t;
    let pal = *ui.pal;
    let look = Look::of(ui.config);
    let ctx = ui.ctx();
    let header_h = header_height(&ctx);
    let long = long_names(&ctx, folder);
    let (cw, ch, side) = look.cell(&ctx, long);
    let name_h = name_height(&ctx, long);
    let label_h = label_height(&ctx);
    let area = rect.inset(t.padding.medium);
    let top = area.y + header_h;
    let per_row = look.columns(folder.apps.len());
    let places: Vec<Rect> = (0..folder.apps.len())
        .map(|k| {
            let (col, row) = ((k % per_row) as f32, (k / per_row) as f32);
            Rect::new(area.x + col * cw, top + row * ch, cw, ch)
        })
        .collect();
    let names: Vec<String> = folder
        .apps
        .iter()
        .map(|id| app_name(ui.state, id))
        .collect();
    let pointed = places.iter().position(|place| ui.hovered(*place));
    header(
        ui,
        Rect::new(area.x, area.y, area.w, header_h),
        look,
        folder,
        pointed.map(|k| names[k].as_str()),
    );
    if folder.apps.is_empty() {
        // Nothing yet: how to fill it.
        ui.p.text(
            word("folder_empty"),
            Rect::new(area.x, top, area.w, ch).inset(t.padding.small),
            TextStyle::new(t.font.small).center().wrap(),
            pal.on_surface_variant,
        );
        return;
    }
    for (k, id) in folder.apps.iter().enumerate() {
        let (place, name) = (places[k], names[k].as_str());
        let over = pointed == Some(k);
        // The name is part of the app: it opens it too.
        ui.click(place, Action::Launch(id.clone()));
        let ink = if over {
            pal.on_surface
        } else {
            pal.on_surface_variant
        };
        let tile = Rect::new(place.x + (cw - side) / 2.0, place.y, side, side);
        match look {
            Look::Colour => {
                colour_tile(ui, id, tile, 0.62, over);
                ui.p.text(
                    name,
                    Rect::new(
                        place.x + 3.0,
                        tile.bottom() + t.spacing.extra_small,
                        place.w - 6.0,
                        name_h,
                    ),
                    TextStyle::new(t.font.small).weight(600.0).center().wrap(),
                    ink,
                );
            }
            Look::Cards => card(ui, place, side, id, name, over),
            Look::Icons => {
                let colour = tile_colour(ui, id);
                let spot = place.centered(side, side);
                if over {
                    ui.p.rect(spot, side * 0.3, colour.with_alpha(0.2));
                }
                let icon = side * if over { 0.84 } else { 0.76 };
                app_icon(ui, id, spot.centered(icon, icon));
            }
            Look::Classic => {
                let radius = side * 0.28;
                if over {
                    ui.p.glow(tile, radius, pal.primary.with_alpha(0.3), 8.0);
                }
                ui.p.rect(
                    tile,
                    radius,
                    pal.on_surface.with_alpha(if over { 0.15 } else { 0.07 }),
                );
                let icon = side * if over { 0.72 } else { 0.66 };
                app_icon(ui, id, tile.centered(icon, icon));
                ui.p.text(
                    name,
                    Rect::new(place.x + 2.0, tile.bottom() + 2.0, place.w - 4.0, label_h),
                    TextStyle::new(t.font.smaller).center(),
                    ink,
                );
            }
        }
    }
}

/// An app on a wide card washed with its icon's colour: the icon on the
/// left, its name beside it.
fn card(ui: &mut Ui, place: Rect, side: f32, id: &str, name: &str, over: bool) {
    let t = *ui.t;
    let pal = *ui.pal;
    let card = place.centered(place.w - t.spacing.small, side);
    let radius = side * 0.3;
    let colour = tile_colour(ui, id);
    if over {
        ui.p.glow(card, radius, colour.with_alpha(0.35), 9.0);
    }
    ui.p.rect(card, radius, pal.on_surface.with_alpha(0.05));
    let (from, to) = if over { (0.5, 0.16) } else { (0.32, 0.03) };
    // This one takes no heed of the drawer fading in.
    let shown = ui.p.opacity;
    let (from, to) = (from * shown, to * shown);
    ui.p.rect_gradient(card, radius, colour.with_alpha(from), colour.with_alpha(to));
    let edge = if over { 0.7 } else { 0.22 };
    ui.p.outline(card.inset(0.5), radius, 1.0, colour.with_alpha(edge));
    let icon = side * if over { 0.68 } else { 0.62 };
    let at = Rect::new(card.x, card.y, side * 1.1, side).centered(icon, icon);
    app_icon(ui, id, at);
    let x = card.x + side * 1.1;
    // Two lines for a long name, kept in the middle of the card.
    let style = TextStyle::new(t.font.smaller).weight(600.0);
    let room = card.right() - x - t.padding.small;
    let one = ui.p.measure(name, style).0 <= room;
    let h = t.font.smaller * if one { 1.5 } else { 2.8 };
    let text = Rect::new(x, card.y + (side - h) / 2.0, room, h);
    let style = if one { style } else { style.wrap() };
    ui.p.text(name, text, style, pal.on_surface);
}

/// The second bar's size for `apps` apps: a single line along the bar,
/// beside it. Its tiles are the bar's, smaller only when so many would not
/// fit in `room`. `upright`: the bar is on the left or the right.
pub fn strip_size(ctx: &Ctx, apps: usize, room: f32, upright: bool) -> (f32, f32) {
    let pad = ctx.t.padding.small * 2.0;
    let (side, gap) = (ctx.t.bar_tile, ctx.t.spacing.extra_small);
    let apps = apps.max(1) as f32;
    let line = apps * (side + gap) - gap;
    let fit = ((room - pad) / line).clamp(0.1, 1.0);
    let (long, thick) = (line * fit + pad, side * fit + pad);
    if upright {
        (thick, long)
    } else {
        (long, thick)
    }
}

/// The apps the bar has no room for, each with its desktop: a second bar of
/// the same tiles beside the first, one after another the way that one goes.
pub fn draw_more(ui: &mut Ui, rect: Rect, apps: &[(usize, DesktopApp)], upright: bool) {
    let pal = *ui.pal;
    let area = rect.inset(ui.t.padding.small);
    // Upright, the first is at the top and the rest go down.
    let (long, side) = if upright {
        (area.h, area.w)
    } else {
        (area.w, area.h)
    };
    let step = (long - side) / (apps.len().max(2) - 1) as f32;
    let front = ui.state.active.as_ref().map(|w| w.hwnd);
    let current = ui.state.desktops.current;
    let rounded = ui.config.bar.workspaces.round_app_icons;
    for (k, (desktop, app)) in apps.iter().enumerate() {
        let along = k as f32 * step;
        let (dx, dy) = if upright { (0.0, along) } else { (along, 0.0) };
        let tile = Rect::new(area.x + dx, area.y + dy, side, side);
        let radius = if rounded { side / 2.0 } else { side * 0.24 };
        let open = !app.windows.is_empty();
        if front.is_some_and(|hwnd| app.windows.contains(&hwnd)) {
            ui.p.rect(tile, radius, pal.primary.with_alpha(0.22));
            ui.p.outline(tile, radius, 1.5, pal.primary.with_alpha(0.8));
        } else if open {
            ui.p.rect(tile, radius, pal.on_surface.with_alpha(0.07));
        }
        let over = ui.button(tile, radius, pal.on_surface, app.action(*desktop));
        // As in the bar: pins that are not open, and other desktops.
        let opacity = super::bar::taskbar_app_opacity(
            ui.config.bar.workspaces.dim_inactive_apps && !over,
            open,
            front.is_some_and(|hwnd| app.windows.contains(&hwnd)),
            *desktop == current,
        );
        let icon = tile.inset(side * if over { 0.06 } else { 0.1 });
        if !ui.shaped_app_icon(
            &app.app_id,
            icon,
            &ui.config.bar.icon_theme,
            opacity,
            rounded,
        ) {
            let (x, y) = tile.center();
            ui.p.circle(x, y, side / 6.0, pal.outline);
        }
        if app.windows.len() > 1 {
            super::bar::windows_badge(ui, tile, app.windows.len());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_second_bar_is_always_a_single_line_that_fits() {
        let config = norbanner_config::Config::default();
        let tokens = crate::tokens::Tokens::for_scale(&config, 1.0);
        let state = crate::state::SystemState::default();
        let ctx = Ctx {
            t: &tokens,
            config: &config,
            state: &state,
        };
        let one = strip_size(&ctx, 1, 900.0, true);
        for apps in 1..80 {
            let (w, h) = strip_size(&ctx, apps, 900.0, true);
            // Never wider than one app, nor past the room.
            assert!(w <= one.0 && h <= 900.01, "{apps}: {w}x{h}");
            assert_eq!(strip_size(&ctx, apps, 900.0, false), (h, w));
        }
        // Down, at full size, while there is room.
        let (w, h) = strip_size(&ctx, 5, 900.0, true);
        assert!(w == one.0 && h > w * 3.0, "{w}x{h}");
    }

    #[test]
    fn the_grid_stays_compact() {
        assert_eq!(Look::Colour.columns(0), 2);
        assert_eq!(Look::Colour.columns(4), 2);
        assert_eq!(Look::Colour.columns(9), 3);
        assert_eq!(Look::Colour.columns(20), 4);
        assert_eq!(Look::Cards.columns(4), 1);
        for look in [Look::Colour, Look::Cards, Look::Icons, Look::Classic] {
            for apps in 1..80_usize {
                let rows = apps.div_ceil(look.columns(apps));
                assert!(rows <= MAX_ROWS, "{look:?}: {apps}");
            }
        }
    }

    #[test]
    fn names_lose_what_windows_adds_only() {
        assert_eq!(plain_name("WoW.exe"), "WoW");
        assert_eq!(plain_name("WoW.exe - Acceso directo"), "WoW");
        assert_eq!(plain_name("WoW.exe - Acceso directo.lnk"), "WoW");
        assert_eq!(plain_name("Rocket League.url"), "Rocket League");
        assert_eq!(plain_name("Node.js"), "Node.js");
        assert_eq!(plain_name(".exe"), ".exe");
    }
}

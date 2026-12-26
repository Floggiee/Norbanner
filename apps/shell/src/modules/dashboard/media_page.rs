//! Expanded controls for the same Windows session as the bar.
use super::*;
use crate::{
    media::{Repeat, Track},
    modules::widgets,
    ui::Slider,
};

pub(super) fn draw(ui: &mut Ui, area: Rect) {
    let t = *ui.t;
    let pal = *ui.pal;
    let Some(track) = ui.state.media.as_ref() else {
        let (cx, cy) = area.center();
        let size = t.icon.large * 2.0;
        ui.p.circle(cx, cy - size * 0.4, size * 0.8, pal.primary_container);
        ui.p.icon(
            icons::MUSIC_NOTE,
            cx,
            cy - size * 0.4,
            size,
            1.,
            pal.on_primary_container,
        );
        ui.p.text(
            text().nothing_playing,
            Rect::new(area.x, cy + size * 0.6, area.w, size * 0.6),
            TextStyle::new(t.font.large).weight(600.).center(),
            pal.on_surface,
        );
        return;
    };
    let gap = t.spacing.medium;
    let width = (area.w - gap) * 0.48;
    let left = Rect::new(area.x, area.y, width, area.h);
    let right = Rect::new(left.right() + gap, area.y, area.w - width - gap, area.h);
    let radius = t.rounding.extra_large;
    ui.card(left, radius);
    let inner = left.inset(t.padding.large);
    let row = (t.font.normal * 3.2).min(inner.w / 6.0).min(inner.h * 0.16);
    let controls = Rect::new(inner.x, inner.bottom() - row, inner.w, row);
    let progress = Rect::new(inner.x, controls.y - row * 0.86, inner.w, row * 0.75);
    let line = (t.font.normal * 1.55).min(inner.h * 0.09);
    let caption = Rect::new(inner.x, progress.y - line * 3.2, inner.w, line * 3.2);
    let side = (caption.y - inner.y - gap).min(inner.w).max(0.);
    let art = Rect::new(inner.center().0 - side / 2., inner.y, side, side);
    widgets::cover_art(ui, Some(track), art, radius, pal.primary);
    let label = |offset, height| {
        Rect::new(
            caption.x,
            caption.y + offset * line,
            caption.w,
            height * line,
        )
    };
    ui.p.text(
        &track.title,
        label(0., 1.2),
        TextStyle::new(t.font.large).weight(700.).center(),
        pal.on_surface,
    );
    let artist = if track.artist.is_empty() {
        text().unknown_artist
    } else {
        &track.artist
    };
    ui.p.text(
        artist,
        label(1.2, 1.),
        TextStyle::new(t.font.normal).weight(600.).center(),
        pal.primary,
    );
    ui.p.text(
        &track.album,
        label(2.2, 1.),
        TextStyle::new(t.font.smaller).center(),
        pal.on_surface_variant,
    );
    ui.click(caption, Action::OpenPlayer);
    timeline(ui, track, progress);
    transport(ui, track, controls);

    let source = Rect::new(right.x, right.bottom() - row, right.w, row);
    let lyrics = Rect::new(right.x, right.y, right.w, right.h - row - gap);
    ui.card(lyrics, radius);
    lyrics_panel(ui, lyrics.inset(t.padding.large));
    ui.p.rect(source, row / 2., pal.surface_container_high);
    let multiple = track.source_count > 1;
    if multiple {
        for (x, glyph, step) in [
            (source.x, icons::CHEVRON_LEFT, -1),
            (source.right() - row, icons::CHEVRON_RIGHT, 1),
        ] {
            ui.icon_button(
                Rect::new(x, source.y, row, row),
                glyph,
                row * 0.54,
                1.,
                None,
                pal.on_surface,
                Action::Media(Control::Source(step)),
            );
        }
        ui.scroll(source, Action::Media(Control::Source(0)));
    }
    let name = source.inset_xy(if multiple { row } else { gap }, 0.);
    ui.p.text(
        &track.player_name,
        name,
        TextStyle::new(t.font.normal).weight(600.).center(),
        pal.on_surface,
    );
    ui.click(name, Action::OpenPlayer);
}

fn time(seconds: u64) -> String {
    if seconds >= 3600 {
        format!(
            "{}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        )
    } else {
        format!("{}:{:02}", seconds / 60, seconds % 60)
    }
}

fn timeline(ui: &mut Ui, track: &Track, row: Rect) {
    let Some(timeline) = track.timeline.filter(|line| !line.duration.is_zero()) else {
        return;
    };
    let pal = *ui.pal;
    let position = timeline.position_at(ui.now);
    let fraction = (position.as_secs_f32() / timeline.duration.as_secs_f32()).clamp(0., 1.);
    let style = TextStyle::new(ui.t.font.smaller).center();
    let end = time(timeline.duration.as_secs());
    let width = (ui.p.measure(&end, style).0 + ui.t.spacing.medium).min(row.w * 0.25);
    for (x, label) in [
        (row.x, time(position.as_secs())),
        (row.right() - width, end),
    ] {
        ui.p.text(
            &label,
            Rect::new(x, row.y, width, row.h),
            style,
            pal.on_surface_variant,
        );
    }
    let rail = row.inset_xy(width, 0.);
    let y = rail.center().1;
    let x = rail.x + rail.w * fraction;
    let stroke = (rail.h * 0.12).max(2.);
    ui.p.line(
        (rail.x, y),
        (rail.right(), y),
        stroke,
        pal.surface_container_highest,
    );
    ui.p.line((rail.x, y), (x, y), stroke, pal.primary);
    if track.can_seek {
        ui.p.circle(x, y, stroke * 1.55, pal.primary);
        ui.hslider(rail, Slider::MediaSeek);
    }
}

fn transport(ui: &mut Ui, track: &Track, row: Rect) {
    let pal = *ui.pal;
    let gap = (row.w * 0.025).min(ui.t.spacing.medium);
    let wide = row.w - 4. * (row.h + gap);
    let mut x = row.x;
    for (glyph, action, enabled, active) in [
        (
            icons::SHUFFLE,
            Control::Shuffle,
            track.shuffle.is_some(),
            track.shuffle == Some(true),
        ),
        (
            icons::SKIP_PREVIOUS,
            Control::Previous,
            track.previous,
            false,
        ),
        (
            if track.playing {
                icons::PAUSE
            } else {
                icons::PLAY_ARROW
            },
            Control::PlayPause,
            track.toggle,
            true,
        ),
        (icons::SKIP_NEXT, Control::Next, track.next, false),
        (
            if track.repeat == Some(Repeat::One) {
                icons::REPEAT_ONE
            } else {
                icons::REPEAT
            },
            Control::Repeat,
            track.repeat.is_some(),
            track.repeat.is_some_and(|mode| mode != Repeat::Off),
        ),
    ] {
        let play = action == Control::PlayPause;
        let cell = Rect::new(x, row.y, if play { wide } else { row.h }, row.h);
        let size = row.h * if play { 0.65 } else { 0.52 };
        if enabled {
            let (bg, fg) = if active {
                (pal.primary, pal.on_primary)
            } else {
                (pal.secondary_container, pal.on_secondary_container)
            };
            ui.icon_button(cell, glyph, size, 1., Some(bg), fg, Action::Media(action));
        } else {
            ui.p.icon(
                glyph,
                cell.center().0,
                cell.center().1,
                size,
                0.,
                pal.outline,
            );
        }
        x = cell.right() + gap;
    }
}

/// The renderer and the frame scheduler share the same transition window.
pub(crate) fn line_slide(view: &state::LyricsView, scale: f32, now: Instant) -> Option<f32> {
    let current = view.current?;
    let previous = view.previous?;
    let duration = Duration::from_secs_f32(0.32 * scale.max(0.));
    let elapsed = now.saturating_duration_since(view.changed);
    if previous.abs_diff(current) != 1 || elapsed >= duration {
        return None;
    }
    let progress = Curve::StandardDecel.ease(elapsed.as_secs_f32() / duration.as_secs_f32());
    Some(previous as f32 + (current as f32 - previous as f32) * progress)
}

fn lyrics_panel(ui: &mut Ui, area: Rect) {
    let t = *ui.t;
    let pal = *ui.pal;
    let line = (t.font.large * 2.3).min(area.h / 5.);
    let Some(view) = ui.state.lyrics.as_ref().filter(|v| !v.lines.is_empty()) else {
        let row = area.centered(area.w, line);
        let style = TextStyle::new(t.font.normal).weight(600.).center();
        let (cx, cy) = row.center();
        let offset = if ui.config.dashboard.lyrics {
            0.5
        } else {
            1.15
        };
        ui.p.icon(
            icons::GRAPHIC_EQ,
            cx,
            cy - line * offset,
            line,
            1.,
            pal.primary,
        );
        if ui.config.dashboard.lyrics {
            ui.p.text(
                word("nothing_lyrics"),
                row.offset(0., line * 0.55),
                style,
                pal.on_surface_variant,
            );
        } else {
            ui.p.text(
                word("lyrics_island_hint"),
                row.centered(row.w, line * 1.35).offset(0., line * 0.1),
                TextStyle::new(t.font.normal).center().wrap(),
                pal.on_surface_variant,
            );
            let label = word("show_lyrics");
            let width = (ui.p.measure(label, style).0 + t.padding.large * 2.).min(row.w);
            let button = row.centered(width, row.h).offset(0., line * 1.4);
            ui.p.rect(button, line / 2., pal.secondary_container);
            ui.button(
                button,
                line / 2.,
                pal.on_secondary_container,
                Action::ToggleLyrics,
            );
            ui.p.text(label, button, style, pal.on_secondary_container);
        }
        return;
    };
    ui.scroll(area, Action::LyricsOffset(0));
    let current = view.current.unwrap_or(0);
    let center = line_slide(view, ui.config.appearance.anim(), ui.now).unwrap_or(current as f32);
    ui.p.clip(area);
    let start = current.saturating_sub(5);
    for (i, lyrics) in view.lines.iter().enumerate().skip(start).take(11) {
        let offset = i as f32 - center;
        let strength = (1. - offset.abs()).max(0.);
        let row = area.centered(area.w, line).offset(0., offset * line);
        let fade = (area.h * 0.5 / line - offset.abs()).clamp(0., 1.);
        if fade == 0. {
            continue;
        }
        let ink = pal.on_surface_variant.mix(pal.primary, strength);
        // Keep DirectWrite's layout and line breaks stable through the slide.
        let size = t.font.normal + strength * (t.font.large - t.font.normal);
        let (cx, cy) = row.center();
        ui.p.scaled(size / t.font.large, cx, cy, |p| {
            p.text(
                &lyrics.text,
                row,
                TextStyle::new(t.font.large)
                    .weight(if i == current { 700. } else { 500. })
                    .center()
                    .wrap(),
                ink.fade(fade * (0.55 + strength * 0.45)),
            );
        });
    }
    ui.p.unclip();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slide_requests_frames_only_between_adjacent_lines() {
        let now = Instant::now();
        let mut view = state::LyricsView {
            lines: Default::default(),
            current: Some(2),
            previous: Some(1),
            changed: now,
            words: 0,
            previous_words: 0,
            word_changed: now,
            offset_ms: 0,
            offset_changed: None,
        };
        let at = |ms| now + Duration::from_millis(ms);
        assert_eq!(line_slide(&view, 1., now), Some(1.));
        assert!(line_slide(&view, 1., at(16)).is_some_and(|x| x > 1. && x < 2.));
        assert!(line_slide(&view, 1., at(319)).is_some());
        assert_eq!(line_slide(&view, 1., at(320)), None);
        assert_eq!(line_slide(&view, 0., now), None);
        assert!(line_slide(&view, 2., at(400)).is_some());
        view.previous = Some(3);
        assert!(line_slide(&view, 1., at(16)).is_some_and(|x| x > 2. && x < 3.));
        view.previous = Some(0);
        assert_eq!(line_slide(&view, 1., now), None);
        view.previous = None;
        assert_eq!(line_slide(&view, 1., now), None);
    }

    #[test]
    fn elapsed_time_includes_hours_only_when_needed() {
        assert_eq!(time(9), "0:09");
        assert_eq!(time(3599), "59:59");
        assert_eq!(time(3723), "1:02:03");
    }
}

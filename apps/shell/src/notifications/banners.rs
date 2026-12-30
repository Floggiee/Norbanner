//! Floating notification and workspace cards share the same stack.

use std::time::{Duration, Instant};

use norbanner_core::{anim::Curve, geom::Rect};

use crate::{
    actions::Action,
    icons,
    render::{FloatingBlob, paint::TextStyle},
    strings::word,
    ui::{Ctx, Ui},
};

use super::{Notification, card_contents, close_button};

pub(super) const NOTIFICATION_TIME: Duration = Duration::from_secs(5);
pub(crate) const WORKSPACE_TIME: Duration = Duration::from_millis(1500);
const COMPACT_WORKSPACE_HEIGHT: f32 = 2.5;

pub(crate) fn workspace_clearance(t: &crate::tokens::Tokens) -> f32 {
    t.font.normal * COMPACT_WORKSPACE_HEIGHT + t.padding.small + t.spacing.extra_small
}

pub(crate) struct WorkspaceNotice {
    pub label: String,
    pub monitor: isize,
    pub shown: Instant,
}

/// A change in the current desktop's identity, independent of list order or name.
pub(crate) fn workspace_change(
    previous: &norbanner_shell::desktops::Desktops,
    current: &norbanner_shell::desktops::Desktops,
) -> Option<String> {
    let before = previous.list.get(previous.current)?;
    let after = current.list.get(current.current)?;
    let unknown = windows::core::GUID::zeroed();
    if after.id == before.id
        || after.id == unknown
        || (before.id == unknown && previous.current == current.current)
    {
        return None;
    }
    Some(
        after
            .name
            .as_deref()
            .filter(|name| !name.trim().is_empty())
            .map_or_else(
                || format!("{} {}", word("desktop_name"), current.current + 1),
                str::to_owned,
            ),
    )
}

enum Content<'a> {
    Workspace(&'a str),
    Notification(&'a Notification),
}

pub(crate) struct Card<'a> {
    content: Content<'a>,
    rect: Rect,
    radius: f32,
    visibility: f32,
}

impl Card<'_> {
    pub fn shape(&self, scale: f32) -> FloatingBlob {
        FloatingBlob {
            rect: self.rect.scale(scale),
            radius: self.radius * scale,
            opacity: self.visibility,
        }
    }
}

fn transition(lifetime: Duration, scale: f32) -> Duration {
    Duration::from_secs_f32(scale * 0.18).min(lifetime / 3)
}

pub(crate) fn animating(shown: Instant, lifetime: Duration, now: Instant, scale: f32) -> bool {
    let duration = transition(lifetime, scale);
    let age = now.saturating_duration_since(shown);
    age < lifetime && !duration.is_zero() && (age < duration || age >= lifetime - duration)
}

pub(crate) fn stack_animating(
    state: &crate::state::SystemState,
    screen: &crate::screen::Screen,
    now: Instant,
    scale: f32,
) -> bool {
    !screen.is_fullscreen
        && (state.notifications.animating(screen.monitor, now, scale)
            || state.workspace_notice.as_ref().is_some_and(|notice| {
                notice.monitor == screen.monitor
                    && animating(notice.shown, WORKSPACE_TIME, now, scale)
            }))
}

fn visibility(shown: Instant, lifetime: Duration, now: Instant, scale: f32) -> f32 {
    let age = now.saturating_duration_since(shown);
    if age >= lifetime {
        return 0.0;
    }
    let duration = transition(lifetime, scale).as_secs_f32();
    if duration == 0.0 {
        return 1.0;
    }
    Curve::ExpressiveFastEffects.ease(age.as_secs_f32() / duration)
        * (1.0 - Curve::EmphasizedAccel.ease(1.0 - (lifetime - age).as_secs_f32() / duration))
}

pub(crate) fn layout<'a>(
    ctx: &Ctx<'a>,
    monitor: isize,
    inner: Rect,
    avoid: [Rect; 3],
    now: Instant,
) -> Vec<Card<'a>> {
    use norbanner_config::ScreenCorner;
    let t = ctx.t;
    let margin = t.padding.large;
    let room = inner.w - margin * 2.0;
    if room < t.font.normal * 14.0 {
        return Vec::new();
    }
    let scale = ctx.config.appearance.anim();
    let corner_index = |corner: ScreenCorner| match corner {
        ScreenCorner::TopLeft => 0,
        ScreenCorner::TopRight => 1,
        ScreenCorner::BottomLeft => 2,
        ScreenCorner::BottomRight => 3,
    };
    let mut top_avoid = avoid;
    top_avoid.sort_by(|a, b| a.y.total_cmp(&b.y));
    let mut bottom_avoid = avoid;
    bottom_avoid.sort_by(|a, b| b.bottom().total_cmp(&a.bottom()));
    let mut cursors: [Option<f32>; 4] = [None; 4];
    let mut cards = Vec::new();
    let mut push = |content,
                    corner: ScreenCorner,
                    shown,
                    lifetime,
                    size: (f32, f32),
                    radius: f32,
                    inset: f32,
                    gap: f32| {
        let (width, height) = size;
        let visibility = visibility(shown, lifetime, now, scale);
        if visibility <= 0.001 {
            return false;
        }
        let left = matches!(corner, ScreenCorner::TopLeft | ScreenCorner::BottomLeft);
        let top = matches!(corner, ScreenCorner::TopLeft | ScreenCorner::TopRight);
        let idx = corner_index(corner);
        let slide = (1.0 - visibility) * margin;
        let x = if left {
            inner.x + margin - slide
        } else {
            inner.right() - margin - width + slide
        };
        let mut rect = if top {
            let y = cursors[idx]
                .unwrap_or(inner.y + inset)
                .max(inner.y + inset);
            Rect::new(x, y, width, height)
        } else {
            let y = cursors[idx]
                .unwrap_or(inner.bottom() - inset)
                .min(inner.bottom() - inset)
                - height;
            Rect::new(x, y, width, height)
        };
        // Keep cards clear of the dashboard and the bell drawer, including
        // during their transitions.
        let obstacles = if top { top_avoid } else { bottom_avoid };
        for obstacle in obstacles {
            if obstacle.w > 0.0
                && obstacle.h > 0.0
                && rect.x < obstacle.right()
                && rect.right() > obstacle.x
                && rect.y < obstacle.bottom() + gap
                && rect.bottom() > obstacle.y - gap
            {
                rect.y = if top {
                    obstacle.bottom() + gap
                } else {
                    obstacle.y - height - gap
                };
            }
        }
        if top {
            if rect.bottom() > inner.bottom() - inset {
                return false;
            }
            cursors[idx] = Some(rect.bottom() + t.spacing.small);
        } else {
            if rect.y < inner.y + inset {
                return false;
            }
            cursors[idx] = Some(rect.y - t.spacing.small);
        }
        cards.push(Card {
            content,
            rect,
            radius,
            visibility,
        });
        true
    };
    if let Some(notice) = ctx
        .state
        .workspace_notice
        .as_ref()
        .filter(|notice| notice.monitor == monitor)
    {
        let corner = ctx.config.notifications.workspace_position;
        let height = t.font.normal * 3.2;
        let width = (t.font.normal * (notice.label.chars().count() as f32 * 0.65 + 5.0))
            .clamp(t.font.normal * 11.0, room.min(t.font.normal * 26.0));
        if !push(
            Content::Workspace(&notice.label),
            corner,
            notice.shown,
            WORKSPACE_TIME,
            (width, height),
            height / 2.0,
            margin,
            margin,
        ) {
            let height = t.font.normal * COMPACT_WORKSPACE_HEIGHT;
            push(
                Content::Workspace(&notice.label),
                corner,
                notice.shown,
                WORKSPACE_TIME,
                (width, height),
                height / 2.0,
                t.padding.small,
                t.spacing.extra_small,
            );
        }
    }
    if ctx.config.notifications.enabled {
        let corner = ctx.config.notifications.position;
        for banner in ctx
            .state
            .notifications
            .banners
            .iter()
            .rev()
            .filter(|banner| banner.monitor == monitor)
        {
            push(
                Content::Notification(&banner.entry),
                corner,
                banner.shown,
                NOTIFICATION_TIME,
                (room.min(t.font.normal * 25.0), t.font.normal * 6.0),
                t.rounding.extra_large,
                margin,
                margin,
            );
        }
    }
    cards
}

pub(crate) fn draw(ui: &mut Ui, cards: &[Card<'_>]) {
    let t = *ui.t;
    let pal = *ui.pal;
    let before = ui.p.opacity;
    for card in cards {
        let rect = card.rect;
        ui.p.opacity = before * card.visibility;
        match card.content {
            Content::Workspace(label) => {
                let dot = rect.h - t.padding.small * 2.0;
                let mark = Rect::new(rect.x + t.padding.small, rect.y + t.padding.small, dot, dot);
                ui.p.rect(mark, dot / 2.0, pal.primary_container);
                ui.p.icon(
                    icons::APPS,
                    mark.center().0,
                    mark.center().1,
                    t.icon.small,
                    1.0,
                    pal.on_primary_container,
                );
                let x = mark.right() + t.spacing.small;
                ui.p.text(
                    label,
                    Rect::new(x, rect.y, rect.right() - x - t.padding.medium, rect.h),
                    TextStyle::new(t.font.normal).weight(650.0),
                    pal.on_surface,
                );
            }
            Content::Notification(entry) => {
                ui.button(
                    rect.inset(t.padding.extra_small),
                    card.radius,
                    pal.on_surface,
                    Action::OpenNotification(entry.key),
                );
                card_contents(ui, rect, entry);
                close_button(ui, rect, Action::DismissBanner(entry.key));
            }
        }
    }
    ui.p.opacity = before;
}

#[cfg(test)]
mod tests {
    use super::*;
    use norbanner_shell::desktops::{Desktop, Desktops};
    use windows::core::GUID;

    #[test]
    fn notice_follows_desktop_identity_and_ignores_startup_and_renames() {
        let first = Desktop {
            id: GUID::from_u128(1),
            name: None,
        };
        let work = Desktop {
            id: GUID::from_u128(2),
            name: Some("Work".into()),
        };
        let original = Desktops {
            list: vec![first.clone(), work.clone()],
            current: 0,
        };
        let switched = Desktops {
            list: vec![first.clone(), work.clone()],
            current: 1,
        };
        let reordered = Desktops {
            list: vec![
                Desktop {
                    name: Some("Renamed".into()),
                    ..work
                },
                first,
            ],
            current: 0,
        };
        assert_eq!(workspace_change(&Desktops::default(), &original), None);
        assert_eq!(
            workspace_change(&original, &switched).as_deref(),
            Some("Work")
        );
        assert_eq!(workspace_change(&switched, &reordered), None);
    }

    #[test]
    fn a_zero_animation_notice_stays_visible_until_it_expires() {
        let now = Instant::now();
        assert_eq!(visibility(now, WORKSPACE_TIME, now, 0.0), 1.0);
        assert_eq!(
            visibility(now, WORKSPACE_TIME, now + WORKSPACE_TIME, 0.0),
            0.0
        );
        assert!(!animating(now, WORKSPACE_TIME, now, 0.0));
    }

    #[test]
    fn workspace_notice_fits_below_a_tall_dashboard() {
        let config = norbanner_config::Config::default();
        let tokens = crate::tokens::Tokens::new(&config);
        let now = Instant::now();
        let state = crate::state::SystemState {
            workspace_notice: Some(WorkspaceNotice {
                label: "Focus".into(),
                monitor: 1,
                shown: now - Duration::from_millis(500),
            }),
            ..Default::default()
        };
        let inner = Rect::new(0.0, 0.0, 900.0, 550.0);
        let dashboard = Rect::new(0.0, 0.0, inner.w, inner.h - workspace_clearance(&tokens));
        let cards = layout(
            &Ctx {
                t: &tokens,
                config: &config,
                state: &state,
            },
            1,
            inner,
            [Rect::default(), Rect::default(), dashboard],
            now,
        );
        assert!(cards.first().is_some_and(
            |card| card.rect.y >= dashboard.bottom() && card.rect.bottom() <= inner.bottom()
        ));
    }

    #[test]
    fn workspace_notice_supports_all_four_corners() {
        use norbanner_config::ScreenCorner;
        let tokens_cfg = norbanner_config::Config::default();
        let tokens = crate::tokens::Tokens::new(&tokens_cfg);
        let now = Instant::now();
        let inner = Rect::new(0.0, 0.0, 1200.0, 800.0);
        let state = crate::state::SystemState {
            workspace_notice: Some(WorkspaceNotice {
                label: "Work".into(),
                monitor: 1,
                shown: now - Duration::from_millis(500),
            }),
            ..Default::default()
        };
        let place_at = |corner| {
            let mut config = norbanner_config::Config::default();
            config.notifications.workspace_position = corner;
            layout(
                &Ctx {
                    t: &tokens,
                    config: &config,
                    state: &state,
                },
                1,
                inner,
                [Rect::default(); 3],
                now,
            )[0]
            .rect
        };
        let tl = place_at(ScreenCorner::TopLeft);
        let tr = place_at(ScreenCorner::TopRight);
        let bl = place_at(ScreenCorner::BottomLeft);
        let br = place_at(ScreenCorner::BottomRight);
        assert!(tl.x < inner.w / 2.0 && tl.y < inner.h / 2.0);
        assert!(tr.right() > inner.w / 2.0 && tr.y < inner.h / 2.0);
        assert!(bl.x < inner.w / 2.0 && bl.bottom() > inner.h / 2.0);
        assert!(br.right() > inner.w / 2.0 && br.bottom() > inner.h / 2.0);
    }
}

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

pub(crate) fn transition(
    lifetime: Duration,
    appearance: &norbanner_config::Appearance,
) -> Duration {
    let seconds = if appearance.material() { 0.5 } else { 0.18 };
    Duration::from_secs_f32(appearance.anim() * seconds).min(lifetime / 3)
}

pub(crate) fn animating(
    shown: Instant,
    lifetime: Duration,
    now: Instant,
    appearance: &norbanner_config::Appearance,
) -> bool {
    let duration = transition(lifetime, appearance);
    let age = now.saturating_duration_since(shown);
    age < lifetime && !duration.is_zero() && (age < duration || age >= lifetime - duration)
}

pub(crate) fn stack_animating(
    state: &crate::state::SystemState,
    screen: &crate::screen::Screen,
    now: Instant,
    appearance: &norbanner_config::Appearance,
) -> bool {
    !screen.is_fullscreen
        && (state
            .notifications
            .animating(screen.monitor, now, appearance)
            || state.workspace_notice.as_ref().is_some_and(|notice| {
                notice.monitor == screen.monitor
                    && animating(notice.shown, WORKSPACE_TIME, now, appearance)
            }))
}

fn motion(
    shown: Instant,
    lifetime: Duration,
    now: Instant,
    appearance: &norbanner_config::Appearance,
) -> (f32, f32) {
    let age = now.saturating_duration_since(shown);
    if age >= lifetime {
        return (0.0, 1.0);
    }
    let duration = transition(lifetime, appearance).as_secs_f32();
    if duration == 0.0 {
        return (1.0, 0.0);
    }
    let entering = age.as_secs_f32() / duration;
    let exiting = 1.0 - (lifetime - age).as_secs_f32() / duration;
    if appearance.material() {
        let opacity = Curve::ExpressiveDefaultEffects.ease(entering * 2.5)
            * (1.0 - Curve::ExpressiveDefaultEffects.ease(exiting * 2.5));
        let offset = 1.0 - Curve::ExpressiveDefaultSpatial.ease(entering)
            + Curve::ExpressiveDefaultSpatial.ease(exiting);
        return (opacity, offset);
    }
    let visibility =
        Curve::ExpressiveFastEffects.ease(entering) * (1.0 - Curve::EmphasizedAccel.ease(exiting));
    (visibility, 1.0 - visibility)
}

pub(crate) fn layout<'a>(
    ctx: &Ctx<'a>,
    monitor: isize,
    inner: Rect,
    mut avoid: [Rect; 3],
    now: Instant,
) -> Vec<Card<'a>> {
    let t = ctx.t;
    let margin = t.padding.large;
    let room = inner.w - margin * 2.0;
    if room < t.font.normal * 14.0 {
        return Vec::new();
    }

    avoid.sort_by(|a, b| b.bottom().total_cmp(&a.bottom()));
    let mut bottom = inner.bottom();
    let mut cards = Vec::new();
    let mut push =
        |content, shown, lifetime, size: (f32, f32), radius: f32, inset: f32, gap: f32| {
            let (width, height) = size;
            let (visibility, offset) = motion(shown, lifetime, now, &ctx.config.appearance);
            if visibility <= 0.001 {
                return false;
            }
            let slide = offset * if t.material { width + 40.0 } else { margin };
            let mut rect = Rect::new(
                inner.right() - margin - width + slide,
                bottom.min(inner.bottom() - inset) - height,
                width,
                height,
            );
            // Keep cards clear of the dashboard and the bell drawer, including
            // during their transitions.
            for obstacle in avoid {
                if obstacle.w > 0.0
                    && obstacle.h > 0.0
                    && rect.x < obstacle.right()
                    && rect.right() > obstacle.x
                    && rect.y < obstacle.bottom() + gap
                    && rect.bottom() > obstacle.y - gap
                {
                    rect.y = obstacle.y - height - gap;
                }
            }
            if rect.y < inner.y + inset {
                return false;
            }
            bottom = rect.y - t.spacing.small;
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
        let height = t.font.normal * 3.2;
        let width = (t.font.normal * (notice.label.chars().count() as f32 * 0.65 + 5.0))
            .clamp(t.font.normal * 11.0, room.min(t.font.normal * 26.0));
        if !push(
            Content::Workspace(&notice.label),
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
                banner.shown,
                NOTIFICATION_TIME,
                (
                    room.min(if t.material {
                        360.0
                    } else {
                        t.font.normal * 25.0
                    }),
                    t.font.normal * 6.0,
                ),
                if t.material {
                    28.0
                } else {
                    t.rounding.extra_large
                },
                if t.material { 20.0 } else { margin },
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
                    Action::ToggleNotifications,
                );
                card_contents(ui, rect, entry, true);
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
        let a = norbanner_config::Appearance {
            anim_scale: 0.0,
            ..Default::default()
        };
        assert_eq!(motion(now, WORKSPACE_TIME, now, &a).0, 1.0);
        assert_eq!(motion(now, WORKSPACE_TIME, now + WORKSPACE_TIME, &a).0, 0.0);
        assert!(!animating(now, WORKSPACE_TIME, now, &a));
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
}

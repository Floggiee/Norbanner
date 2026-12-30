//! Up the sides of the windows and of the bars, and out of sight behind one.

use std::f64::consts::TAU;

use super::{
    Area, Doing, HALF, Happening, On, Place, Roamer, TALL, Then, Window, area_at, leap, stands,
};
use crate::{
    life::{Gait, Mascot},
    poses::{Pose, WALL, stride_length},
};

/// Something upright she climbs: a window's side, the part of it that shows,
/// or where the screen ends or its bar begins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    /// Its window; `None`: the side of the screen.
    pub id: Option<isize>,
    pub x: f64,
    pub top: f64,
    pub bottom: f64,
    /// Which way it is from her: −1 or 1.
    pub side: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

/// Where she may hide: behind a bar, or below the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nook {
    pub area: Area,
    pub side: Side,
    /// How wide the bar is; nothing without one.
    pub deep: f64,
}

/// What a bar has to measure to hide somebody.
pub const DEEP: f64 = 24.0;

/// What she does once up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Up {
    /// On top of it.
    Over,
    /// Behind it.
    Hide,
    /// She looks around and lets go.
    Look,
}

/// Something she is asked for, or takes it into her head to do, that may
/// have to wait until she is somewhere else.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wish {
    Come,
    Stroll,
    Run,
    Climb,
    Hide,
    Act(Pose, f64),
}

/// Up a wall and down it when her hands give way, in her units a second.
const CLIMBS: f64 = 175.0;
const SLIPS: f64 = 330.0;
/// From her feet to where her hands hold on.
const GRIP: f64 = 335.0;
/// How often she climbs a window and not the bar, when she can do both.
const WINDOWS: f64 = 0.8;
/// Seconds to get over an edge, behind a bar and out again.
const HAULS: f64 = 0.8;
const HIDES: f64 = 0.95;
const EMERGES: f64 = 0.75;

fn smooth(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// The parts of the windows' sides that no other window hides.
#[must_use]
pub fn walls(windows: &[Window]) -> Vec<Wall> {
    let mut all = Vec::new();
    for (i, window) in windows.iter().enumerate().filter(|(_, w)| w.firm) {
        for (x, side) in [(window.left, 1.0), (window.right, -1.0)] {
            let mut parts = vec![(window.top, window.bottom)];
            for over in &windows[..i] {
                if x <= over.left || x >= over.right {
                    continue;
                }
                parts = parts
                    .into_iter()
                    .flat_map(|(t, b)| [(t, b.min(over.top)), (t.max(over.bottom), b)])
                    .filter(|(t, b)| b - t > 1.0)
                    .collect();
            }
            all.extend(parts.into_iter().map(|(top, bottom)| Wall {
                id: Some(window.id),
                x,
                top,
                bottom,
                side,
            }));
        }
    }
    all
}

/// The side of a screen as a wall.
fn edge(area: Area, side: f64) -> Wall {
    Wall {
        id: None,
        x: if side < 0.0 { area.left } else { area.right },
        top: area.top,
        bottom: area.bottom,
        side,
    }
}

/// The same wall now, and how far it went.
fn found(place: &Place, area: Area, wall: Wall) -> Option<(Wall, f64)> {
    if wall.id.is_none() {
        let now = edge(area, wall.side);
        return ((now.x - wall.x).abs() < 60.0).then_some((now, 0.0));
    }
    place
        .walls
        .iter()
        .filter(|w| w.id == wall.id && w.side == wall.side)
        .map(|w| {
            let (top, bottom) = (w.top - wall.top, w.bottom - wall.bottom);
            (
                *w,
                if top.abs() <= bottom.abs() {
                    top
                } else {
                    bottom
                },
            )
        })
        .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
}

/// Where her feet are, on a wall.
fn beside(wall: Wall, unit: f64) -> f64 {
    wall.x - wall.side * WALL * unit
}

/// Where she stands once over it.
fn above(wall: Wall, unit: f64) -> f64 {
    wall.x + wall.side * HALF * 1.1 * unit
}

impl Roamer {
    /// Where she hides or is about to, and how much of her is behind it
    /// (0–1).
    #[must_use]
    pub fn hiding(&self) -> Option<(Nook, f64)> {
        self.nook
            .filter(|_| self.on == On::Nook)
            .map(|nook| (nook, self.depth))
    }

    /// Whether nothing of her is seen but what looks out of the bar.
    #[must_use]
    pub fn hidden(&self) -> bool {
        self.on == On::Nook && self.depth >= 1.0
    }

    /// Where she is drawn: past the edge as she hides.
    #[must_use]
    pub fn shown_at(&self, unit: f64) -> [f64; 2] {
        let [x, y] = self.at;
        let Some((nook, depth)) = self.hiding() else {
            return self.at;
        };
        let far = depth * unit;
        match nook.side {
            Side::Left => [x - 420.0 * far, y],
            Side::Right => [x + 420.0 * far, y],
            Side::Top => [x, y - 700.0 * far],
            Side::Bottom => [x, y + 700.0 * far],
        }
    }

    /// Comes out of where she hides.
    pub fn come_out(&mut self) {
        match &mut self.doing {
            Doing::Hidden { until } => *until = 0.0,
            Doing::Hiding { .. } => {
                // Halfway in, halfway out.
                self.doing = Doing::Emerging {
                    since: self.clock - EMERGES * (1.0 - self.depth),
                };
            }
            _ => {}
        }
    }

    /// Asks her for something: she gets down or comes out first if she has
    /// to.
    pub fn wish(&mut self, wish: Wish) {
        if self.held || (wish == Wish::Hide && self.on == On::Nook) {
            return;
        }
        self.wish = Some((wish, self.clock + 30.0));
        match (self.on, self.doing) {
            (On::Nook, _) => self.come_out(),
            (
                On::Wall,
                Doing::Climbing { .. } | Doing::Slipping { .. } | Doing::Clinging { .. },
            ) => {
                self.doing = Doing::Clinging { until: self.clock };
            }
            (On::Floor | On::Ledge(_), doing) if !matches!(doing, Doing::Crouching { .. }) => {
                self.put = None;
                self.doing = Doing::Standing { until: self.clock };
            }
            _ => {}
        }
    }

    /// Does what was wished for, standing.
    pub(super) fn grant(&mut self, wish: Wish, place: &Place, area: Area, her: &mut Mascot) {
        if wish == Wish::Hide && self.window().is_some() {
            // Down to the floor first: the wish waits.
            self.drop_through(place.unit, her);
            return;
        }
        self.wish = None;
        match wish {
            Wish::Come => {
                self.doing = Doing::Following {
                    until: self.clock + 9.0,
                };
            }
            Wish::Stroll => self.wander(place, Pose::Strolling),
            Wish::Run => self.wander(place, Pose::Running),
            Wish::Climb => {
                if !self.scale(place, area) {
                    self.climb(place, area);
                }
            }
            Wish::Hide => self.hide(place, area),
            Wish::Act(pose, seconds) => {
                her.play(pose, seconds);
                self.stand(her, seconds);
            }
        }
    }

    /// Off the window she stands on, to what is below it.
    fn drop_through(&mut self, unit: f64, her: &mut Mascot) {
        self.through = self.window();
        her.go(None);
        her.crouch();
        self.doing = Doing::Crouching {
            until: self.clock + 0.2,
            speed: [self.dir * 170.0 * unit, -620.0 * unit],
        };
    }

    /// Goes to a wall and up it; `false` when there is none to climb.
    pub(super) fn scale(&mut self, place: &Place, area: Area) -> bool {
        let unit = place.unit;
        let floor = self.at[1];
        let (left, right) = self
            .ledge
            .map_or((area.left, area.right), |l| (l.left, l.right));
        // What to climb, what for, how high, and where she takes hold.
        let mut all: Vec<(Wall, Up, f64, f64)> = Vec::new();
        for wall in &place.walls {
            let x = beside(*wall, unit);
            let middle = [x, wall.top.max(area.top + 1.0)];
            if wall.id == self.window() || !area.holds(middle) {
                continue;
            }
            if x < area.left + 60.0 * unit || x > area.right - 60.0 * unit {
                continue;
            }
            let holds = floor.min(wall.bottom + (GRIP - 45.0) * unit);
            let over = place.ledges.iter().any(|l| {
                Some(l.id) == wall.id
                    && (l.y - wall.top).abs() < 1.5
                    && above(*wall, unit) > l.left
                    && above(*wall, unit) < l.right
                    && l.right - l.left > 3.0 * HALF * unit
                    && stands(*l, area, unit)
            });
            let high = (wall.top + GRIP * unit).max(area.top + TALL * unit);
            let to = if over {
                wall.top + GRIP * unit
            } else {
                self.between(high, high.max(holds - 200.0 * unit))
            };
            if holds - to > 120.0 * unit {
                let up = if over { Up::Over } else { Up::Look };
                all.push((*wall, up, to, holds));
            }
        }
        // The bar itself, from the floor.
        if self.on == On::Floor {
            for nook in &place.nooks {
                let side = match nook.side {
                    Side::Left => -1.0,
                    Side::Right => 1.0,
                    _ => continue,
                };
                if nook.area == area && nook.deep >= DEEP {
                    let to = self.up_to(area, unit);
                    all.push((edge(area, side), Up::Look, to, floor));
                }
            }
        }
        // On her way she may only go where there is ground.
        let mut ways: Vec<(f64, Then)> = Vec::new();
        for (wall, up, to, holds) in all {
            let x = beside(wall, unit);
            let room = HALF * unit;
            if floor - holds < 1.0 {
                if x > left && x < right {
                    ways.push((x, Then::Grip { wall, up, to }));
                }
                continue;
            }
            // From some way off, to reach it with a jump.
            let far = self.between(260.0, 460.0) * unit;
            let from = (x - wall.side * far).clamp(left + room, (right - room).max(left + room));
            let clear = (x - from) * wall.side > 110.0 * unit;
            if clear && leap([from, floor], [x, holds], unit).is_some() {
                ways.push((from, Then::Catch { wall, up, to }));
            }
        }
        if ways.is_empty() {
            return false;
        }
        // The bar is always there: windows, when there are any, go first.
        let window = |(_, then): &(f64, Then)| matches!(then, Then::Grip { wall, .. } | Then::Catch { wall, .. } if wall.id.is_some());
        if ways.iter().any(window) && self.chance() < WINDOWS {
            ways.retain(window);
        }
        let i = (self.chance() * ways.len() as f64) as usize;
        let (x, then) = ways[i.min(ways.len() - 1)];
        self.go_to(x, 1100.0, then, unit);
        true
    }

    /// Some height of a screen's side, for her feet.
    fn up_to(&mut self, area: Area, unit: f64) -> f64 {
        let highest = area.top + TALL * unit;
        let lowest = (area.bottom - 260.0 * unit).max(highest);
        self.between(highest.max(area.bottom - 1900.0 * unit), lowest)
    }

    fn go_to(&mut self, x: f64, near: f64, then: Then, unit: f64) {
        let far = (x - self.at[0]).abs() > near * unit;
        let pose = if far { Pose::Running } else { Pose::Strolling };
        self.doing = Doing::Going { x, pose, then };
    }

    /// Picks a bar and goes behind it.
    fn hide(&mut self, place: &Place, area: Area) {
        let unit = place.unit;
        let here = || place.nooks.iter().filter(|n| n.area == area);
        let mut all: Vec<Nook> = here().filter(|n| n.deep >= DEEP).copied().collect();
        if all.is_empty() {
            all = here().filter(|n| n.side == Side::Bottom).copied().collect();
        }
        if all.is_empty() {
            self.wander(place, Pose::Strolling);
            return;
        }
        let i = (self.chance() * all.len() as f64) as usize;
        let nook = all[i.min(all.len() - 1)];
        self.nook = Some(nook);
        self.hides_at = self.clock + self.between(100.0, 240.0);
        let side = match nook.side {
            Side::Left => -1.0,
            Side::Right => 1.0,
            _ if self.at[0] - area.left < area.right - self.at[0] => -1.0,
            _ => 1.0,
        };
        if nook.side == Side::Bottom {
            let room = 200.0 * unit;
            let x = self.between(area.left + room, (area.right - room).max(area.left + room));
            self.go_to(x, 500.0, Then::Duck, unit);
            return;
        }
        let wall = edge(area, side);
        let to = if nook.side == Side::Top {
            area.top + TALL * unit
        } else {
            self.up_to(area, unit)
        };
        let up = Up::Hide;
        self.go_to(beside(wall, unit), 500.0, Then::Grip { wall, up, to }, unit);
    }

    /// Down behind the bar below.
    pub(super) fn duck(&mut self) {
        self.on = On::Nook;
        self.ledge = None;
        self.doing = Doing::Hiding { since: self.clock };
    }

    /// Takes hold of a wall, as it is now.
    pub(super) fn grip(
        &mut self,
        wall: Wall,
        up: Up,
        to: f64,
        place: &Place,
        area: Area,
        her: &mut Mascot,
    ) -> bool {
        let unit = place.unit;
        let Some((now, moved)) = found(place, area, wall) else {
            return false;
        };
        let hands = self.at[1] - GRIP * unit;
        if (beside(now, unit) - self.at[0]).abs() > 30.0 * unit.max(0.3)
            || hands < now.top - 60.0 * unit
            || hands > now.bottom + 60.0 * unit
        {
            return false;
        }
        self.on = On::Wall;
        self.ledge = None;
        self.wall = Some(now);
        self.speed = [0.0; 2];
        self.dir = now.side;
        self.phase = 0.0;
        self.doing = Doing::Climbing {
            to: to + moved,
            up,
            slips: true,
        };
        her.fly(None);
        true
    }

    /// Jumps to a wall whose lower end is over the ground.
    pub(super) fn catch(&mut self, wall: Wall, up: Up, to: f64, place: &Place, her: &mut Mascot) {
        let unit = place.unit;
        let holds = self.at[1].min(wall.bottom + (GRIP - 45.0) * unit);
        match leap(self.at, [beside(wall, unit), holds], unit) {
            Some(speed) => {
                her.go(None);
                her.crouch();
                self.aim = Some((wall, up, to));
                self.doing = Doing::Crouching {
                    until: self.clock + 0.22,
                    speed,
                };
            }
            None => self.stand(her, 1.0),
        }
    }

    /// In the air, whether she has just caught the wall she jumped to.
    pub(super) fn caught(
        &mut self,
        from: [f64; 2],
        place: &Place,
        area: Area,
        her: &mut Mascot,
    ) -> bool {
        let Some((wall, up, to)) = self.aim else {
            return false;
        };
        let Some((now, _)) = found(place, area, wall) else {
            self.aim = None;
            return false;
        };
        let x = beside(now, place.unit);
        if (from[0] - x) * (self.at[0] - x) > 0.0 {
            return false;
        }
        self.aim = None;
        let at = std::mem::replace(&mut self.at[0], x);
        if self.grip(wall, up, to, place, area, her) {
            return true;
        }
        self.at[0] = at;
        false
    }

    /// Off the wall, with a push.
    fn push_off(&mut self, unit: f64, her: &mut Mascot) {
        let side = self.wall.map_or(self.dir, |w| w.side);
        self.fall(her);
        self.speed = [-side * 520.0 * unit, -560.0 * unit];
        self.dir = -side;
        her.fly(Some(true));
    }

    /// `dt` seconds on a wall or behind a bar.
    pub(super) fn cling(&mut self, dt: f64, place: &Place, area: Area, her: &mut Mascot) {
        if self.on == On::Nook {
            self.lurk(place, area, her);
            return;
        }
        let unit = place.unit;
        let Some(wall) = self.keep_wall(place, area) else {
            self.happened.push(Happening::LostGround);
            self.fall(her);
            return;
        };
        if her.busy() {
            self.push_off(unit, her);
            return;
        }
        let mut pose = Pose::Climbing;
        match self.doing {
            Doing::Climbing { to, up, slips } => {
                let left = self.at[1] - to;
                // Petted, she stays where she is.
                if her.free() {
                    let go = (CLIMBS * unit * dt).min(left.max(0.0));
                    self.at[1] -= go;
                    self.phase += go / unit / stride_length(Pose::Climbing) * TAU;
                }
                if left < 1.0 {
                    let since = self.clock;
                    self.doing = match up {
                        Up::Over => Doing::Hauling { since },
                        Up::Look => Doing::Clinging {
                            until: since + self.between(1.5, 4.0),
                        },
                        Up::Hide => {
                            self.on = On::Nook;
                            self.depth = 0.0;
                            Doing::Hiding { since }
                        }
                    };
                } else if slips && left > 150.0 * unit && self.chance() < dt * 0.14 {
                    self.happened.push(Happening::Slipped);
                    let until = self.clock + self.between(0.45, 0.85);
                    self.doing = Doing::Slipping { until, to, up };
                }
            }
            Doing::Slipping { until, to, up } => {
                pose = Pose::Slipping;
                self.at[1] += SLIPS * unit * dt;
                self.phase += dt * 9.0;
                let lowest = area.bottom.min(wall.bottom + GRIP * unit);
                // Down to the floor even, she takes hold again: she was
                // going somewhere.
                if self.clock >= until || self.at[1] >= lowest {
                    self.at[1] = self.at[1].min(area.bottom);
                    let slips = false;
                    self.phase = 0.0;
                    self.doing = Doing::Climbing { to, up, slips };
                }
            }
            Doing::Hauling { since } => {
                pose = Pose::Hauling;
                let u = (self.clock - since) / HAULS;
                self.phase = u.clamp(0.0, 1.0);
                // Up on her arms, then the knee, then she stands.
                let up =
                    GRIP - (GRIP - 194.0) * smooth(u / 0.55) - 194.0 * smooth((u - 0.45) / 0.5);
                let x = beside(wall, unit);
                self.at = [
                    x + (above(wall, unit) - x) * smooth((u - 0.35) / 0.6),
                    wall.top + up * unit,
                ];
                if u >= 1.0 {
                    self.top_out(wall, place, area, her);
                    return;
                }
            }
            Doing::Clinging { until } if self.clock < until => {}
            _ => {
                self.push_off(unit, her);
                return;
            }
        }
        her.go(Some(Gait {
            pose,
            dir: wall.side,
            phase: self.phase,
            drive: 0.0,
        }));
    }

    /// On her feet at the top of a window.
    fn top_out(&mut self, wall: Wall, place: &Place, area: Area, her: &mut Mascot) {
        let x = self.at[0];
        let ledge = place.ledges.iter().find(|l| {
            Some(l.id) == wall.id
                && (l.y - wall.top).abs() < 1.5
                && x >= l.left
                && x <= l.right
                && stands(**l, area, place.unit)
        });
        let Some(ledge) = ledge.copied() else {
            self.fall(her);
            return;
        };
        self.wall = None;
        self.on = On::Ledge(ledge.id);
        self.ledge = Some(ledge);
        self.at[1] = ledge.y;
        self.happened.push(Happening::Climbed);
        let rest = self.between(1.2, 3.5);
        self.stand(her, rest);
    }

    /// Goes along with the wall she is on; `None` once it is gone.
    fn keep_wall(&mut self, place: &Place, area: Area) -> Option<Wall> {
        let unit = place.unit;
        let (now, moved) = found(place, area, self.wall?)?;
        let x = beside(now, unit);
        if x < area.left + 20.0 * unit || x > area.right - 20.0 * unit {
            return None;
        }
        self.wall = Some(now);
        if matches!(self.doing, Doing::Hauling { .. }) {
            return Some(now);
        }
        self.at = [x, (self.at[1] + moved).min(area.bottom)];
        let hands = self.at[1] - GRIP * unit;
        if hands < now.top - 60.0 * unit || hands > now.bottom + 90.0 * unit {
            return None;
        }
        if let Doing::Climbing { to, .. } | Doing::Slipping { to, .. } = &mut self.doing {
            *to += moved;
        }
        Some(now)
    }

    /// Behind a bar, or on her way in or out.
    fn lurk(&mut self, place: &Place, area: Area, her: &mut Mascot) {
        let unit = place.unit;
        let wanted = self.nook.map(|n| n.side);
        let nook = (place.nooks.iter())
            .find(|n| Some(n.side) == wanted && area_at(&place.areas, self.at) == Some(n.area));
        let Some(nook) = nook.copied() else {
            // The bar went away with her behind.
            self.happened.push(Happening::LostGround);
            self.fall(her);
            return;
        };
        self.nook = Some(nook);
        match nook.side {
            Side::Left => self.at[0] = area.left + WALL * unit,
            Side::Right => self.at[0] = area.right - WALL * unit,
            Side::Top => self.at[1] = area.top + TALL * unit,
            Side::Bottom => self.at[1] = area.bottom,
        }
        self.at[1] = self.at[1].clamp(area.top + 1.0, area.bottom);
        let ducks = nook.side == Side::Bottom;
        let (mut pose, mut phase) = if ducks {
            (Pose::Ducking, 1.0)
        } else {
            (Pose::Climbing, self.phase)
        };
        match self.doing {
            Doing::Hiding { since } => {
                let u = (self.clock - since) / HIDES;
                if ducks {
                    // Down she goes after making herself small.
                    phase = (u * 3.0).min(1.0);
                    self.depth = smooth((u - 0.3) / 0.7);
                } else {
                    self.depth = smooth(u);
                }
                if u >= 1.0 {
                    self.depth = 1.0;
                    self.happened.push(Happening::Hid);
                    let long = self.between(20.0, 60.0);
                    self.doing = Doing::Hidden {
                        until: self.clock + long,
                    };
                }
            }
            Doing::Hidden { until } => {
                pose = Pose::Hidden;
                // Asked, or tired of it with somebody to see her.
                if until == 0.0 || (self.clock >= until && !place.away) {
                    self.doing = Doing::Emerging { since: self.clock };
                }
            }
            Doing::Emerging { since } => {
                let u = (self.clock - since) / EMERGES;
                self.depth = 1.0 - smooth(u);
                phase = if ducks {
                    1.0 - u.clamp(0.0, 1.0)
                } else {
                    phase
                };
                if u >= 1.0 {
                    self.come_back(nook, unit, her);
                    return;
                }
            }
            _ => {
                self.fall(her);
                return;
            }
        }
        her.go(Some(Gait {
            pose,
            dir: self.dir,
            phase,
            drive: 0.0,
        }));
    }

    /// Out again, and in sight.
    fn come_back(&mut self, nook: Nook, unit: f64, her: &mut Mascot) {
        self.happened.push(Happening::CameOut);
        match nook.side {
            Side::Bottom => {
                (self.nook, self.depth) = (None, 0.0);
                self.on = On::Floor;
                her.play(Pose::Happy, 2.2);
                self.stand(her, 3.0);
            }
            Side::Top => self.fall(her),
            Side::Left | Side::Right => self.push_off(unit, her),
        }
    }
}

#[cfg(test)]
mod tests;

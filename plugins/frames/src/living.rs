//! What the living frames do: each one moves by itself, looks at the pointer
//! when it comes near, and answers when it is touched.
//!
//! The numbers they end up in are `K` of their drawings, in
//! `shaders/living`; each of those says what its own mean. Everything is
//! measured in the picture's radius, to the right and up from its middle.

use std::f64::consts::{PI, TAU};

/// How they are at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub time: f32,
    pub k: [f32; 16],
}

/// Where the pointer is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pointer {
    pub at: (f32, f32),
    /// The button went down on it just now.
    pub touch: bool,
}

/// What a being knows each time it goes on.
struct Now {
    /// Its time, and what went by since the last one, in seconds.
    t: f64,
    d: f64,
    /// How near the pointer is, 0–1, and where.
    near: f64,
    x: f64,
    y: f64,
    touch: bool,
}

trait Being {
    fn go(&mut self, now: &Now, k: &mut [f32; 16]);
}

pub struct Life {
    being: Box<dyn Being>,
    time: f64,
    near: f64,
    at: (f32, f32),
    k: [f32; 16],
}

impl Life {
    /// The one of that frame, already on its way; None when it is not a
    /// living one.
    pub fn new(key: &str) -> Option<Self> {
        let mut life = Self {
            being: being(key)?,
            time: 3.0,
            near: 0.0,
            at: (0.0, 0.0),
            k: [0.0; 16],
        };
        for _ in 0..110 {
            life.go(0.016, None);
        }
        Some(life)
    }

    /// Goes on for `d` seconds, with the pointer there or away.
    pub fn go(&mut self, d: f64, pointer: Option<Pointer>) {
        if d <= 0.0 {
            return;
        }
        if let Some(pointer) = pointer {
            self.at = pointer.at;
        }
        let here = if pointer.is_some() { 1.0 } else { 0.0 };
        self.near = ease(self.near, here, 7.0, d);
        self.time += d;
        let now = Now {
            t: self.time,
            d,
            near: self.near,
            x: f64::from(self.at.0),
            y: f64::from(self.at.1),
            touch: pointer.is_some_and(|p| p.touch),
        };
        self.being.go(&now, &mut self.k);
    }

    pub fn pose(&self) -> Pose {
        Pose {
            time: self.time as f32,
            k: self.k,
        }
    }
}

fn being(key: &str) -> Option<Box<dyn Being>> {
    Some(match key {
        "dragon" => Box::new(Jaws::new(false)),
        "sawshark" => Box::new(Jaws::new(true)),
        "claws" => Box::new(Claws::new()),
        "stalker" => Box::new(Stalker::new()),
        "reaper" => Box::new(Reaper::new()),
        "sabers" => Box::new(Sabers::new()),
        "dogfight" => Box::new(Dogfight::new()),
        "storm" => Box::new(Storm::new()),
        "jade" => Box::new(Jade::new()),
        "cat" => Box::new(Cat::new()),
        "koi" => Box::new(Koi::new()),
        "octopus" => Box::new(Octopus::default()),
        "shark" => Box::new(Shark::new()),
        _ => return None,
    })
}

/// From `a` towards `b`, the quicker the larger `pace` is.
fn ease(a: f64, b: f64, pace: f64, d: f64) -> f64 {
    a + (b - a) * (1.0 - (-pace * d).exp())
}

/// 0 until `a`, 1 from `b` on, and smooth between them.
fn step(a: f64, b: f64, x: f64) -> f64 {
    let x = ((x - a) / (b - a)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// The same angle, between half a turn to each side.
fn turn(a: f64) -> f64 {
    a.sin().atan2(a.cos())
}

/// Shuts the eyes for `long` seconds, once in `each`.
fn blink(t: f64, each: f64, long: f64) -> f64 {
    let b = t % each;
    if b < long { (b / long * PI).sin() } else { 0.0 }
}

/// Some number from 0 to 1 that is not always the same.
fn some(x: f64) -> f64 {
    x.sin().abs()
}

fn put<const N: usize>(k: &mut [f32; 16], all: [f64; N]) {
    for (to, from) in k.iter_mut().zip(all) {
        *to = from as f32;
    }
}

/// The mechanical dragon and the mechanical shark.
struct Jaws {
    saw: bool,
    since: f64,
    next: f64,
    /// How far the bite is; less than 0 when there is none.
    bite: f64,
    eyes: (f64, f64),
    anger: f64,
    steam: f64,
    turned: f64,
}

impl Jaws {
    fn new(saw: bool) -> Self {
        Self {
            saw,
            since: 0.0,
            next: 3.2,
            bite: -1.0,
            eyes: (0.0, 0.0),
            anger: 0.0,
            steam: 0.0,
            turned: 0.0,
        }
    }
}

impl Being for Jaws {
    fn go(&mut self, now: &Now, k: &mut [f32; 16]) {
        let &Now { t, d, near, .. } = now;
        self.since += d;
        if self.bite < 0.0 && (now.touch || self.since > self.next && near < 0.3) {
            (self.bite, self.since) = (0.0, 0.0);
            self.next = 5.0 + 3.0 * some(t * 7.3);
        }
        let mut open = 0.90 + 0.05 * (t * 1.5).sin() + 0.05 * near;
        let mut anger = 0.25 + 0.35 * near;
        if self.bite >= 0.0 {
            self.bite += d;
            let u = self.bite;
            open = if u < 0.35 {
                mix(open, 1.0, step(0.0, 0.35, u))
            } else if u < 0.50 {
                1.0 - step(0.35, 0.50, u)
            } else if u < 1.05 {
                0.0
            } else {
                step(1.05, 1.75, u) * open
            };
            anger = 1.0;
            if u > 1.9 {
                self.bite = -1.0;
            }
        }
        self.anger = ease(self.anger, anger, 7.0, d);
        let (x, y) = if near > 0.3 {
            (now.x, now.y)
        } else {
            (
                0.45 * (t * 0.7).sin() * (t * 0.31).sin(),
                0.2 * (t * 0.5).sin(),
            )
        };
        self.eyes.0 = ease(self.eyes.0, x, 6.0, d);
        self.eyes.1 = ease(self.eyes.1, y, 6.0, d);
        self.steam = if self.bite > 1.05 {
            (1.0 - (self.bite - 1.05) / 0.85).max(0.0)
        } else {
            ease(self.steam, 0.0, 3.0, d)
        };
        if self.saw {
            self.turned += d * (0.28 + 1.3 * self.anger * self.anger);
        }
        put(
            k,
            [
                open,
                self.eyes.0.clamp(-1.0, 1.0),
                self.eyes.1.clamp(-1.0, 1.0),
                self.anger,
                blink(t, 3.7, 0.16),
                self.steam,
                self.turned,
            ],
        );
    }
}

struct Claws {
    at: (f64, f64),
    /// How far the scratch is; less than 0 when there is none.
    scratch: f64,
    since: f64,
    next: f64,
    age: f64,
    from: (f64, f64),
    to: (f64, f64),
    far: f64,
    beat: f64,
    side: f64,
    fingers: Option<[f64; 4]>,
}

impl Claws {
    fn new() -> Self {
        Self {
            at: (0.0, 0.0),
            scratch: -1.0,
            since: 0.0,
            next: 3.4,
            age: 9.0,
            from: (0.0, 0.0),
            to: (0.0, 0.0),
            far: 0.0,
            beat: 0.0,
            side: 1.0,
            fingers: None,
        }
    }
}

impl Being for Claws {
    fn go(&mut self, now: &Now, k: &mut [f32; 16]) {
        let &Now { t, d, near, .. } = now;
        self.since += d;
        self.beat += d;
        self.age += d;
        let aside = if near > 0.3 {
            (now.x * 0.45).clamp(-0.35, 0.35)
        } else {
            0.0
        };
        let mut to = (0.05 * (t * 0.6).sin() + aside, 0.03 * (t * 0.9).sin());
        let mut pace = 4.0;
        if self.scratch < 0.0 && (now.touch || self.since > self.next) {
            (self.scratch, self.since) = (0.0, 0.0);
            self.next = 5.0 + 3.0 * some(t * 3.3);
            self.side = if (t * 8.0).sin() > 0.0 { 1.0 } else { -1.0 };
        }
        let mut fingers = [0.0; 4];
        if self.scratch >= 0.0 {
            self.scratch += d;
            let w = self.scratch;
            if w < 0.45 {
                to = (0.22 * self.side, 0.16);
                pace = 9.0;
                fingers = [0.8; 4];
            } else if w < 0.85 {
                if self.far == 0.0 {
                    (self.from, self.to) = (self.at, (-0.26 * self.side, -0.62));
                }
                self.far = (1.0 - (1.0 - (w - 0.45) / 0.4).powf(2.2)).max(0.001);
                self.at.0 = mix(self.from.0, self.to.0, self.far);
                self.at.1 = mix(self.from.1, self.to.1, self.far);
                (to, self.age) = (self.at, 0.0);
            } else {
                (self.far, pace) = (1.0, 3.0);
                fingers = [0.9 * (1.0 - step(1.5, 1.9, w)); 4];
                if w > 2.1 {
                    (self.scratch, self.far) = (-1.0, 0.0);
                }
            }
        } else {
            let c = self.beat % 2.6;
            for (i, finger) in fingers.iter_mut().enumerate() {
                let z = c - 0.9 - (3 - i) as f64 * 0.12;
                if z > 0.0 && z < 0.24 {
                    *finger = (z / 0.24 * PI).sin() * 0.75;
                }
            }
        }
        self.at.0 = ease(self.at.0, to.0, pace, d);
        self.at.1 = ease(self.at.1, to.1, pace, d);
        let before = self.fingers.unwrap_or(fingers);
        let f: [f64; 4] = std::array::from_fn(|i| ease(before[i], fingers[i], 26.0, d));
        self.fingers = Some(f);
        put(
            k,
            [
                self.at.0,
                self.at.1,
                f[0],
                f[1],
                f[2],
                f[3],
                self.age,
                self.from.0,
                self.from.1,
                self.to.0,
                self.to.1,
                if self.scratch < 0.0 { 1.0 } else { self.far },
            ],
        );
    }
}

struct Stalker {
    angle: f64,
    shows: f64,
    tilt: f64,
    turned: f64,
    mask: f64,
    hidden: bool,
    since: f64,
    age: f64,
    /// The knife: how much of it shows, where its fist is, and its heading.
    knife: f64,
    fist: (f64, f64),
    heading: f64,
    crack: (f64, f64),
    /// How far the stab is; less than 0 when there is none.
    stab: f64,
    aim: (f64, f64),
    landed: bool,
    times: usize,
}

impl Stalker {
    fn new() -> Self {
        Self {
            angle: -0.5,
            shows: 0.0,
            tilt: 0.0,
            turned: 0.0,
            mask: 0.0,
            hidden: false,
            since: 0.0,
            age: 9.0,
            knife: 0.0,
            fist: (1.1, -0.5),
            heading: 2.4,
            crack: (0.0, 0.0),
            stab: -1.0,
            aim: (0.0, 0.0),
            landed: false,
            times: 0,
        }
    }
}

impl Being for Stalker {
    fn go(&mut self, now: &Now, k: &mut [f32; 16]) {
        const PLACES: [f64; 6] = [-0.5, 0.62, -1.15, 0.0, 1.2, -0.85];
        let &Now { t, d, near, .. } = now;
        self.since += d;
        self.age += d;
        let (shows, mut pace) = if self.hidden { (0.0, 9.0) } else { (1.0, 6.0) };
        let mut tilt = 0.10 * (t * 0.5).sin();
        let mut turned = 0.15 * (t * 0.8).sin();
        if self.hidden {
            if self.since > 1.1 && self.shows < 0.03 || now.touch {
                (self.hidden, self.since) = (false, 0.0);
                self.times += 1;
                self.mask = (self.times % 3) as f64;
                self.angle = PLACES[self.times % 6];
            }
        } else {
            if self.since < 1.5 {
                pace = 2.2;
            }
            let side = if !self.times.is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            tilt += 0.34 * step(2.2, 3.1, self.since) * (1.0 - step(4.6, 5.2, self.since)) * side;
            if near > 0.3 {
                let away = turn(now.x.atan2(now.y) - self.angle);
                self.angle += (away * 1.6).clamp(-0.7, 0.7) * d;
                self.angle = self.angle.clamp(-1.5, 1.5);
                turned = ((now.x - self.angle.sin()) * 0.5).clamp(-0.5, 0.5);
                self.since = self.since.min(3.0);
            } else if self.since > 6.2 && self.stab < 0.0 {
                (self.hidden, self.since) = (true, 0.0);
            }
        }
        let side = if self.angle > 0.0 { -1.0 } else { 1.0 };
        if now.touch && self.stab < 0.0 {
            self.stab = 0.0;
            self.aim = (now.x.clamp(-0.5, 0.5), now.y.clamp(-0.5, 0.5));
        }
        // By itself, every other time.
        let ready = !self.hidden && self.since > 3.4 && self.since < 3.45;
        if self.stab < 0.0 && ready && !self.times.is_multiple_of(2) {
            self.stab = 0.0;
            self.aim = (0.15 * side, -0.1);
        }
        let mut fist = (side * 1.28, -0.62);
        let mut heading = if side > 0.0 { 2.2 } else { 0.95 };
        let mut quick = 5.0;
        let mut knife = shows * step(1.2, 2.0, self.since);
        if self.stab >= 0.0 {
            self.stab += d;
            knife = 1.0;
            let down = if side > 0.0 { 2.55_f64 } else { 0.6 };
            if self.stab < 0.38 {
                (fist, heading, quick) = ((side * 1.25, 0.15), down + side * 0.55, 10.0);
            } else if self.stab < 1.25 {
                let (x, y) = self.aim;
                fist = (x - down.cos() * 0.70, y - down.sin() * 0.70);
                (heading, quick) = (down, 34.0);
                if self.stab > 0.47 && !self.landed {
                    (self.landed, self.age, self.crack) = (true, 0.0, self.aim);
                }
            } else {
                (self.stab, self.landed) = (-1.0, false);
            }
        }
        self.shows = ease(self.shows, shows, pace, d);
        self.tilt = ease(self.tilt, tilt - self.angle * 0.35, 3.0, d);
        self.turned = ease(self.turned, turned, 3.5, d);
        self.knife = ease(self.knife, knife, 7.0, d);
        let out = fist.0 * (1.0 + 0.35 * (1.0 - self.knife));
        self.fist.0 = ease(self.fist.0, out, quick, d);
        self.fist.1 = ease(self.fist.1, fist.1, quick, d);
        self.heading = ease(self.heading, heading, quick, d);
        put(
            k,
            [
                self.angle,
                self.shows,
                -self.tilt,
                self.turned,
                self.mask,
                self.heading,
                self.fist.0,
                self.fist.1,
                self.age,
                self.crack.0,
                self.crack.1,
                if self.knife > 0.04 { self.knife } else { 0.0 },
            ],
        );
    }
}

struct Reaper {
    eyes: (f64, f64),
    scythe: f64,
    /// How far the slash is; less than 0 when there is none.
    slash: f64,
    since: f64,
    next: f64,
    trail: f64,
    glow: f64,
}

impl Reaper {
    /// Where the scythe rests.
    const REST: f64 = -0.72;

    fn new() -> Self {
        Self {
            eyes: (0.0, 0.0),
            scythe: Self::REST,
            slash: -1.0,
            since: 0.0,
            next: 4.0,
            trail: 0.0,
            glow: 0.7,
        }
    }
}

impl Being for Reaper {
    fn go(&mut self, now: &Now, k: &mut [f32; 16]) {
        let &Now { t, d, near, .. } = now;
        self.since += d;
        if self.slash < 0.0 && (now.touch || self.since > self.next) {
            (self.slash, self.since) = (0.0, 0.0);
            self.next = 6.0 + 4.0 * some(t * 2.7);
        }
        let mut scythe = Self::REST + 0.04 * (t * 0.8).sin();
        if self.slash >= 0.0 {
            self.slash += d;
            let q = self.slash;
            scythe = if q < 0.45 {
                Self::REST + 0.38 * step(0.0, 0.45, q)
            } else {
                Self::REST + 0.38 - (TAU + 0.38) * step(0.45, 1.45, q)
            };
            if q > 1.5 {
                (self.slash, scythe) = (-1.0, Self::REST);
            }
        }
        let mut quick = (scythe - self.scythe) / d.max(0.001);
        if quick.abs() > 40.0 {
            quick = 0.0;
        }
        let trail = if self.slash > 0.45 {
            (quick.abs() / 6.0).min(1.0)
        } else {
            0.0
        };
        self.trail = ease(self.trail, trail, 14.0, d);
        self.scythe = scythe;
        let (x, y) = if near > 0.3 {
            (now.x.clamp(-1.0, 1.0), (now.y - 1.2).clamp(-1.0, 1.0))
        } else {
            (0.7 * (t * 0.5).sin() * (t * 0.19).sin(), 0.0)
        };
        self.eyes.0 = ease(self.eyes.0, x, 4.0, d);
        self.eyes.1 = ease(self.eyes.1, y, 4.0, d);
        let glow = if near > 0.3 || self.slash >= 0.0 {
            1.5
        } else {
            0.75 + 0.2 * (t * 1.7).sin()
        };
        self.glow = ease(self.glow, glow, 5.0, d);
        put(
            k,
            [
                (t * 1.1).sin(),
                self.eyes.0,
                self.eyes.1,
                self.scythe,
                self.trail,
                t,
                self.glow,
                blink(t, 5.2, 0.22),
            ],
        );
    }
}

#[derive(Clone, Copy)]
struct Blade {
    x: f64,
    y: f64,
    heading: f64,
    quick: f64,
}

struct Sabers {
    around: f64,
    blades: [Blade; 2],
    /// How far the duel is; less than 0 when there is none.
    duel: f64,
    since: f64,
    next: f64,
    /// How many blows have landed.
    blows: usize,
    clash: f64,
    at: (f64, f64),
    long: f64,
}

/// When each blow lands, and where both hands are: x, y and heading.
const BLOWS: [(f64, [[f64; 3]; 2]); 4] = [
    (0.42, [[-0.96, -0.86, 0.86], [0.96, -0.86, 2.28]]),
    (0.98, [[-1.18, 0.72, -0.42], [1.14, -0.60, 2.45]]),
    (1.50, [[-0.72, -1.06, 1.14], [1.15, 0.42, 3.34]]),
    (2.08, [[-1.2, -0.25, 0.42], [1.2, -0.25, 2.72]]),
];

impl Sabers {
    fn new() -> Self {
        let blade = |x: f64, heading| Blade {
            x,
            y: 0.0,
            heading,
            quick: 0.0,
        };
        Self {
            around: 0.0,
            blades: [blade(-1.2, 1.5), blade(1.2, -1.5)],
            duel: -1.0,
            since: 0.0,
            next: 3.0,
            blows: 0,
            clash: 0.0,
            at: (0.0, 0.0),
            long: 1.6,
        }
    }

    /// Where the blades cross.
    fn crossing(&self) -> (f64, f64) {
        let [a, b] = self.blades;
        let (ax, ay) = (a.heading.cos(), a.heading.sin());
        let (bx, by) = (b.heading.cos(), b.heading.sin());
        let mut q = ax * by - ay * bx;
        if q == 0.0 {
            q = 0.01;
        }
        let s = (((b.x - a.x) * by - (b.y - a.y) * bx) / q).clamp(0.2, 1.5);
        (a.x + ax * s, a.y + ay * s)
    }
}

impl Being for Sabers {
    fn go(&mut self, now: &Now, k: &mut [f32; 16]) {
        let &Now { t, d, near, .. } = now;
        self.since += d;
        self.around += d * (0.95 + 0.5 * near);
        if self.duel < 0.0 && (now.touch || self.since > self.next) {
            (self.duel, self.blows) = (0.0, 0);
            self.next = 5.0 + 2.0 * some(t * 4.1);
        }
        let (mut to, mut pace) = (None, 5.0);
        if self.duel >= 0.0 {
            self.duel += d;
            let blow = BLOWS.iter().position(|(at, _)| self.duel < at + 0.13);
            if let Some(n) = blow {
                let (at, mut hands) = BLOWS[n];
                let before = self.duel < at - 0.20;
                pace = if before { 9.0 } else { 20.0 };
                if before {
                    // Drawn back, to strike from there.
                    hands[0][2] += 0.75;
                    hands[1][2] -= 0.75;
                }
                to = Some(hands);
                if self.blows <= n && self.duel >= at {
                    (self.blows, self.clash) = (n + 1, 1.0);
                    self.at = self.crossing();
                }
            } else {
                (self.duel, self.since) = (-1.0, 0.0);
            }
        }
        let to = to.unwrap_or_else(|| {
            if near > 0.35 {
                // On guard.
                return [
                    [-1.0, -1.12, 0.50 + 0.05 * (t * 2.0).sin()],
                    [1.0, -1.12, PI - 0.50 + 0.05 * (t * 2.3).cos()],
                ];
            }
            pace = if self.since < 0.8 {
                5.0 + self.since * 8.0
            } else {
                14.0
            };
            [0.0, PI].map(|half| {
                let f = self.around + half;
                let (r, h) = (1.27, 0.72);
                [f.sin() * r - f.cos() * h, f.cos() * r + f.sin() * h, -f]
            })
        });
        for (blade, [x, y, heading]) in self.blades.iter_mut().zip(to) {
            blade.x = ease(blade.x, x, pace, d);
            blade.y = ease(blade.y, y, pace, d);
            let by = turn(heading - blade.heading) * (1.0 - (-pace * d).exp());
            blade.heading += by;
            blade.quick = ease(blade.quick, by / d, 25.0, d);
        }
        self.clash = (self.clash - d * 2.1).max(0.0);
        let long = if self.duel >= 0.0 { 1.72 } else { 1.38 };
        self.long = ease(self.long, long, 5.0, d);
        let [a, b] = self.blades;
        put(
            k,
            [
                a.x, a.y, a.heading, b.x, b.y, b.heading, self.clash, self.at.0, self.at.1,
                a.quick, b.quick, self.long,
            ],
        );
    }
}

struct Dogfight {
    ships: [f64; 4],
    /// How far the shot is; less than 0 when there is none.
    shot: f64,
    /// Which of the two pairs shoots.
    second: bool,
    hits: bool,
    landed: bool,
    age: f64,
    at: [f64; 3],
    since: f64,
    next: f64,
    haste: f64,
}

impl Dogfight {
    fn new() -> Self {
        Self {
            ships: [0.9, 0.0, 2.2, 1.1],
            shot: -1.0,
            second: false,
            hits: false,
            landed: false,
            age: 9.0,
            at: [0.0; 3],
            since: 0.0,
            next: 1.6,
            haste: 1.0,
        }
    }
}

impl Being for Dogfight {
    fn go(&mut self, now: &Now, k: &mut [f32; 16]) {
        let &Now { t, d, near, .. } = now;
        self.since += d;
        self.haste = ease(self.haste, 1.0 + 0.9 * near, 3.0, d);
        for (ship, quick) in self.ships.iter_mut().zip([0.95, 0.95, 0.80, 0.88]) {
            *ship += quick * self.haste * d;
        }
        self.ships[1] = self.ships[0] - 0.92 - 0.10 * (t * 0.7).sin();
        if self.shot < 0.0 && (now.touch || self.since > self.next) {
            (self.shot, self.since, self.landed) = (0.0, 0.0, false);
            self.second = (t * 5.0).sin() <= 0.0 && !now.touch;
            self.hits = now.touch || (t * 2.3).sin() > 0.1;
            self.next = 1.3 + 1.6 * some(t * 3.3);
        }
        if self.shot >= 0.0 {
            self.shot += d * 0.95;
            if self.hits && !self.landed && self.shot > 0.62 {
                (self.landed, self.age) = (true, 0.0);
                // The plane each pair flies in, and how far from the middle.
                let (ship, u, v, far) = if self.second {
                    (3, [0.98, -0.18, 0.0], [-0.06, -0.34, -0.94], 1.3)
                } else {
                    (1, [0.94, 0.34, 0.0], [0.10, -0.28, 0.95], 1.42)
                };
                let a = self.ships[ship] + 1.02 + 0.35;
                let one = |v: [f64; 3]| {
                    let long = v.iter().map(|c| c * c).sum::<f64>().sqrt();
                    v.map(|c| c / long)
                };
                let (u, v) = (one(u), one(v));
                self.at = std::array::from_fn(|i| (u[i] * a.cos() + v[i] * a.sin()) * far);
            }
            if self.shot > 1.0 {
                self.shot = -1.0;
            }
        }
        self.age += d;
        let ([a, b, c, e], [x, y, z]) = (self.ships, self.at);
        let who = if self.second { 1.0 } else { 0.0 };
        let haste = self.haste - 1.0;
        put(k, [a, b, c, e, self.shot, self.age, x, y, z, haste, who]);
    }
}

struct Storm {
    at: (f64, f64),
    discharge: f64,
    turned: f64,
    from: f64,
    to: f64,
    strong: f64,
    since: f64,
    next: f64,
}

impl Storm {
    fn new() -> Self {
        Self {
            at: (0.0, 0.0),
            discharge: 0.0,
            turned: 0.0,
            from: 0.0,
            to: 3.0,
            strong: 0.0,
            since: 0.0,
            next: 1.0,
        }
    }
}

impl Being for Storm {
    fn go(&mut self, now: &Now, k: &mut [f32; 16]) {
        let &Now { t, d, near, .. } = now;
        self.since += d;
        self.turned += d * 0.16;
        self.at.0 = ease(self.at.0, now.x, 18.0, d);
        self.at.1 = ease(self.at.1, now.y, 18.0, d);
        if now.touch {
            self.discharge = 1.0;
        }
        self.discharge = (self.discharge - d * 1.25).max(0.0);
        if self.since > self.next && near < 0.3 {
            (self.since, self.strong) = (0.0, 1.0);
            self.from = (some(t * 12.9) * 5.99).floor();
            self.to = (self.from + 2.0 + (some(t * 7.7) * 2.99).floor()) % 6.0;
            self.next = 0.7 + 1.7 * some(t * 3.7);
        }
        self.strong = (self.strong - d * 2.3).max(0.0);
        let strong = if self.strong > 0.1 {
            0.4 + 0.6 * self.strong
        } else {
            0.0
        };
        let (x, y) = self.at;
        put(
            k,
            [
                near,
                x,
                y,
                self.discharge,
                self.turned,
                self.from,
                self.to,
                strong,
            ],
        );
    }
}

struct Jade {
    head: f64,
    wave: f64,
    quick: f64,
    faces: f64,
    mouth: f64,
    /// How far the fire is; less than 0 when there is none.
    fire: f64,
    since: f64,
    next: f64,
}

impl Jade {
    fn new() -> Self {
        Self {
            head: 0.9,
            wave: 0.0,
            quick: 0.42,
            faces: 0.35,
            mouth: 0.0,
            fire: -1.0,
            since: 0.0,
            next: 5.0,
        }
    }
}

impl Being for Jade {
    fn go(&mut self, now: &Now, k: &mut [f32; 16]) {
        let &Now { t, d, near, .. } = now;
        self.since += d;
        if self.fire < 0.0 && (now.touch || self.since > self.next) {
            (self.fire, self.since) = (0.0, 0.0);
            self.next = 7.0 + 4.0 * some(t * 3.1);
        }
        let (mut mouth, mut fire) = (0.10 + 0.08 * (t * 1.9).sin(), 0.0);
        if self.fire >= 0.0 {
            self.fire += d;
            let u = self.fire;
            mouth = step(0.0, 0.3, u) * (1.0 - step(1.7, 2.0, u));
            fire = step(0.28, 0.5, u) * (1.0 - step(1.5, 1.8, u));
            if u > 2.0 {
                self.fire = -1.0;
            }
        }
        let busy = self.fire >= 0.0;
        let quick = if busy { 0.22 } else { 0.42 } * (1.0 - 0.9 * near);
        self.quick = ease(self.quick, quick, 4.0, d);
        self.head += self.quick * d;
        self.wave += self.quick * d * 3.2 + d * 0.55;
        self.mouth = ease(self.mouth, mouth, 12.0, d);
        let faces = if near > 0.35 && !busy { 1.15 } else { 0.38 };
        self.faces = ease(self.faces, faces, 5.0, d);
        put(
            k,
            [
                self.head % TAU,
                self.wave,
                self.mouth,
                fire,
                self.faces,
                blink(t, 4.1, 0.16),
            ],
        );
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Does {
    Walks,
    Sits,
    /// Sits because of the pointer.
    Looks,
    Jumps,
}

struct Cat {
    /// Where on the rim, from the top.
    at: f64,
    step: f64,
    does: Does,
    since: f64,
    sits: f64,
    air: f64,
    walks: f64,
    head: (f64, f64),
    low: f64,
    sat: bool,
    from: f64,
    to: f64,
}

impl Cat {
    const RIM: f64 = 1.085;

    fn new() -> Self {
        Self {
            at: 1.4,
            step: 0.0,
            does: Does::Walks,
            since: 0.0,
            sits: 0.0,
            air: 0.0,
            walks: 1.0,
            head: (0.0, 0.0),
            low: 0.0,
            sat: false,
            from: 0.0,
            to: 0.0,
        }
    }

    fn begin(&mut self, does: Does) {
        (self.does, self.since) = (does, 0.0);
    }

    fn jump(&mut self, by: f64) {
        self.begin(Does::Jumps);
        (self.from, self.to) = (self.at, self.at + by);
    }

    /// Across the picture, in a curve.
    fn across(&self, u: f64) -> (f64, f64) {
        let (a, b) = (Self::rim(self.from), Self::rim(self.to));
        let (x, y) = (a.0 + b.0, a.1 + b.1);
        let up = if y.abs() < 0.2 { 0.5 } else { 0.55 };
        let c = (x * 0.5, y * 0.5 + if y < 0.0 { -up } else { up });
        let i = 1.0 - u;
        let at = |a: f64, c: f64, b: f64| i * i * a + 2.0 * i * u * c + u * u * b;
        (at(a.0, c.0, b.0), at(a.1, c.1, b.1))
    }

    fn rim(at: f64) -> (f64, f64) {
        (at.sin() * Self::RIM, at.cos() * Self::RIM)
    }
}

impl Being for Cat {
    fn go(&mut self, now: &Now, k: &mut [f32; 16]) {
        let &Now { t, d, near, .. } = now;
        self.since += d;
        let round = self.at.rem_euclid(TAU);
        let (mut walks, mut sits, mut air, mut low, mut looks) = (0.0, 0.0, 0.0, 0.0, 0.0);
        let mut across = None;
        match self.does {
            Does::Walks => {
                walks = 1.0;
                if near > 0.4 && self.since > 0.3 {
                    self.begin(Does::Looks);
                } else if now.touch {
                    self.jump(2.3);
                } else {
                    let quick = 0.52 * self.walks;
                    self.at += quick * d;
                    self.step -= quick * d * Self::RIM * 14.7;
                    if !self.sat && round > 6.1 {
                        self.begin(Does::Sits);
                        self.sat = true;
                    } else if self.sat && round > 4.95 && round < 5.2 {
                        self.jump(2.45);
                        self.sat = false;
                    }
                }
            }
            Does::Sits | Does::Looks => {
                sits = 1.0;
                let asked = self.does == Does::Looks;
                looks = if asked {
                    1.0
                } else {
                    step(0.8, 1.3, self.since) * (1.0 - step(3.6, 4.1, self.since))
                };
                let enough = if asked {
                    near < 0.15 && self.since > 1.0
                } else {
                    self.since > 5.0
                };
                if now.touch {
                    self.jump(2.3);
                } else if enough {
                    self.begin(Does::Walks);
                }
            }
            Does::Jumps => {
                if self.since < 0.28 || self.since > 0.92 {
                    low = 1.0;
                }
                let u = ((self.since - 0.26) / 0.66).clamp(0.0, 1.0);
                air = (PI * u).sin().max(0.0).powf(0.6);
                let far = u * u * (3.0 - 2.0 * u) * 0.5 + u * 0.5;
                self.at = mix(self.from, self.to, far);
                if self.since > 1.15 {
                    self.at = self.to;
                    self.begin(Does::Walks);
                } else {
                    across = Some(u);
                }
            }
        }
        self.walks = ease(self.walks, walks, 9.0, d);
        self.sits = ease(self.sits, sits, 5.5, d);
        self.air = if self.does == Does::Jumps {
            air
        } else {
            ease(self.air, 0.0, 16.0, d)
        };
        self.low = ease(self.low, low, 14.0, d);
        let aside = (now.x - self.at.sin() * 1.3) * self.at.cos();
        let turned = if self.does == Does::Looks {
            1.35 - 0.35 * aside.clamp(-1.0, 1.0)
        } else {
            1.25
        };
        self.head.0 = ease(self.head.0, looks * turned, 6.0, d);
        self.head.1 = ease(self.head.1, looks * 0.5, 5.0, d);
        let (x, y) = across.map_or_else(|| Self::rim(self.at), |u| self.across(u));
        put(
            k,
            [
                x,
                y,
                -self.at,
                self.step,
                self.sits,
                self.air,
                -self.head.0,
                self.head.1,
                0.0,
                blink(t, 4.3, 0.14),
                self.low,
                self.walks,
            ],
        );
    }
}

#[derive(Clone, Copy)]
struct Fish {
    x: f64,
    y: f64,
    heading: f64,
    fins: f64,
    bend: f64,
    quick: f64,
}

struct Koi {
    fish: [Fish; 2],
    scare: f64,
    age: f64,
    ripple: (f64, f64),
}

impl Koi {
    fn new() -> Self {
        let fish = |x: f64, heading, fins| Fish {
            x,
            y: 0.0,
            heading,
            fins,
            bend: 0.0,
            quick: 0.5,
        };
        Self {
            fish: [fish(1.15, -PI / 2.0, 0.0), fish(-1.15, PI / 2.0, 2.0)],
            scare: 0.0,
            age: 9.0,
            ripple: (0.0, 0.0),
        }
    }
}

impl Being for Koi {
    fn go(&mut self, now: &Now, k: &mut [f32; 16]) {
        let &Now { t, d, near, .. } = now;
        if now.touch {
            (self.scare, self.age, self.ripple) = (1.0, 0.0, (now.x, now.y));
        }
        self.scare = (self.scare - d * 0.9).max(0.0);
        self.age += d;
        let scared = self.scare > 0.2;
        for i in 0..2 {
            let (mut p, other) = (self.fish[i], self.fish[1 - i]);
            let n = i as f64;
            let ahead = p.x.atan2(p.y) + 0.55;
            let r = 1.17 + 0.10 * (t * 0.37 + n * 2.0).sin();
            let (mut x, mut y) = (ahead.sin() * r, ahead.cos() * r);
            if near > 0.3 && !scared {
                let g = t * 0.9 + n * PI;
                (x, y) = (now.x + g.cos() * 0.34, now.y + g.sin() * 0.34);
            }
            if scared {
                x = p.x + (p.x - self.ripple.0) * 3.0;
                y = p.y + (p.y - self.ripple.1) * 3.0;
            }
            // Not through each other, and not too far.
            let (dx, dy) = (p.x - other.x, p.y - other.y);
            let apart = dx.hypot(dy);
            if apart > 0.0 && apart < 0.55 {
                x += dx / apart * (0.55 - apart) * 1.6;
                y += dy / apart * (0.55 - apart) * 1.6;
            }
            if p.x.hypot(p.y) > 1.36 {
                (x, y) = (p.x * 0.5 + p.y * 0.9, p.y * 0.5 - p.x * 0.9);
            }
            let away = turn((y - p.y).atan2(x - p.x) - p.heading);
            let turns = (away * 3.2).clamp(-2.6, 2.6);
            let quick = if scared {
                1.5
            } else if near > 0.3 {
                (0.22 + (x - p.x).hypot(y - p.y) * 0.8).min(0.75)
            } else {
                0.50
            };
            p.quick = ease(p.quick, quick, 3.0, d);
            p.heading += turns * d;
            p.bend = ease(p.bend, turns, 5.0, d);
            p.x += p.heading.cos() * p.quick * d;
            p.y += p.heading.sin() * p.quick * d;
            p.fins += d * (3.2 + p.quick * 7.0);
            self.fish[i] = p;
        }
        let [a, b] = self.fish;
        put(
            k,
            [
                a.x,
                a.y,
                a.heading,
                a.fins,
                a.bend * 0.28,
                b.x,
                b.y,
                b.heading,
                b.fins,
                b.bend * 0.28,
                self.age,
                self.ripple.0,
                self.ripple.1,
            ],
        );
    }
}

#[derive(Default)]
struct Octopus {
    lets_go: f64,
    eyes: (f64, f64),
    squeezes: f64,
    touched: f64,
}

impl Being for Octopus {
    fn go(&mut self, now: &Now, k: &mut [f32; 16]) {
        let &Now { t, d, near, .. } = now;
        if now.touch {
            self.touched = 1.0;
        }
        self.touched = (self.touched - d * 0.8).max(0.0);
        let here = near > 0.3;
        self.lets_go = ease(self.lets_go, if here { 1.0 } else { 0.0 }, 3.5, d);
        let squeezes = if self.touched > 0.15 { 1.0 } else { 0.0 };
        self.squeezes = ease(self.squeezes, squeezes, 9.0, d);
        let (x, y) = if here {
            (now.x.clamp(-1.0, 1.0), (now.y - 1.2).clamp(-1.0, 1.0))
        } else {
            (
                0.8 * (t * 0.6).sin() * (t * 0.23).sin(),
                -0.3 + 0.3 * (t * 0.43).sin(),
            )
        };
        self.eyes.0 = ease(self.eyes.0, x, 6.0, d);
        self.eyes.1 = ease(self.eyes.1, y, 6.0, d);
        put(
            k,
            [
                self.lets_go,
                self.squeezes,
                self.eyes.0,
                self.eyes.1,
                blink(t, 4.6, 0.2),
                (t * 0.9).sin(),
            ],
        );
    }
}

struct Shark {
    /// Where around the picture, from the top.
    at: f64,
    tail: f64,
    since: f64,
    next: f64,
    leaps: bool,
    quick: f64,
    from: f64,
    to: f64,
    age: f64,
}

impl Shark {
    const FAR: f64 = 1.25;

    fn new() -> Self {
        Self {
            at: 0.6,
            tail: 0.0,
            since: 0.0,
            next: 5.0,
            leaps: false,
            quick: 0.6,
            from: 0.0,
            to: 0.0,
            age: 9.0,
        }
    }

    /// Where the leap is, and where it heads.
    fn leap(&self, u: f64) -> (f64, f64, f64) {
        // How far it goes on ahead before it turns.
        const AHEAD: f64 = 0.42;
        let (a, b) = (self.from, self.to);
        let (i, far) = (1.0 - u, Self::FAR);
        let along = |p: [f64; 4]| {
            let at = i * i * i * p[0]
                + 3.0 * i * i * u * p[1]
                + 3.0 * i * u * u * p[2]
                + u * u * u * p[3];
            let to = 3.0 * i * i * (p[1] - p[0])
                + 6.0 * i * u * (p[2] - p[1])
                + 3.0 * u * u * (p[3] - p[2]);
            (at, to)
        };
        let (x, dx) = along([
            a.sin() * far,
            a.sin() * far + a.cos() * AHEAD,
            b.sin() * far - b.cos() * AHEAD,
            b.sin() * far,
        ]);
        let (y, dy) = along([
            a.cos() * far,
            a.cos() * far - a.sin() * AHEAD,
            b.cos() * far + b.sin() * AHEAD,
            b.cos() * far,
        ]);
        (x, y, dy.atan2(dx))
    }
}

impl Being for Shark {
    fn go(&mut self, now: &Now, k: &mut [f32; 16]) {
        let &Now { t, d, near, .. } = now;
        self.since += d;
        self.age += d;
        if !self.leaps {
            self.quick = ease(self.quick, if near > 0.3 { 1.25 } else { 0.62 }, 3.0, d);
            self.at += self.quick * d;
            self.tail += d * (3.0 + self.quick * 6.0);
            if now.touch || self.since > self.next && near < 0.3 {
                (self.leaps, self.since) = (true, 0.0);
                self.next = 6.0 + 4.0 * some(t * 5.7);
                (self.from, self.to) = (self.at, self.at + 2.75);
            }
        }
        let (mut x, mut y) = (self.at.sin() * Self::FAR, self.at.cos() * Self::FAR);
        let (mut heading, mut mouth, mut leap) = (-self.at, 0.0, 0.0);
        if self.leaps {
            let u = (self.since / 1.35).min(1.0);
            (x, y, heading) = self.leap(u);
            mouth = step(0.08, 0.34, u) * (1.0 - step(0.60, 0.72, u));
            leap = (PI * u).sin();
            self.tail += d * 9.0;
            if u >= 1.0 {
                (self.leaps, self.at, leap) = (false, self.to, 0.0);
                (self.since, self.age) = (0.0, 0.0);
            }
        }
        let bend = if self.leaps { 0.0 } else { self.quick * 0.35 };
        put(
            k,
            [
                x,
                y,
                heading,
                self.tail,
                mouth,
                leap,
                self.at % TAU,
                self.age,
                bend,
            ],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// They do the same as in the page they were designed in: what
    /// `source/vivos/lives.cjs` wrote.
    #[test]
    fn they_live_as_they_were_designed() {
        let told = include_str!("../source/vivos/lives.txt");
        let (mut seen, mut life) = (0, None);
        for line in told.lines() {
            let mut words = line.split(' ');
            let key = words.next().unwrap_or_default();
            let step: usize = words.next().and_then(|n| n.parse().ok()).unwrap_or(0);
            let wanted: Vec<f32> = words.filter_map(|n| n.parse().ok()).collect();
            if step == 0 {
                life = Life::new(key);
            }
            let life = life.as_mut().unwrap_or_else(|| panic!("no {key}"));
            for n in step.saturating_sub(90)..step {
                life.go(1.0 / 30.0, pointer(n));
            }
            assert_eq!(wanted.len(), 16, "{key}");
            for (i, (got, wanted)) in life.pose().k.iter().zip(wanted).enumerate() {
                let close = (got - wanted).abs() < 2e-3 * wanted.abs().max(1.0);
                assert!(close, "{key} at {step}, K{i}: {got}, not {wanted}");
            }
            seen += 1;
        }
        assert_eq!(seen, 13 * 21);
    }

    /// As in `lives.cjs`: away, near, touched, and away again.
    fn pointer(n: usize) -> Option<Pointer> {
        let phase = n % 900;
        let a = n as f32 / 40.0;
        (300..600).contains(&phase).then(|| Pointer {
            at: (a.cos() * 0.8, a.sin() * 0.6),
            touch: phase.is_multiple_of(130),
        })
    }

    /// For as long as they live, and however slow the computer is.
    #[test]
    fn they_never_lose_their_way() {
        for key in crate::frames::FRAMES.iter().map(|f| f.key) {
            let Some(mut life) = Life::new(key) else {
                continue;
            };
            for n in 0..40_000 {
                let d = [0.016, 0.033, 0.1, 0.0][n / 7 % 4];
                life.go(d, pointer(n));
                let fine = life.pose().k.iter().all(|k| k.is_finite() && k.abs() < 1e5);
                assert!(fine, "{key} at {n}: {:?}", life.pose());
            }
        }
    }
}

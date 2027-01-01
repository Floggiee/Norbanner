use super::*;
use crate::roam::{
    Ledge, Mood,
    tests::{Test, UNIT, screen},
};

fn window(id: isize, left: f64, top: f64, right: f64, bottom: f64) -> Window {
    Window {
        id,
        left,
        top,
        right,
        bottom,
        firm: true,
    }
}

impl Test {
    /// On a screen with a bar at its left, as Norbanner's may be.
    fn with(mood: Mood, windows: &[Window]) -> Self {
        let mut t = Self::new(mood, [900.0, 1000.0]);
        t.see(windows);
        let area = t.place.areas[0];
        t.place.nooks = vec![
            Nook {
                area,
                side: Side::Left,
                deep: 59.0,
            },
            Nook {
                area,
                side: Side::Bottom,
                deep: 0.0,
            },
        ];
        t.wait(2.0);
        t
    }

    fn see(&mut self, windows: &[Window]) {
        self.place.ledges = crate::roam::ledges(windows);
        self.place.walls = walls(windows);
    }

    /// Until something happens, and what did on the way.
    fn until(&mut self, what: Happening, seconds: f64) -> Vec<Happening> {
        let mut all = Vec::new();
        for _ in 0..(seconds * 60.0) as u32 {
            self.tick();
            all.append(&mut self.roamer.happened);
            if all.contains(&what) {
                return all;
            }
        }
        panic!(
            "no {what:?} in {seconds} s, but {all:?}: {:?}",
            self.roamer.doing
        );
    }
}

#[test]
fn a_window_in_front_hides_part_of_a_side() {
    let all = walls(&[
        window(1, 0.0, 300.0, 500.0, 500.0),
        window(2, 400.0, 100.0, 900.0, 800.0),
    ]);
    let of = |id| -> Vec<_> {
        (all.iter().filter(|w| w.id == Some(id)))
            .map(|w| (w.x, w.side, w.top, w.bottom))
            .collect()
    };
    assert_eq!(
        of(2),
        [
            (400.0, 1.0, 100.0, 300.0),
            (400.0, 1.0, 500.0, 800.0),
            (900.0, -1.0, 100.0, 800.0)
        ]
    );
    assert_eq!(of(1).len(), 2);
}

#[test]
fn she_climbs_a_window_and_stands_on_it() {
    // One that rests on the floor, and one that she has to jump to.
    for bottom in [1040.0, 820.0] {
        let mut t = Test::with(Mood::Calm, &[window(7, 700.0, 500.0, 1400.0, bottom)]);
        // Not the bar, for this once.
        t.place.nooks.clear();
        t.roamer.wish(Wish::Climb);
        let mut poses = Vec::new();
        for _ in 0..60 * 40 {
            if !t.roamer.happened.is_empty() {
                break;
            }
            t.tick();
            t.roamer.happened.retain(|h| *h == Happening::Climbed);
            if poses.last() != Some(&t.her.pose()) {
                poses.push(t.her.pose());
            }
        }
        // It may also have been a jump, which is no climb of a side.
        assert!(poses.contains(&Pose::Climbing), "{bottom}: {poses:?}");
        assert!(poses.contains(&Pose::Hauling), "{bottom}: {poses:?}");
        assert_eq!(t.roamer.on, On::Ledge(7), "{bottom}");
        assert_eq!(t.roamer.at[1], 500.0);
    }
}

/// The bar is always there to climb; what she is asked for is a window.
#[test]
fn with_a_window_at_hand_she_seldom_climbs_the_bar() {
    // Above the floor, as windows are left.
    let mut t = Test::with(Mood::Calm, &[window(7, 700.0, 450.0, 1300.0, 992.0)]);
    let mut windows = 0;
    for _ in 0..100 {
        t.roamer.at = [600.0, 1040.0];
        let (place, area) = (t.place.clone(), t.place.areas[0]);
        assert!(t.roamer.scale(&place, area));
        if let Doing::Going {
            then: Then::Grip { wall, .. } | Then::Catch { wall, .. },
            ..
        } = t.roamer.doing
        {
            windows += usize::from(wall.id == Some(7));
        }
    }
    assert!((65..100).contains(&windows), "{windows} of 100");
}

/// On the side of a window, some way up.
fn climbing(t: &mut Test) {
    t.place.nooks.clear();
    t.roamer.wish(Wish::Climb);
    for _ in 0..60 * 40 {
        t.tick();
        if matches!(t.roamer.doing, Doing::Climbing { .. }) && t.roamer.at[1] < 1000.0 {
            return;
        }
    }
    panic!("she does not climb: {:?}", t.roamer.doing);
}

#[test]
fn she_goes_with_the_window_she_climbs_and_falls_when_it_closes() {
    let mut t = Test::with(Mood::Calm, &[window(7, 700.0, 400.0, 1400.0, 1040.0)]);
    climbing(&mut t);
    let [x, y] = t.roamer.at;
    t.see(&[window(7, 760.0, 370.0, 1460.0, 1010.0)]);
    t.tick();
    let [x2, y2] = t.roamer.at;
    assert!((x2 - x - 60.0).abs() < 0.01, "{x} {x2}");
    assert!((y2 - y + 30.0).abs() < 4.0, "{y} {y2}");
    t.see(&[]);
    t.wait(2.0);
    assert!(t.roamer.happened.contains(&Happening::LostGround));
    assert_eq!(t.roamer.at[1], 1040.0);
    assert_eq!(t.roamer.on, On::Floor);
}

#[test]
fn given_something_or_taken_she_lets_go_of_the_wall() {
    let mut t = Test::with(Mood::Calm, &[window(7, 700.0, 400.0, 1400.0, 1040.0)]);
    climbing(&mut t);
    t.her.eat(false);
    t.wait(2.0);
    assert_eq!(t.roamer.on, On::Floor);
    let mut t = Test::with(Mood::Calm, &[window(7, 700.0, 400.0, 1400.0, 1040.0)]);
    climbing(&mut t);
    t.roamer.hold();
    t.roamer.let_go([0.0; 2], UNIT);
    t.wait(2.0);
    assert_eq!(t.roamer.on, On::Floor);
}

#[test]
fn her_hands_give_way_and_she_goes_on() {
    let mut t = Test::with(Mood::Calm, &[window(7, 700.0, 330.0, 1400.0, 1040.0)]);
    climbing(&mut t);
    let Doing::Climbing { to, up, .. } = t.roamer.doing else {
        panic!("not climbing");
    };
    // High enough not to reach the floor.
    while t.roamer.at[1] > 800.0 {
        t.tick();
    }
    let from = t.roamer.at[1];
    t.roamer.doing = Doing::Slipping {
        until: t.roamer.clock + 0.5,
        to,
        up,
    };
    t.wait(0.4);
    assert!(t.roamer.at[1] > from + 20.0);
    t.until(Happening::Climbed, 20.0);
}

#[test]
fn she_hides_behind_the_bar_and_comes_out_when_found() {
    let mut t = Test::with(Mood::Calm, &[]);
    t.roamer.wish(Wish::Hide);
    t.until(Happening::Hid, 60.0);
    assert!(t.roamer.hidden());
    let (nook, depth) = t.roamer.hiding().unwrap_or_else(|| panic!("not hiding"));
    assert_eq!((nook.side, depth), (Side::Left, 1.0));
    assert!(t.roamer.shown_at(UNIT)[0] < -100.0, "she is still seen");
    // Her place stays on the screen, not on the next one.
    assert!(t.roamer.at[0] > 0.0);
    t.wait(1.0);
    assert_eq!(t.her.pose(), Pose::Hidden);
    t.roamer.come_out();
    t.until(Happening::CameOut, 1.5);
    t.wait(3.0);
    assert!(t.roamer.on_ground());
}

/// She may slip as soon as she starts, and be on the floor again.
#[test]
fn asked_to_hide_she_always_does() {
    let mut slipped = 0;
    for seed in 1..=60_u64 {
        let mut t = Test::with(Mood::Playful, &[]);
        t.roamer = Roamer::new([500.0, 1000.0], seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        t.roamer.wish(Wish::Hide);
        let on_the_way = t.until(Happening::Hid, 40.0);
        slipped += usize::from(on_the_way.contains(&Happening::Slipped));
    }
    assert!(slipped > 0, "this proves nothing of slipping");
}

#[test]
fn without_a_bar_she_hides_below_and_not_for_ever() {
    let mut t = Test::with(Mood::Calm, &[]);
    t.place.nooks.remove(0);
    t.roamer.wish(Wish::Hide);
    t.until(Happening::Hid, 60.0);
    assert_eq!(t.roamer.hiding().map(|(n, _)| n.side), Some(Side::Bottom));
    assert!(t.roamer.shown_at(UNIT)[1] > 1040.0 + 640.0 * UNIT);
    t.until(Happening::CameOut, 65.0);
    assert_eq!(t.roamer.at[1], 1040.0);
}

#[test]
fn she_gets_down_from_a_window_to_hide() {
    let mut t = Test::with(Mood::Calm, &[window(7, 0.0, 500.0, 1920.0, 1040.0)]);
    t.roamer.hold();
    t.roamer.at = [900.0, 300.0];
    t.roamer.let_go([0.0; 2], UNIT);
    t.wait(1.0);
    assert_eq!(t.roamer.on, On::Ledge(7));
    t.roamer.wish(Wish::Hide);
    t.until(Happening::Hid, 80.0);
}

#[test]
fn asked_for_something_else_she_leaves_where_she_hides() {
    let mut t = Test::with(Mood::Calm, &[]);
    t.roamer.wish(Wish::Hide);
    t.until(Happening::Hid, 60.0);
    t.roamer.wish(Wish::Act(Pose::Dancing, 5.0));
    t.wait(5.5);
    assert_eq!(t.her.pose(), Pose::Dancing);
}

#[test]
fn if_the_bar_goes_away_she_does_not_go_with_it() {
    let mut t = Test::with(Mood::Calm, &[]);
    t.roamer.wish(Wish::Hide);
    t.until(Happening::Hid, 60.0);
    t.place.nooks.clear();
    t.wait(2.0);
    assert!(t.roamer.hiding().is_none());
    assert!(t.roamer.on_ground());
}

#[test]
fn left_to_herself_she_climbs_hides_and_never_leaves_the_screens() {
    for (seed, mood) in [(3, Mood::Playful), (8, Mood::Naughty)] {
        let mut t = Test::with(
            mood,
            &[
                window(1, 1000.0, 420.0, 1700.0, 1000.0),
                window(2, 250.0, 640.0, 850.0, 1040.0),
                window(3, 700.0, 300.0, 1300.0, 700.0),
            ],
        );
        t.roamer.seed = seed;
        // Another screen at the left: behind the bar there is somebody's
        // other window.
        t.place.areas.push(screen(-1920.0, 1040.0));
        let mut all = Vec::new();
        let mut last = t.roamer.at;
        for _ in 0..60 * 60 * 20 {
            t.tick();
            let at = t.roamer.at;
            assert!(
                at[0] > -1920.0 && at[0] < 1920.0 && at[1] <= 1040.0,
                "{at:?}"
            );
            let step = (at[0] - last[0]).hypot(at[1] - last[1]);
            assert!(step < 45.0, "{mood:?}: {step} {:?}", t.roamer.doing);
            last = at;
            all.append(&mut t.roamer.happened);
        }
        let count = |what| all.iter().filter(|h| **h == what).count();
        println!(
            "{mood:?}: {} up, {} slips, {} hides",
            count(Happening::Climbed),
            count(Happening::Slipped),
            count(Happening::Hid)
        );
        for what in [Happening::Climbed, Happening::Slipped, Happening::Hid] {
            assert!(count(what) > 0, "{mood:?}: never {what:?}");
        }
        assert!(count(Happening::Hid).abs_diff(count(Happening::CameOut)) <= 1);
    }
}

#[test]
fn a_ledge_that_only_looks_like_the_top_is_not_stood_on() {
    let mut t = Test::with(Mood::Calm, &[window(7, 700.0, 500.0, 1400.0, 1040.0)]);
    climbing(&mut t);
    // Another window covers the top while she is on her way.
    t.place.ledges = vec![Ledge {
        id: 7,
        left: 1200.0,
        right: 1400.0,
        y: 500.0,
    }];
    t.wait(12.0);
    assert_ne!(t.roamer.on, On::Ledge(7));
}

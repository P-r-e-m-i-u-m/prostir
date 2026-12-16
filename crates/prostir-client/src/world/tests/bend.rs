//! Scenarios of bending by hand and the handles (`world/grabs/bend.rs`): which monitors
//! a bend takes, how far, what the others do, what the menu and a reset do to it, and
//! how it is kept.

use super::*;
use crate::settings::Curve;
use prostir_layout::space::{Bend, MOST_ARC};

/// The set of monitor `n` bent with `drag` from where it stands to curvature `k`, over
/// a few frames, and let go.
fn bend(sim: &mut Sim, n: u32, drag: Drag, k: f32) {
    sim.s.drag = drag;
    let k0 = sim.world.bend_start(super::k(n), &sim.s).expect("bent").k;
    for i in 1..=8 {
        sim.world.bend(&sim.s, k0 + (k - k0) * i as f32 / 8.0);
        sim.after(11);
    }
    sim.world.bend_end();
}

/// The angle display `n` is drawn round (0 flat).
fn angle(sim: &Sim, n: u32) -> f32 {
    let p = sim.place(k(n));
    sim.world
        .curve_of(k(n), &sim.s)
        .map_or(0.0, |b| b.angle(p.width))
}

/// Every pair of the shown displays that cuts into another as drawn.
fn cutting(sim: &Sim) -> Vec<(DisplayKey, DisplayKey)> {
    let w = &sim.world;
    let faces: Vec<(DisplayKey, Face)> = w
        .sizes
        .iter()
        .filter_map(|&(id, _, _)| {
            let p = *w.placements.get(&id)?;
            Some((id, w.face(&sim.s, id, &p, w.height_of(id))))
        })
        .collect();
    let mut out = Vec::new();
    for (i, a) in faces.iter().enumerate() {
        for b in &faces[i + 1..] {
            if space::cut(&a.1, &b.1) {
                out.push((a.0, b.0));
            }
        }
    }
    out
}

/// "One monitor": only the one bent bends, round its width times the curvature, its
/// width (along its arc) and its middle as they were; the others stay flat and where
/// they were. It is kept, and the menu shows "Custom".
#[test]
fn one_monitor_bends_alone() {
    let mut sim = Sim::at_desk();
    let before = sim.places();
    assert!(!sim.world.has_own_bends());
    bend(&mut sim, 2, Drag::One, 1.0);
    let w = sim.place(k(2)).width;
    assert!((angle(&sim, 2) - w).abs() < 1e-5, "{}", angle(&sim, 2));
    assert_eq!(sim.world.curve_of(k(2), &sim.s), Some(Bend::Angle(w)));
    assert!(
        near(&sim.place(k(2)), &before[&k(2)]),
        "it stays where it is"
    );
    for n in [1, 3] {
        assert_eq!(angle(&sim, n), 0.0);
        assert!(near(&sim.place(k(n)), &before[&k(n)]), "{n} stays");
    }
    assert!(sim.world.has_own_bends());
    assert_eq!(sim.world.desk().arrangement().bends.len(), 1, "kept");
    assert!(sim.world.take_saves().has(File::Desk));
    assert!(cutting(&sim).is_empty());
}

/// "Row": the row the monitor is glued in bends, all on one cylinder; "All
/// together": every monitor.
#[test]
fn a_row_and_all_bend_together() {
    for drag in [Drag::Row, Drag::All] {
        let mut sim = Sim::at_desk();
        sim.s.magnet = true;
        bend(&mut sim, 1, drag, 0.8);
        for n in 1..=3 {
            let w = sim.place(k(n)).width;
            assert!((angle(&sim, n) - 0.8 * w).abs() < 1e-5, "{drag:?} {n}");
        }
        assert!(cutting(&sim).is_empty(), "{drag:?}");
    }
}

/// Bent flat again with the menu's curve flat, a monitor follows the menu again (no
/// own angle); with the menu's curve on, it stays flat (an own angle of nothing). A
/// bend let go where it began changes nothing. No monitor goes round more than 120
/// degrees.
#[test]
fn flat_again_and_as_far_as_it_goes() {
    let mut sim = Sim::at_desk();
    bend(&mut sim, 2, Drag::One, 1.0);
    bend(&mut sim, 2, Drag::One, 0.0);
    assert!(!sim.world.has_own_bends(), "follows the flat menu");
    assert!(sim.world.desk().arrangement().bends.is_empty());

    sim.s.curve = Curve::Gentle;
    sim.world.curve_chosen(&sim.s);
    sim.settled();
    let gentle = angle(&sim, 2);
    assert!(gentle > 0.1);
    sim.s.drag = Drag::One;
    let start = sim.world.bend_start(k(2), &sim.s).expect("bent");
    let w2 = sim.place(k(2)).width;
    assert!((start.k * w2 - gentle).abs() < 1e-5, "{start:?}");
    assert!((start.most * w2 - MOST_ARC).abs() < 1e-5, "{start:?}");
    assert!(!sim.world.has_own_bends(), "held, nothing changed yet");
    sim.world.bend(&sim.s, start.k);
    assert!(!sim.world.has_own_bends(), "nor asked where it is");
    sim.world.bend_end();
    assert!(!sim.world.has_own_bends(), "nothing changed");
    let width = sim.place(k(2)).width;
    bend(&mut sim, 2, Drag::One, 3.9f32.to_radians() / width);
    assert_eq!(
        angle(&sim, 2),
        0.0,
        "less than 4 degrees is flat, on a curved menu"
    );
    assert_eq!(sim.world.curve_of(k(2), &sim.s), None);
    assert!(sim.world.has_own_bends());

    bend(&mut sim, 2, Drag::One, 50.0);
    assert!(
        (angle(&sim, 2) - MOST_ARC).abs() < 1e-5,
        "{}",
        angle(&sim, 2)
    );
}

/// The menu's curve chosen, or the arrangement reset: every monitor follows the menu
/// again. A preset laid out and the arrangement made larger keep each angle.
#[test]
fn the_menu_and_reset_take_own_bends() {
    let mut sim = Sim::at_desk();
    bend(&mut sim, 2, Drag::One, 1.0);
    let own = angle(&sim, 2);
    sim.world.preset_chosen(&sim.s, sim.now);
    sim.settled();
    assert!((angle(&sim, 2) - own).abs() < 1e-5, "a preset keeps it");

    // Everything made larger together: its shape stays.
    sim.s.drag = Drag::All;
    let thing = Thing::Display(k(1));
    let from = sim.world.hold_any(thing, &sim.s).expect("taken");
    sim.world.resize_start(k(1)).expect("resized");
    sim.world.resize(&sim.s, from.width * 1.2, sim.head.0);
    sim.world.resize_end();
    sim.world.let_go_of(thing, &sim.s, sim.now);
    sim.settled();
    assert_eq!(
        sim.world.bends.get(&k(2)).copied(),
        Some(own),
        "the same angle"
    );

    sim.world.clear_bends();
    assert!(!sim.world.has_own_bends());
    assert_eq!(angle(&sim, 2), 0.0);
    bend(&mut sim, 2, Drag::One, 1.0);
    sim.world
        .reset_arrangement(&sim.s, (Vec3::ZERO, -Vec3::Z), sim.now);
    assert!(!sim.world.has_own_bends(), "reset");
}

/// Its edges come in and towards the eye: one standing in front of its right edge
/// makes room as it bends; held by the other hand it cannot, and the bend stops as
/// far as there is room, cutting into nothing.
#[test]
fn the_others_make_room() {
    for held in [false, true] {
        let mut sim = Sim::at_desk();
        sim.s.magnet = false;
        // 1 stands in the middle, facing the eye.
        let one = sim.place(k(1));
        let edge = one.position + one.rotation * Vec3::X * (one.width / 2.0);
        let front = Placement {
            position: edge + one.normal() * 0.06 - one.rotation * Vec3::X * 0.125,
            rotation: one.rotation,
            width: 0.6,
        };
        sim.world.placements.insert(k(3), front);
        sim.settled();
        assert!(near(&sim.place(k(3)), &front), "where it was put");
        assert!(cutting(&sim).is_empty(), "clear while flat");
        if held {
            sim.world
                .hold_any(Thing::Display(k(3)), &sim.s)
                .expect("taken");
        }
        bend(&mut sim, 1, Drag::One, 1.5);
        assert!(cutting(&sim).is_empty(), "held {held}");
        let moved = sim.place(k(3)).position.distance(front.position);
        let wanted = 1.5 * one.width;
        if held {
            assert!(moved < 1e-5, "held, it stays");
            assert!(angle(&sim, 1) < wanted - 0.05, "{}", angle(&sim, 1));
            assert!(angle(&sim, 1) > 0.0, "as far as there is room");
        } else {
            assert!(moved > 0.001, "made room: {moved} {}", angle(&sim, 1));
            assert!((angle(&sim, 1) - wanted.min(MOST_ARC)).abs() < 1e-4);
        }
    }
}

/// The handles: of one monitor round its picture, taken by it; of a glued row round
/// the box of it, taken by its anchor; of "All together" taken by the middle one.
/// None in cinema; no bending handle where the runtime draws no curves, and nothing
/// to bend then.
#[test]
fn handle_sets() {
    let mut sim = Sim::at_desk();
    sim.s.magnet = true;
    sim.s.drag = Drag::One;
    let one = sim.world.handle_set(k(1), &sim.s).expect("handles");
    assert_eq!(one.anchor, k(1));
    assert!(one.bend);
    assert!(one.outline.bar.y < sim.place(k(1)).position.y);
    sim.s.drag = Drag::All;
    let all = sim.world.handle_set(k(3), &sim.s).expect("handles");
    assert_eq!(all.anchor, k(1), "the middle one");
    assert!(all.outline.width > 3.0 * sim.place(k(1)).width * 0.9);
    sim.s.drag = Drag::Row;
    let row = sim.world.handle_set(k(3), &sim.s).expect("handles");
    let anchor = sim.world.anchor_of(&[k(1), k(2), k(3)]);
    assert_eq!(Some(row.anchor), anchor);

    let mut flat = Sim::at_desk();
    flat.world.curve_supported = false;
    let h = flat.world.handle_set(k(1), &flat.s).expect("handles");
    assert!(!h.bend);
    assert_eq!(flat.world.bend_start(k(1), &flat.s), None);

    cinema(&mut sim, true);
    assert_eq!(sim.world.handle_set(k(1), &sim.s), None);
}

/// Kept in `layout.txt`, a monitor's own angle comes back after a restart; the
/// menu shows "Custom" only once a bent monitor shows.
#[test]
fn own_bends_come_back() {
    let mut sim = Sim::at_desk();
    bend(&mut sim, 2, Drag::One, 1.0);
    let own = angle(&sim, 2);
    let mut text = String::new();
    sim.world.desk().write_text(&mut text);
    assert!(text.contains(&format!("bend {} ", k(2))), "{text}");

    let mut again = Sim::new(Some(&text));
    again.connect(PC);
    again.list(three());
    assert!(!again.world.has_own_bends(), "none shows yet");
    for n in 1..=3 {
        again.stream(n, QHD);
    }
    again.settled();
    assert!(again.world.has_own_bends());
    assert!(
        (angle(&again, 2) - own).abs() < 1e-3,
        "{}",
        angle(&again, 2)
    );
}

/// A profile keeps each monitor's own angle by its number among the profile's
/// monitors, and a switch to it gives the angle to the monitor that takes that place.
#[test]
fn a_profile_keeps_own_bends() {
    let mut sim = Sim::at_desk();
    bend(&mut sim, 2, Drag::One, 1.0);
    let own = angle(&sim, 2);
    let order: Vec<DisplayKey> = sim.world.monitors().iter().map(|m| m.0).collect();
    let at = order.iter().position(|&m| m == k(2)).expect("listed");
    let saved = sim.world.profile(Vec::new(), |_| 100);
    assert_eq!(saved.bends.len(), 1);
    assert_eq!(saved.bends[0].0, at);
    sim.world.clear_bends();

    sim.world.switch_to(Some((
        PC,
        ProfileSwitch {
            frame: saved.frame,
            rows: saved.rows,
            bends: saved.bends,
            ..ProfileSwitch::new(ReqId(3), saved.places)
        },
    )));
    sim.world
        .profile_made(vec![k(11), k(12), k(13)], &sim.s, sim.head.1, sim.now);
    sim.list(vec![monitor(11, QHD), monitor(12, QHD), monitor(13, QHD)]);
    for n in 11..=13 {
        sim.stream(n, QHD);
    }
    sim.settled();
    let new = [11, 12, 13][at];
    assert!(
        (angle(&sim, new) - own).abs() < 1e-3,
        "{}",
        angle(&sim, new)
    );
    assert!(sim.world.has_own_bends());
    for n in [11, 12, 13].into_iter().filter(|&n| n != new) {
        assert_eq!(sim.world.curve_of(k(n), &sim.s), None, "{n}");
    }
}

/// The monitors glued to `n` as the magnet and "Row" see them (each by the edges the
/// eye sees), `n` first.
fn glued(sim: &mut Sim, n: u32) -> Vec<DisplayKey> {
    let bends: Vec<_> = sim
        .world
        .sizes
        .iter()
        .map(|m| (m.0, sim.world.curve_of(m.0, &sim.s)))
        .collect();
    let bend_of = |id| bends.iter().find(|b| b.0 == id).and_then(|b| b.1);
    let mut out = Vec::new();
    let w = &mut sim.world;
    layout::glued_group(
        &w.placements,
        (&w.sizes, &bend_of),
        w.center.0,
        k(n),
        &mut w.stick,
        &mut out,
    );
    out
}

/// The desk curved as `how` says: the menu's curve and laid out anew ("Gentle",
/// "Strong"), or every monitor bent by hand round 0.5 radians on a flat menu or a
/// "Gentle" one.
fn curved_desk(how: (Curve, bool)) -> Sim {
    let mut sim = Sim::at_desk();
    sim.s.magnet = true;
    sim.s.curve = how.0;
    sim.world.curve_chosen(&sim.s);
    sim.world.preset_chosen(&sim.s, sim.now);
    sim.settled();
    if how.1 {
        let w = sim.place(k(2)).width;
        bend(&mut sim, 2, Drag::All, 0.5 / w);
    }
    sim
}

const CURVED: [(Curve, bool); 4] = [
    (Curve::Gentle, false),
    (Curve::Strong, false),
    (Curve::Flat, true),
    (Curve::Gentle, true),
];

/// Curved monitors, by the menu or by hand: laid out, they meet edge to edge as the
/// eye sees them; one carried 3 cm away from its neighbour and let go sticks to it
/// again, glued, cutting into nothing.
#[test]
fn the_magnet_joins_curved_monitors() {
    for how in CURVED {
        let mut sim = curved_desk(how);
        assert!(cutting(&sim).is_empty(), "{how:?}");
        if !how.1 {
            assert_eq!(glued(&mut sim, 2).len(), 3, "{how:?}: laid out glued");
        }
        // The one furthest from the middle one, away from it.
        let (two, mut far) = (sim.place(k(2)), 1);
        if sim.place(k(3)).position.distance(two.position)
            > sim.place(k(1)).position.distance(two.position)
        {
            far = 3;
        }
        let p = sim.place(k(far));
        let near = [1, 2, 3]
            .into_iter()
            .filter(|&n| n != far)
            .min_by(|a, b| {
                let d = |n: u32| sim.place(k(n)).position.distance(p.position);
                d(*a).total_cmp(&d(*b))
            })
            .expect("two others");
        let away = (p.position - sim.place(k(near)).position).normalize();
        let position = p.position + away * 0.03;
        let moved = Placement {
            position,
            rotation: layout::facing(position, sim.head.0),
            ..p
        };
        sim.s.drag = Drag::One;
        let thing = Thing::Display(k(far));
        sim.world.hold_any(thing, &sim.s).expect("taken");
        sim.world.drag(&sim.s, thing, moved, sim.head.0);
        let stuck = sim.world.let_go_of(thing, &sim.s, sim.now);
        sim.settled();
        assert!(stuck, "{how:?}: sticks");
        assert!(glued(&mut sim, far).contains(&k(near)), "{how:?}: glued");
        assert!(cutting(&sim).is_empty(), "{how:?}: {:?}", cutting(&sim));
    }
}

/// A row glued together (the magnet on) and bent with "Row" stays a row: every seam
/// still glued as the eye sees it, nothing cut.
#[test]
fn a_row_stays_glued_after_a_bend() {
    for curve in [Curve::Flat, Curve::Gentle] {
        let mut sim = curved_desk((curve, false));
        assert_eq!(glued(&mut sim, 2).len(), 3, "{curve:?}");
        let w = sim.place(k(2)).width;
        for to in [0.6, 1.2, 0.2] {
            bend(&mut sim, 2, Drag::Row, to / w);
            assert_eq!(glued(&mut sim, 2).len(), 3, "{curve:?} {to}");
            assert!(cutting(&sim).is_empty(), "{curve:?} {to}");
        }
    }
}

//! Bending by hand, and the handles: which monitors a handle of one moves, resizes and
//! bends (the set `Settings.drag` says), where its handles stand, and how a set is bent
//! round its own angle while the others make room, as for a resize.
//!
//! These are methods of [`World`], whose fields are in the `world` module.

use super::super::{Curves, STEP_WORK, World};
use crate::ids::DisplayKey;
use crate::layout;
use crate::layout::{Begin, Placement, Role, Rule};
use crate::settings::{Drag, Settings};
use glam::Vec3;
use prostir_layout::space::{MOST_ARC, SNAPS_FLAT};

/// The handles of a set of monitors that moves as one (see [`World::handle_set`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HandleSet {
    /// The monitor taken for the whole set: held to carry it, resized, bent.
    pub anchor: DisplayKey,
    /// Where its handles stand.
    pub outline: layout::Outline,
    /// Whether it has a bending handle: not for a window panel, nor where the runtime
    /// draws no curved layers.
    pub bend: bool,
}

/// A bend in hand (see [`World::bend_start`]).
#[derive(Debug, Clone, Copy)]
pub(in super::super) struct Bending {
    anchor: DisplayKey,
    /// The curvature the set stands at (1 / metres; 0 flat): the last that fitted.
    k: f32,
    /// One found not to fit, beyond `k` (as `grow` keeps a size).
    full: Option<f32>,
    /// The radius of the menu's curve when the bend began: a monitor bent flat with a
    /// curved menu keeps its own angle of nothing, with a flat one follows the menu.
    menu: Option<f32>,
    /// Whether any bend fitted since it began.
    changed: bool,
}

/// One of a set in a bend: its own angle before the bend began (none: it followed
/// the menu), and the one it stands at (radians).
#[derive(Debug, Clone, Copy)]
pub(in super::super) struct Bent {
    id: DisplayKey,
    was: Option<f32>,
    now: f32,
    /// Its own angle before the frame's try: put back where the try does not fit.
    before: Option<f32>,
}

/// A bend begun (see [`World::bend_start`]): the anchor's curvature now and the most
/// it can take (1 / metres).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BendStart {
    pub k: f32,
    pub most: f32,
}

/// How far round a monitor `width` wide (along its arc) goes at curvature `k`: on a
/// cylinder of radius 1 / `k`, but never past [`MOST_ARC`]; less than [`SNAPS_FLAT`]
/// is flat.
fn angle_at(width: f32, k: f32) -> f32 {
    let angle = width * k;
    if angle < SNAPS_FLAT {
        0.0
    } else {
        angle.min(MOST_ARC)
    }
}

impl World {
    /// The monitors a handle of display `id` moves as one, into `handle_group`: with
    /// "All together" every monitor (and the laptop screen) placed, with "Row" those
    /// glued to it (with the magnet on), else it alone; a window panel alone. And the
    /// one taken for them: the group's anchor (see [`World::anchor_of`]) for a row; for
    /// "All together" chosen by the caller, once it knows the box. None where there are
    /// no handles: in cinema, for a display not placed or not shown.
    fn handle_members(&mut self, s: &Settings, id: DisplayKey) -> Option<DisplayKey> {
        if self.cinema || !self.placements.contains_key(&id) || !self.streams(id) {
            return None;
        }
        let mut group = std::mem::take(&mut self.handle_group);
        group.clear();
        let anchor = if self.is_window(id) {
            group.push(id);
            id
        } else if s.drag == Drag::All {
            group.extend(
                self.sizes
                    .iter()
                    .map(|m| m.0)
                    .filter(|k| !self.is_window(*k) && self.placements.contains_key(k)),
            );
            id
        } else if s.drag == Drag::Row && s.magnet {
            // Not `self.curves`: the magnet's memory changes while it is asked.
            let curves = Curves {
                supported: self.curve_supported,
                screens: &self.screens,
                bends: &self.bends,
                menu: self.menu_radius(s),
            };
            layout::glued_group(
                &self.placements,
                (&self.sizes, &|k| curves.of(k)),
                self.center.0,
                id,
                &mut self.stick,
                &mut group,
            );
            group.retain(|k| !self.is_window(*k) && self.streams(*k));
            if group.is_empty() {
                group.push(id);
            }
            self.anchor_of(&group).unwrap_or(id)
        } else {
            group.push(id);
            id
        };
        self.handle_group = group;
        Some(anchor)
    }

    /// The handles of display `id` and the set they move as one (see
    /// `World::handle_members`): one monitor has them round its picture, a set round
    /// the box of all of theirs in the arrangement's frame, on the circle it stands on,
    /// "All together" taken by the monitor nearest the box's middle. None where there
    /// are none. Allocates nothing once its buffers are large enough.
    pub fn handle_set(&mut self, id: DisplayKey, s: &Settings) -> Option<HandleSet> {
        let mut anchor = self.handle_members(s, id)?;
        let eye = self.center.0;
        let group = std::mem::take(&mut self.handle_group);
        let height = |k: DisplayKey| self.height_of(k);
        let outline = if let [one] = group[..] {
            self.placements
                .get(&one)
                .map(|p| layout::outline(p, height(one), self.curve_of(one, s), eye))
        } else {
            let points = group.iter().filter_map(|&k| {
                let p = self.placements.get(&k)?;
                Some(layout::reaching_points(p, height(k), self.curve_of(k, s)))
            });
            let frame = layout::frame(self.center, self.tilt);
            let outline = layout::outline_of_set(&frame, points.flatten(), self.radius);
            if s.drag == Drag::All
                && let Some(o) = &outline
            {
                // Under the middle of the box: round the eye, the same way.
                anchor = nearest(&self.placements, &group, eye, o.bar - eye).unwrap_or(anchor);
            }
            outline
        };
        // Back on every way out, so the next frame allocates nothing.
        self.handle_group = group;
        let outline = outline?;
        Some(HandleSet {
            anchor,
            outline,
            bend: self.curve_supported && !self.is_window(anchor),
        })
    }

    /// A hand takes the bending handle of the set of display `id` (see
    /// [`World::handle_set`]): its curvature now (1 / metres, 0 flat), that of the
    /// anchor, which the hand changes from there, and the most it can take (where the
    /// anchor goes round [`MOST_ARC`]; the hand's way ends there, with no stretch
    /// where nothing changes). None where it cannot be bent: a window panel, a runtime
    /// without curved layers, a resize or another bend on. Nothing is kept as its own
    /// until the angle changes.
    pub fn bend_start(&mut self, id: DisplayKey, s: &Settings) -> Option<BendStart> {
        if !self.curve_supported || self.resizing.is_some() || self.bending.is_some() {
            return None;
        }
        let anchor = self.handle_members(s, id)?;
        if self.is_window(anchor) {
            return None;
        }
        let mut bent = std::mem::take(&mut self.bent);
        bent.clear();
        for &k in &self.handle_group {
            let Some(p) = self.placements.get(&k) else {
                continue;
            };
            let now = self.curve_of(k, s).map_or(0.0, |b| b.angle(p.width));
            let was = self.bends.get(&k).copied();
            bent.push(Bent {
                id: k,
                was,
                now,
                before: was,
            });
        }
        // Nearest the anchor first, round the eye: the order seams are closed in (see
        // `World::reglue`).
        let eye = self.center.0;
        let from_anchor = |b: &Bent| {
            let to = |k| self.placements.get(&k).map(|p| p.position - eye);
            to(b.id)
                .zip(to(anchor))
                .map_or(0.0, |(p, a)| p.angle_between(a))
        };
        bent.sort_unstable_by(|a, b| from_anchor(a).total_cmp(&from_anchor(b)));
        self.bent = bent;
        let width = self
            .placements
            .get(&anchor)
            .map_or(0.0, |p| p.width)
            .max(1e-3);
        let k = self
            .curve_of(anchor, s)
            .map_or(0.0, |b| b.angle(width) / width);
        self.apart.end();
        self.bending = Some(Bending {
            anchor,
            k,
            full: None,
            menu: self.menu_radius(s),
            changed: false,
        });
        self.look_round(s, None);
        Some(BendStart {
            k,
            most: MOST_ARC / width,
        })
    }

    /// The set being bent is asked to stand at curvature `k` (1 / metres, 0 flat): each
    /// of it round the angle its width goes round a cylinder of radius 1 / `k` (no more
    /// than 120 degrees, see `angle_at`), "All together" all on one cylinder. The
    /// others make room as for a resize; where they cannot, it goes half the way to
    /// what did not fit, frame after frame, so it comes as near to that as there is
    /// room for. Two tries a frame at most.
    pub fn bend(&mut self, s: &Settings, k: f32) {
        let Some(mut b) = self.bending else {
            return;
        };
        if !k.is_finite() {
            return;
        }
        let k = k.max(0.0);
        // Known not to fit, on the way there.
        let past = |full: f32| (full - b.k) * (k - full) >= 0.0 && full != b.k;
        let mut tries = 2;
        if !b.full.is_some_and(past) {
            if k == b.k {
                return;
            }
            tries -= 1;
            if self.bend_to(s, k) {
                (b.k, b.full, b.changed) = (k, None, true);
                self.bending = Some(b);
                return;
            }
            b.full = Some(k);
        }
        for _ in 0..tries {
            let Some(full) = b.full else {
                break;
            };
            // Near enough: a hundredth of a degree on a metre-wide monitor.
            if (full - b.k).abs() < 2e-4 {
                break;
            }
            let half = (b.k + full) / 2.0;
            if self.bend_to(s, half) {
                (b.k, b.changed) = (half, true);
            } else {
                b.full = Some(half);
            }
        }
        self.bending = Some(b);
    }

    /// The set bent to curvature `k`, the others making room: whether that fits (where
    /// not, nothing changes).
    fn bend_to(&mut self, s: &Settings, k: f32) -> bool {
        let mut bent = std::mem::take(&mut self.bent);
        for b in &mut bent {
            if let Some(p) = self.placements.get(&b.id) {
                b.before = self.bends.insert(b.id, angle_at(p.width, k));
            }
        }
        self.look_round(s, None);
        self.apart.allow(STEP_WORK);
        let anchor = self.bending.map(|b| b.anchor);
        let fits = self.bend_step(anchor, &bent);
        if fits && (s.drag == Drag::All || s.magnet && s.drag == Drag::Row) {
            self.reglue(s, anchor, &bent);
        }
        for b in &mut bent {
            if fits {
                b.now = self.bends.get(&b.id).copied().unwrap_or(b.now);
            } else if let Some(angle) = b.before {
                self.bends.insert(b.id, angle);
            } else {
                // Followed the menu until now: it still does.
                self.bends.remove(&b.id);
            }
        }
        self.bent = bent;
        if fits {
            self.dragged = true;
        } else {
            // The room as it stands again.
            self.look_round(s, None);
        }
        fits
    }

    /// One step of `apart` for a bend: the `anchor` stays where it stands, curved anew,
    /// and the others make room, each within the bounds a hand keeps to (or no further
    /// out of them than at home), from where they stood when the bend began. The rest
    /// of the `bent` set too, each bent anew: monitors round the eye meet at an angle,
    /// and as each one's edges come towards the eye they would go into each other at
    /// the seams, so they open a little. What a hand holds stays. Whether it fits; where not, nothing moves.
    fn bend_step(&mut self, anchor: Option<DisplayKey>, bent: &[Bent]) -> bool {
        let mut apart = std::mem::take(&mut self.apart);
        let eye = self.center.0;
        let fits = apart.step(
            Rule::NoWorse,
            |k, home| {
                // What a hand holds stays where the hand has it, and the bend goes no
                // deeper into it (as held, it could go as deep as it went last).
                if Some(k) == anchor || self.held_by_other(k, None).is_some() {
                    Role::Goes(*home)
                } else if bent.iter().any(|b| b.id == k) {
                    // The nearer the anchor, the sooner: seams open away from it.
                    let seen = |id| {
                        let p = self.placements.get(&id)?;
                        let to = anchor.and_then(|a| self.placements.get(&a))?;
                        Some((p.position - eye).angle_between(to.position - eye))
                    };
                    let mine = seen(k).unwrap_or(0.0);
                    let nearer = bent.iter().filter(|b| seen(b.id).is_some_and(|a| a < mine));
                    Role::Bent(1 + nearer.count() as u32)
                } else {
                    Role::Free
                }
            },
            |home, p, aspect, bend| {
                let bounds = self
                    .bounds
                    .shaped(bend.is_some())
                    .loosened_for(home, aspect, eye);
                layout::within(p, aspect, eye, self.floor, &bounds, bend)
            },
            Begin::Home,
        );
        if fits {
            for (k, _, _, p) in apart.all() {
                if let Some(at) = self.placements.get_mut(&k) {
                    *at = p;
                }
            }
        }
        self.apart = apart;
        fits
    }

    /// A row bent with the magnet on, or all together, stays glued: each of it but the
    /// anchor, nearest it first, sticks again to the neighbour it opened from as it
    /// made room (as the eye sees them, edge to edge, its size kept), where that cuts
    /// into nothing.
    fn reglue(&mut self, s: &Settings, anchor: Option<DisplayKey>, bent: &[Bent]) {
        for b in bent {
            if Some(b.id) == anchor || self.held_by_other(b.id, None).is_some() {
                continue;
            }
            if let Some(stuck) = self.stick_anyway(s, b.id, &[], None) {
                self.placements.insert(b.id, stuck.placement);
            }
        }
    }

    /// The hand let go of the bending handle: the set keeps its own angles (one bent
    /// flat with the menu's curve flat follows the menu again), and the arrangement is
    /// kept. Nothing changed, nothing is kept: each follows what it followed before.
    pub fn bend_end(&mut self) {
        let Some(b) = self.bending.take() else {
            return;
        };
        let bent = std::mem::take(&mut self.bent);
        for one in &bent {
            if !b.changed {
                match one.was {
                    Some(angle) => self.bends.insert(one.id, angle),
                    None => self.bends.remove(&one.id),
                };
            } else if one.now == 0.0 && b.menu.is_none() {
                self.bends.remove(&one.id);
            }
        }
        self.bent = bent;
        self.apart.end();
        if b.changed {
            self.rearranged |= std::mem::take(&mut self.dragged);
            self.pc_clear_due = true;
        }
        self.dragged = false;
        self.save_layout();
    }

    /// The monitor a bend is taken by, while one is on.
    pub fn bending(&self) -> Option<DisplayKey> {
        self.bending.map(|b| b.anchor)
    }

    /// Every monitor follows the menu's curve again (the menu's curve was chosen, the
    /// arrangement reset): none keeps its own angle, and what comes to cut into another
    /// is put apart once nothing is held. A bend on ends.
    pub fn clear_bends(&mut self) {
        // As each stood and was drawn, for the fit of the curve chosen (see
        // `World::fit_many`).
        self.remember_curve();
        if self.bending.take().is_some() {
            self.bent.clear();
            self.apart.end();
        }
        if self.bends.is_empty() {
            return;
        }
        self.bends.clear();
        self.recurve = true;
        self.save_layout();
    }
}

/// Of `group`, the one whose middle is seen nearest the way `toward` from `eye`.
fn nearest(
    placements: &std::collections::BTreeMap<DisplayKey, Placement>,
    group: &[DisplayKey],
    eye: Vec3,
    toward: Vec3,
) -> Option<DisplayKey> {
    group
        .iter()
        .filter_map(|k| {
            Some((
                (placements.get(k)?.position - eye).angle_between(toward),
                *k,
            ))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|(_, k)| k)
}

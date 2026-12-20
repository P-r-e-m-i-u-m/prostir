//! Letting go: what a hand's letting go of a monitor, the menu or the keyboard window
//! does, how a monitor dropped into another is put clear, and the pairs put apart
//! afterwards, also when the curve changes.
//!
//! These are methods of [`World`], whose fields are in the `world` module.

use super::super::{Owed, STEP_WORK, World, moved_along};
use super::hold::carry_along;
use crate::ids::{DisplayKey, Thing};
use crate::layout;
use crate::layout::{Begin, Placement, Role, Rule};
use crate::persist::File;
use crate::settings::Settings;
use glam::Vec3;
use log::info;
use prostir_layout::space::{self, Bend, Face, SNAPS_FLAT};
use std::collections::BTreeMap;
use std::time::Instant;

impl World {
    /// Puts apart those owed (see [`Owed`]) that both show and are in no hand, once no
    /// resize is on: the other makes room, or where it has none the one it is in the way
    /// of. Those for which neither has room.
    pub(in super::super) fn put_apart(&mut self, s: &Settings) -> Vec<DisplayKey> {
        let mut stuck = Vec::new();
        if self.cinema || self.in_resize() || self.owed.is_empty() {
            return stuck;
        }
        self.apart.end();
        let owed = std::mem::take(&mut self.owed);
        for o in owed {
            let placed = |k| self.placements.get(&k).copied();
            let (Some(mine), Some(other)) = (placed(o.mine), placed(o.other)) else {
                continue;
            };
            let here = |k| self.streams(k) && self.held_by_other(k, None).is_none();
            if !here(o.mine) || !here(o.other) {
                self.owed.push(o);
                continue;
            }
            self.look_round(s, None);
            self.apart.keep_apart(o.mine, o.other, o.depth);
            self.apart.allow(4 * STEP_WORK);
            if !self.step(o.mine, None, mine, Rule::NoneCut) {
                self.apart.allow(4 * STEP_WORK);
                if !self.step(o.other, None, other, Rule::NoneCut) {
                    stuck.push(o.other);
                }
            }
            self.apart.end();
        }
        self.save_layout();
        stuck
    }

    /// Each monitor whose curve changed and that cuts into another as drawn takes the
    /// largest bend between where it was clear and its curve now that does not: the
    /// rule of a hand's bend, which stops where the others cannot make room. Its size
    /// stays. The bend is its own from then on, so the menu says "Custom". True where
    /// one was bent less.
    pub(in super::super) fn fit_bends(
        &mut self,
        s: &Settings,
        fit: Fit,
        before: &[Before],
    ) -> bool {
        let shown: Vec<(DisplayKey, f32)> = self
            .sizes
            .iter()
            .filter_map(|&(id, w, h)| {
                let p = self.placements.get(&id)?;
                Some((id, p.width * h as f32 / w.max(1) as f32))
            })
            .collect();
        let mut fitted = false;
        // Twice: one bent less may leave room for its neighbour, passed over first.
        for _ in 0..2 {
            for &(id, _) in &shown {
                let clean = |w: &mut Self| !w.cuts_any(s, &[id]);
                fitted |= self.fit_many(s, &[id], (fit, before), &clean) == Fitted::Bent;
            }
        }
        fitted
    }

    /// Whether one of `ids` cuts into another display as drawn.
    pub(in super::super) fn cuts_any(&self, s: &Settings, ids: &[DisplayKey]) -> bool {
        let height = |k: DisplayKey, p: &Placement| {
            let (_, w, h) = self.sizes.iter().find(|m| m.0 == k)?;
            Some(p.width * *h as f32 / (*w).max(1) as f32)
        };
        ids.iter().any(|&id| {
            let Some((p, h)) = self
                .placements
                .get(&id)
                .and_then(|p| Some((p, height(id, p)?)))
            else {
                return false;
            };
            let mine = self.face(s, id, p, h);
            self.sizes.iter().any(|&(o, ..)| {
                o != id
                    && self.placements.get(&o).is_some_and(|q| {
                        height(o, q).is_some_and(|oh| space::cut(&mine, &self.face(s, o, q, oh)))
                    })
            })
        })
    }

    /// Each display as it stands and is drawn now, but those a hand holds and window
    /// panels, as [`World::curve_chosen`] keeps it (the first choice since the curves
    /// were put apart).
    pub(in super::super) fn remember_curve(&mut self) {
        if !self.before_curve.is_empty() {
            return;
        }
        let mut before = std::mem::take(&mut self.before_curve);
        for (&id, &p) in &self.placements {
            if self.is_window(id) || self.held_by_other(id, None).is_some() {
                continue;
            }
            let angle = if !self.curve_supported {
                0.0
            } else if let Some(&own) = self.bends.get(&id) {
                own
            } else {
                self.curved_for
                    .map_or(0.0, |r| Bend::Radius(r).angle(p.width))
            };
            before.push((id, p, angle));
        }
        self.before_curve = before;
    }

    /// Each of `before` that is still placed and that no hand holds back where it
    /// stood; drawn as it was too where `shapes`.
    fn put_back(&mut self, before: &[Before], shapes: bool) {
        for &(id, p, angle) in before {
            if !self.placements.contains_key(&id) || self.held_by_other(id, None).is_some() {
                continue;
            }
            self.placements.insert(id, p);
            if shapes {
                self.bends.insert(id, angle);
            }
        }
    }

    /// The fit of [`World::fit_many`] for the PC screens' monitors `ids` had nothing to
    /// start from once the others made room: done again from the layout as it stood
    /// when the curve was chosen (the bends as they were before the change settled).
    /// Where that has no room either, everything is put back as it stood and was drawn
    /// then (each keeping that shape as its own, so the menu says "Custom"); and only a
    /// monitor that then hides a PC screen that shows gets smaller, as far as it takes
    /// (see [`World::smaller_for_pc`]). True where anything changed.
    pub(in super::super) fn curve_fallback(
        &mut self,
        s: &Settings,
        from: &CurveFrom,
        ids: &[DisplayKey],
        room: &dyn Fn(&mut Self) -> bool,
    ) -> bool {
        if from.before.is_empty() {
            return false;
        }
        let after: Vec<Before> = self.placements.iter().map(|(k, p)| (*k, *p, 0.0)).collect();
        let after_bends = std::mem::replace(&mut self.bends, from.bends.clone());
        self.put_back(&from.before, false);
        self.fit_bends(s, from.fit, &from.before);
        let all: Vec<DisplayKey> = self.sizes.iter().map(|m| m.0).collect();
        let fits = match self.fit_many(s, ids, (from.fit, &from.before), room) {
            Fitted::Bent => true,
            // Nothing to bend: done only where there is room as it stands.
            Fitted::Nothing => room(self),
            Fitted::NoStart => false,
        };
        if fits && !self.cuts_any(s, &all) {
            return true;
        }
        // As it all stood before the change.
        self.bends.clone_from(&from.bends);
        self.put_back(&from.before, true);
        if self.cuts_any(s, &all) {
            // Not clean even so (displays came or went): left as the others made it.
            self.put_back(&after, false);
            self.bends = after_bends;
            return false;
        }
        let hiding = self.hiding_pc_screens(s);
        if !hiding.is_empty() {
            self.smaller_for_pc(s, &hiding);
        }
        true
    }

    /// Each pair (a PC screen that shows, a monitor in front of it) the monitor hides
    /// some of from the eye as they stand and are drawn now, and how deep.
    pub(in super::super) fn hiding_pc_screens(
        &self,
        s: &Settings,
    ) -> Vec<layout::Allowed<DisplayKey>> {
        let eye = self.center.0;
        let screens: Vec<DisplayKey> = self.physical_shown().iter().map(|p| p.0).collect();
        let drawn = |k: DisplayKey| {
            let p = self.placements.get(&k)?;
            let h = self.height_of(k);
            Some((Face::shown(*p, h, self.curve_of(k, s)).at, h))
        };
        let mut out = Vec::new();
        for &pc in screens.iter().filter(|k| self.streams(**k)) {
            let Some(theirs) = drawn(pc) else { continue };
            for &(m, ..) in &self.sizes {
                if screens.contains(&m) || self.is_window(m) {
                    continue;
                }
                let Some(mine) = drawn(m) else { continue };
                // Seen depth does not say which is nearer: one behind the screen hides
                // nothing of it, so it is not made smaller for it.
                let side = |at: Vec3| (at - theirs.0.position).dot(theirs.0.normal());
                if side(mine.0.position) * side(eye) <= 0.0 {
                    continue;
                }
                let depth = layout::seen_depth((&theirs.0, theirs.1), (&mine.0, mine.1), eye);
                if depth > layout::SEEN_SLACK {
                    out.push((pc, m, depth, depth));
                }
            }
        }
        out
    }

    /// Monitors `ids`, where their curves changed as `fit` says and `clean` does not
    /// hold, bent together the same share of the way from where they were clear to
    /// their curves now, the largest for which it holds (see [`World::fit_bends`]).
    pub(in super::super) fn fit_many(
        &mut self,
        s: &Settings,
        ids: &[DisplayKey],
        (fit, before): (Fit, &[Before]),
        clean: &dyn Fn(&mut Self) -> bool,
    ) -> Fitted {
        if !self.curve_supported || self.cinema {
            return Fitted::Nothing;
        }
        // Each: its own bend before, where it was clear, its curve now.
        let mut ways: Vec<(DisplayKey, Option<f32>, f32, f32)> = Vec::new();
        for &id in ids {
            if self.is_window(id) || !self.streams(id) || ways.iter().any(|w| w.0 == id) {
                continue;
            }
            let Some(width) = self.placements.get(&id).map(|p| p.width) else {
                continue;
            };
            let own = self.bends.get(&id).copied();
            let now = self.curve_of(id, s).map_or(0.0, |b| b.angle(width));
            let was_drawn = before.iter().find(|b| b.0 == id).map(|b| b.2);
            let from = match (fit, was_drawn) {
                // As it was drawn when the curve was chosen, its own angle too.
                (Fit::Menu(_), Some(angle)) => angle,
                // Bent by hand and not chosen over: the menu did not change it.
                (Fit::Menu(_), None) if own.is_some() => continue,
                (Fit::Menu(was), None) => was.map_or(0.0, |r| Bend::Radius(r).angle(width)),
                (Fit::Flat, _) => 0.0,
            };
            if (now - from).abs() > 1e-6 {
                ways.push((id, own, from, now));
            }
        }
        if ways.is_empty() {
            return Fitted::Nothing;
        }
        let at = |t: f32, from: f32, now: f32| {
            let angle = from + (now - from) * t;
            // Less than flat is flat, as a hand's bend snaps (and the files say).
            if angle < SNAPS_FLAT { 0.0 } else { angle }
        };
        let holds = |w: &mut Self, t: f32| {
            for &(id, _, from, now) in &ways {
                w.bends.insert(id, at(t, from, now));
            }
            let held = clean(w);
            for &(id, own, ..) in &ways {
                match own {
                    Some(a) => w.bends.insert(id, a),
                    None => w.bends.remove(&id),
                };
            }
            held
        };
        if clean(self) {
            return Fitted::Nothing;
        }
        if !holds(self, 0.0) {
            return Fitted::NoStart;
        }
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        for _ in 0..12 {
            let mid = (lo + hi) / 2.0;
            if holds(self, mid) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        for &(id, _, from, now) in &ways {
            let angle = at(lo, from, now);
            info!(
                "no room for {id:?} bent {:.1} degrees: {:.1}",
                now.to_degrees(),
                angle.to_degrees()
            );
            self.bends.insert(id, angle);
        }
        Fitted::Bent
    }

    /// The curve was turned on or off, the cylinder it is drawn on changed, or monitors
    /// were bent other than by a hand (the menu, a profile, a preset): a curved
    /// monitor's edges come in and towards the eye, and may now go into one that stood
    /// clear of them, and a flat one's into what its curve missed. Or displays came,
    /// curved, that may have been laid out flat (or before this was checked). Each pair
    /// of the monitors and the PC's own
    /// displays that cuts into each other as drawn is put apart once, as after a resize
    /// (see [`World::put_apart`]): the narrower one (of two as wide, the later) makes
    /// room, as little as it takes, no deeper into anything as seen than it was. Window
    /// panels are not among them, as they are not in a resize: flat, they float nearer
    /// than the monitors.
    pub(in super::super) fn apart_as_curved(&mut self, s: &Settings) {
        let eye = self.center.0;
        let shown: Vec<(DisplayKey, Placement, f32)> = self
            .sizes
            .iter()
            .filter_map(|&(id, w, h)| {
                let p = *self.placements.get(&id)?;
                Some((id, p, p.width * h as f32 / w.max(1) as f32))
            })
            .collect();
        let mut owed = Vec::new();
        for (i, a) in shown.iter().enumerate() {
            for b in &shown[i + 1..] {
                if !space::cut(&self.face(s, a.0, &a.1, a.2), &self.face(s, b.0, &b.1, b.2)) {
                    continue;
                }
                let (mine, other) = if b.1.width > a.1.width {
                    (b.0, a.0)
                } else {
                    (a.0, b.0)
                };
                let depth = layout::seen_depth((&a.1, a.2), (&b.1, b.2), eye).max(0.0);
                owed.push(Owed { mine, other, depth });
            }
        }
        if owed.is_empty() {
            return;
        }
        info!(
            "curve {:?}, {} bent by hand: {} pairs cut into each other, put apart",
            self.menu_radius(s),
            self.bends.len(),
            owed.len()
        );
        self.owed.extend(owed);
        self.put_apart(s);
        self.pc_clear_due = true;
    }

    /// Hand `hand` let go of what it held (nothing happens when it holds nothing). A
    /// monitor put somewhere new stays there until the head comes back near where it
    /// was (the menu and the keyboard do not count); let go next to another monitor, it
    /// sticks to it, edge to edge (true then), and the desktop's arrangement follows
    /// what the eyes see. Resizing ends too. In cinema nothing is kept. The group it
    /// carries sticks with it, one piece.
    pub fn let_go(&mut self, hand: usize, s: &Settings, now: Instant) -> bool {
        let Some(thing) = self.held(hand) else {
            return false;
        };
        let resized = self.resizes_in(hand);
        if self.apart.on() {
            // What the other hand resizes goes by where this one stood last.
            self.look_round(s, None);
        }
        self.grabs[hand].held = None;
        self.follow_hold = s.follow
            && thing
                .display()
                .is_some_and(|id| self.placements.contains_key(&id));
        self.resizing = None;
        let mut stuck = false;
        match thing {
            Thing::Keyboard => {
                if self.keyboard.is_some() {
                    self.saves.mark(File::Keyboard);
                }
            }
            Thing::Menu if !self.cinema => self.save_layout(),
            Thing::Display(id) if !self.cinema => {
                let mut moved = std::mem::take(&mut self.dragged);
                let stick = self.stick_with(s, id, Some(hand));
                if resized && self.makes_room(s, id) {
                    moved = true;
                    stuck = self.release(s, id, hand, stick.map(|st| st.placement));
                } else if let Some(st) = stick {
                    // Stuck where it stood already (taken and let go): no change.
                    let was = self.placements.insert(id, st.placement);
                    moved |= was.is_none_or(|w| {
                        w.position.distance(st.placement.position) > 1e-4
                            || w.rotation.angle_between(st.placement.rotation) > 1e-4
                            || (w.width - st.placement.width).abs() > 1e-4
                    });
                    if let Some(was) = was {
                        let group = &self.grabs[hand].group;
                        carry_along(
                            &mut self.placements,
                            |other| group.contains(&other),
                            &was,
                            &st.placement,
                        );
                    }
                    stuck = true;
                }
                if !resized
                    && !self.carries_all(s, id)
                    && !self.in_resize()
                    && let Some((taken, _)) = self.grabs[hand].taken
                {
                    moved |= self.clear_dropped(s, id, hand, &taken);
                }
                self.grabs[hand].clear();
                self.end_resize(s);
                if self.physical().iter().any(|p| p.0 == id) {
                    // The person put the group there: it stays, and what it is seen
                    // into may stay so (no deeper) until it is moved again.
                    self.pc_clear_due = false;
                    self.pc_base = self.pc_depths_now(s);
                    self.pc_by_hand = true;
                } else {
                    self.pc_clear_due = true;
                }
                self.rearranged |= moved;
                self.save_layout();
                self.send_layout(now);
            }
            Thing::Menu
            | Thing::Display(_)
            | Thing::MenuButton
            | Thing::Wrist
            | Thing::Attach(_)
            | Thing::Adding { .. } => {}
        }
        self.free_hand(hand);
        stuck
    }

    /// Hand `slot` let go of what it held: what it carried along, where it took it, and
    /// how it resized and carried it on go with it.
    pub(in super::super) fn free_hand(&mut self, slot: usize) {
        self.grabs[slot].clear();
        if !self.holding() {
            // The cuts first looked at in the hold are of the hold that ended.
            self.unbent_first.clear();
        }
    }

    /// Monitor `id`, let go by hand `slot` (taken at `taken`) with the group it carries,
    /// where one of them cuts into a display not of it that it did not cut into there,
    /// the magnet having nowhere for it: monitors never cut into each other. Alone, it
    /// is pushed just clear of what it is in, the others staying where they are; else
    /// it goes back where it was taken, with its group, where nothing is in the way
    /// there; else the others make room for it, as for one resized. Whether it moved;
    /// where none of that can be, it stays cut (said in the log).
    fn clear_dropped(
        &mut self,
        s: &Settings,
        id: DisplayKey,
        slot: usize,
        taken: &Placement,
    ) -> bool {
        let Some(now) = self.placements.get(&id).copied() else {
            return false;
        };
        let group = self.grabs[slot].group.clone();
        // Where one of it stands, and how high, with `id` at `at`.
        let member = |w: &Self, m: DisplayKey, at: &Placement| {
            let p = if m == id {
                *at
            } else {
                let scale = at.width / now.width.max(1e-3);
                moved_along(w.placements.get(&m)?, &now, at, scale)
            };
            Some((p, p.width * w.aspect_of(m)))
        };
        // Whether, with `id` at `at`, one of it cuts into a display not of it (with
        // `new`, one it did not cut into where taken).
        let cutting = |w: &Self, at: &Placement, new: bool| {
            w.sizes.iter().any(|&(other, pw, ph)| {
                let Some(q) = w.placements.get(&other) else {
                    return false;
                };
                if other == id || group.contains(&other) {
                    return false;
                }
                let qh = q.width * ph as f32 / pw.max(1) as f32;
                std::iter::once(id).chain(group.iter().copied()).any(|m| {
                    let (Some((p, h)), Some((t, th))) = (member(w, m, at), member(w, m, taken))
                    else {
                        return false;
                    };
                    let cut = |a: &Placement, ah: f32| {
                        space::cut(&w.face(s, m, a, ah), &w.face(s, other, q, qh))
                    };
                    cut(&p, h) && !(new && cut(&t, th))
                })
            })
        };
        if !cutting(self, &now, true) {
            return false;
        }
        self.apart.end();
        if group.is_empty() && self.pushed_clear(s, id) {
            return true;
        }
        if !cutting(self, taken, false) {
            for m in &group {
                if let Some((p, _)) = member(self, *m, taken) {
                    self.placements.insert(*m, p);
                }
            }
            self.placements.insert(id, *taken);
            return true;
        }
        self.look_round(s, Some(slot));
        self.apart.allow(4 * STEP_WORK);
        let room = self.step(id, Some(slot), now, Rule::NoneCut);
        self.apart.end();
        if !room {
            log::warn!("{id:?} let go cutting into another, with no room to put it apart");
        }
        room
    }

    /// Monitor `id` pushed just clear of what it cuts into, the others staying where
    /// they are (see [`World::clear_dropped`]). Whether it could be.
    fn pushed_clear(&mut self, s: &Settings, id: DisplayKey) -> bool {
        self.look_round(s, None);
        self.apart.allow(4 * STEP_WORK);
        let mut apart = std::mem::take(&mut self.apart);
        let eye = self.center.0;
        let clear = apart.step(
            Rule::NoneCut,
            |k, home| {
                if k == id {
                    Role::Free
                } else {
                    Role::Goes(*home)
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
        if clear {
            for (k, _, _, p) in apart.all() {
                if let Some(at) = self.placements.get_mut(&k) {
                    *at = p;
                }
            }
        }
        apart.end();
        self.apart = apart;
        clear
    }

    /// Every monitor the hands hold is let go (see [`World::let_go`]): the hands then
    /// hold none, as when locked.
    pub fn let_go_monitors(&mut self, s: &Settings, now: Instant) {
        for hand in 0..self.grabs.len() {
            if self.held(hand).is_some_and(|t| t.display().is_some()) {
                self.let_go(hand, s, now);
            }
        }
    }

    /// The hands are not the app's any more (the system menu over it): what they held
    /// is let go, and the arrangement is kept.
    pub fn cancel_holds(&mut self, s: &Settings) {
        // Saved only if something was held: nothing moved otherwise.
        let held = self.holding() || self.resizing.is_some();
        if self.apart.on() {
            self.look_round(s, None);
        }
        // Both hands let go at once: neither's is in the other's way for good. One
        // carried as any monitor (also on after a resize) is put clear of what it was
        // carried into, as when a hand lets go of it.
        let things = self.grabs.each_mut().map(|g| g.held.take());
        for (slot, thing) in things.into_iter().enumerate() {
            let Some(Thing::Display(id)) = thing else {
                continue;
            };
            if self.resizes_in(slot) {
                if self.makes_room(s, id) {
                    self.release(s, id, slot, None);
                }
            } else if !self.carries_all(s, id)
                && !self.in_resize()
                && let Some((taken, _)) = self.grabs[slot].taken
            {
                self.clear_dropped(s, id, slot, &taken);
            }
        }
        self.drop_holds();
        self.resizing = None;
        self.end_resize(s);
        if held {
            self.save_layout();
        }
    }
}

/// Where [`World::fit_bends`] takes a monitor to have stood clear.
#[derive(Debug, Clone, Copy)]
pub(in super::super) enum Fit {
    /// The menu's curve changed from this radius (none: flat): those that follow it
    /// were clear drawn on it; those bent by hand did not change.
    Menu(Option<f32>),
    /// Laid out or loaded by their arcs: each was clear flat.
    Flat,
}

/// A display as it stood when another curve was chosen in the menu: where, and the
/// angle it was drawn round (its own, or the menu's then; 0 flat).
pub(in super::super) type Before = (DisplayKey, Placement, f32);

/// A change of the curves whose PC screens are still to be cleared (see
/// `World::clear_pc_group`): how the monitors were clear, each display as it stood
/// when the curve was chosen, and the bends before the change was settled.
#[derive(Debug, Clone)]
pub(in super::super) struct CurveFrom {
    pub fit: Fit,
    pub before: Vec<Before>,
    pub bends: BTreeMap<DisplayKey, f32>,
}

/// What [`World::fit_many`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Fitted {
    /// Nothing to do: clean as they are, or their curves did not change.
    Nothing,
    /// Bent less.
    Bent,
    /// Not clean even where they were: no shape to start from.
    NoStart,
}

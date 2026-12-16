//! Where the handles of a monitor, or of a set of monitors that moves as one, stand: a
//! bar under the middle of the bottom carries it, the four corners resize it, a bar
//! beside the right edge at half height bends it. Pure geometry: how the handles look,
//! how near a ray must pass to take one and what a hand does with it are
//! `interaction`'s.
//!
//! Each stands just outside the picture, never over it, so a pinch on the picture is
//! always a click. Their offsets grow with the distance from the eye, so they look as
//! large near and far.

use glam::{DVec3, Vec2, Vec3};
use prostir_layout::m;
use prostir_layout::space::{Bend, Frame, azimuth, elevation};

use super::Placement;
use super::hit::image_frame;

/// How far below the bottom edge the carrying bar stands, times [`Outline::scale`].
const BAR_BELOW: f32 = 0.045;
/// How far out of a corner, sideways and up or down, its handle stands, likewise.
const CORNER_OUT: f32 = 0.03;
/// How far right of the right edge the bending bar stands, likewise.
const BEND_OUT: f32 = 0.04;
/// The nearest and furthest the handles are sized for (metres from the eye): nearer
/// they would be tiny, further huge.
const SCALE: (f32, f32) = (0.4, 4.0);

/// A corner's handle: where it stands and the two ways out of the picture there,
/// sideways along the surface and up or down along it (unit lengths).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    pub at: Vec3,
    pub across: Vec3,
    pub up: Vec3,
}

/// Where the handles stand (see the module).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outline {
    /// How far from the eye the handles are (metres, within [`SCALE`]): their sizes go
    /// with it.
    pub scale: f32,
    /// The middle of the carrying bar, and the way along it, left to right.
    pub bar: Vec3,
    pub along: Vec3,
    /// How wide the picture (or the box of the set) is there, metres: the bar's length
    /// goes with it.
    pub width: f32,
    /// The corners: bottom left, bottom right, top left, top right.
    pub corners: [Corner; 4],
    /// The middle of the bending bar, and up along it.
    pub bend: Vec3,
    pub up: Vec3,
}

/// The handles of one monitor placed at `p` (`height` high, curved as `bend` says), seen
/// from `eye`: each just outside its picture, along its surface.
pub fn outline(p: &Placement, height: f32, bend: Option<Bend>, eye: Vec3) -> Outline {
    let scale = eye.distance(p.position).clamp(SCALE.0, SCALE.1);
    let up = p.rotation * Vec3::Y;
    let at = |u: f32, v: f32| image_frame(p, height, bend, Vec2::new(u, v));
    // Along the surface at the left and right edges, outwards; at the middle, rightwards.
    let side = |u: f32, v: f32| at(u, v).1 * Vec3::X;
    let corner = |u: f32, v: f32| {
        let (point, turn) = at(u, v);
        let across = turn * Vec3::X * if u < 0.5 { -1.0 } else { 1.0 };
        let up = up * if v < 0.5 { 1.0 } else { -1.0 };
        Corner {
            at: point + (across + up) * (CORNER_OUT * scale),
            across,
            up,
        }
    };
    let bottom = at(0.5, 1.0).0;
    let right = at(1.0, 0.5).0;
    Outline {
        scale,
        bar: bottom - up * (BAR_BELOW * scale),
        along: side(0.5, 1.0),
        width: p.width,
        corners: [
            corner(0.0, 1.0),
            corner(1.0, 1.0),
            corner(0.0, 0.0),
            corner(1.0, 0.0),
        ],
        bend: right + side(1.0, 0.5) * (BEND_OUT * scale),
        up,
    }
}

/// The handles of a set of monitors moved as one, round the box of `points` (those of
/// their pictures that reach furthest, as seen from the eye) in the arrangement's
/// `frame`: from the leftmost to the rightmost as seen round the eye, from the lowest to
/// the highest, on the sphere `distance` from the eye. A set round the eye further than
/// the eye sees has its corners where the head turns to. None without points.
pub fn outline_of_set(
    frame: &Frame,
    points: impl Iterator<Item = Vec3>,
    distance: f32,
) -> Option<Outline> {
    let mut any = false;
    let (mut left, mut right) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in points {
        let local = frame.to_local(p).as_dvec3();
        // Round straight ahead in the frame, which faces the arrangement: a set round
        // the eye has its seam behind it.
        let (az, el) = (azimuth(local), elevation(local));
        any = true;
        (left, right) = (left.min(az), right.max(az));
        (low, high) = (low.min(el), high.max(el));
    }
    if !any {
        return None;
    }
    let distance = distance.max(SCALE.0);
    let scale = distance.min(SCALE.1);
    // The handles' offsets as angles on that sphere.
    let out = |by: f32| f64::from(by * scale / distance);
    let point = |az: f64, el: f64| {
        let (sa, ca, se, ce) = (m::sin(az), m::cos(az), m::sin(el), m::cos(el));
        let dir = DVec3::new(ce * sa, se, -ce * ca).as_vec3();
        frame.to_world(dir * distance)
    };
    // Rightwards and up along the sphere there, in the room.
    let rightwards = |az: f64| frame.turn * DVec3::new(m::cos(az), 0.0, m::sin(az)).as_vec3();
    let upwards = |az: f64, el: f64| {
        let (sa, ca, se, ce) = (m::sin(az), m::cos(az), m::sin(el), m::cos(el));
        frame.turn * DVec3::new(-se * sa, ce, se * ca).as_vec3()
    };
    let (middle, half_up) = ((left + right) / 2.0, (low + high) / 2.0);
    let corner = |az: f64, el: f64, sideways: f64, vertical: f64| {
        let c = out(CORNER_OUT);
        let (az, el) = (az + sideways * c, el + vertical * c);
        Corner {
            at: point(az, el),
            across: rightwards(az) * sideways as f32,
            up: upwards(az, el) * vertical as f32,
        }
    };
    let bend_at = right + out(BEND_OUT);
    Some(Outline {
        scale,
        bar: point(middle, low - out(BAR_BELOW)),
        along: rightwards(middle),
        width: ((right - left) * f64::from(distance)) as f32,
        corners: [
            corner(left, low, -1.0, -1.0),
            corner(right, low, 1.0, -1.0),
            corner(left, high, -1.0, 1.0),
            corner(right, high, 1.0, 1.0),
        ],
        bend: point(bend_at, half_up),
        up: upwards(bend_at, half_up),
    })
}

/// The points of a picture placed at `p` (`height` high, curved as `bend` says) that
/// reach furthest as seen from anywhere in front of it: its corners and the middles of
/// its top and bottom edges (on a curve the middles stand further from the eye than
/// the corners, so they may be seen lower or higher).
pub fn reaching_points(p: &Placement, height: f32, bend: Option<Bend>) -> [Vec3; 6] {
    let at = |u: f32, v: f32| image_frame(p, height, bend, Vec2::new(u, v)).0;
    [
        at(0.0, 0.0),
        at(1.0, 0.0),
        at(0.0, 1.0),
        at(1.0, 1.0),
        at(0.5, 0.0),
        at(0.5, 1.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::super::{Ray, frame, hit_surface};
    use super::*;
    use glam::Quat;
    use prostir_layout::space::{MOST_ARC, unwrap};

    const HEIGHT: f32 = 0.45;

    fn ahead() -> Placement {
        Placement {
            position: Vec3::new(0.0, 0.0, -1.0),
            rotation: Quat::IDENTITY,
            width: 0.8,
        }
    }

    /// Whether a ray from the eye through `point` meets the picture.
    fn over_picture(p: &Placement, bend: Option<Bend>, point: Vec3) -> bool {
        let ray = Ray {
            origin: Vec3::ZERO,
            dir: point.normalize(),
        };
        hit_surface(ray, p, HEIGHT, bend).is_some()
    }

    /// The bar under the middle of the bottom edge, the four corners just outside the
    /// picture's, the bending bar right of the right edge at half height: flat, curved
    /// a little and as far as a monitor curves, none seen over the picture.
    #[test]
    fn handles_stand_outside_the_picture() {
        let p = ahead();
        for bend in [None, Some(Bend::Radius(1.1)), Some(Bend::Angle(MOST_ARC))] {
            let o = outline(&p, HEIGHT, bend, Vec3::ZERO);
            let (left, _) = image_frame(&p, HEIGHT, bend, Vec2::new(0.0, 0.5));
            let (right, _) = image_frame(&p, HEIGHT, bend, Vec2::new(1.0, 0.5));
            assert!(o.bar.x.abs() < 1e-4, "{bend:?} {:?}", o.bar);
            assert!(o.bar.y < -HEIGHT / 2.0 - 0.03, "{bend:?} {:?}", o.bar);
            assert!(o.along.x > 0.99, "{bend:?}");
            let [bl, br, tl, tr] = o.corners;
            for (c, x, y) in [
                (bl, -1.0, -1.0),
                (br, 1.0, -1.0),
                (tl, -1.0, 1.0),
                (tr, 1.0, 1.0),
            ] {
                assert!(c.at.y * y > HEIGHT / 2.0, "{bend:?} {c:?}");
                let edge = if x < 0.0 { left } else { right };
                assert!((c.at.x - edge.x) * x > 0.0, "{bend:?} {c:?}");
                assert!(c.across.x * x > 0.0 && c.up.y * y > 0.99, "{bend:?} {c:?}");
            }
            assert!(
                o.bend.x > right.x && o.bend.distance(right) > 0.03 && o.bend.y.abs() < 1e-4,
                "{bend:?}"
            );
            assert!(o.up.y > 0.99);
            for point in [o.bar, o.bend, bl.at, br.at, tl.at, tr.at] {
                assert!(!over_picture(&p, bend, point), "{bend:?} {point}");
            }
            // The picture's own bottom edge is no handle: the bar is clear of it.
            let edge = image_frame(&p, HEIGHT, bend, Vec2::new(0.5, 1.0)).0;
            assert!(edge.distance(o.bar) > 0.04, "{bend:?}");
        }
    }

    /// Further away, the handles stand further out, so they look as far out.
    #[test]
    fn handles_go_with_the_distance() {
        let near = outline(&ahead(), HEIGHT, None, Vec3::ZERO);
        let far = Placement {
            position: Vec3::new(0.0, 0.0, -2.0),
            width: 1.6,
            ..ahead()
        };
        let far = outline(&far, 2.0 * HEIGHT, None, Vec3::ZERO);
        assert!((far.scale - 2.0 * near.scale).abs() < 1e-5);
        assert!(
            (far.bar.y - 2.0 * near.bar.y).abs() < 1e-4,
            "{:?} {:?}",
            near.bar,
            far.bar
        );
    }

    /// Monitors laid out round the eye as a preset lays them: the box of the set, and
    /// every picture seen within its corners, the bar below and the bending bar right
    /// of all of them.
    fn set_holds_all(frame: &Frame, monitors: &[Placement]) {
        let height = |p: &Placement| p.width * 9.0 / 16.0;
        let points = monitors
            .iter()
            .flat_map(|p| reaching_points(p, height(p), None));
        let o = outline_of_set(frame, points, 1.1).expect("a set");
        let seen = |p: Vec3| {
            let l = frame.to_local(p).as_dvec3();
            (azimuth(l), elevation(l))
        };
        let around = seen(monitors[0].position).0;
        let az = |p: Vec3| unwrap(seen(p).0, around);
        let [bl, br, tl, tr] = o.corners;
        for p in monitors {
            for q in reaching_points(p, height(p), None) {
                let (a, e) = (az(q), seen(q).1);
                assert!(a > az(bl.at) && a < az(br.at), "{q} {o:?}");
                assert!(a > az(tl.at) && a < az(tr.at), "{q} {o:?}");
                assert!(e > seen(bl.at).1 && e < seen(tl.at).1, "{q} {o:?}");
                assert!(e > seen(br.at).1 && e < seen(tr.at).1, "{q} {o:?}");
                assert!(e > seen(o.bar).1, "{q} {o:?}");
                assert!(a < az(o.bend), "{q} {o:?}");
            }
        }
        assert!((o.bar.distance(frame.eye) - 1.1).abs() < 1e-4);
        // Out of the box: the left corners' handles to the left, the bottom ones down.
        let out = |c: &Corner, by: Vec3| {
            (
                az(c.at + by * 0.01) - az(c.at),
                seen(c.at + c.up * 0.01).1 - seen(c.at).1,
            )
        };
        for (c, x, y) in [
            (bl, -1.0, -1.0),
            (br, 1.0, -1.0),
            (tl, -1.0, 1.0),
            (tr, 1.0, 1.0),
        ] {
            let (sideways, up) = out(&c, c.across);
            assert!(sideways * x > 0.0 && up * y > 0.0, "{c:?}");
        }
    }

    /// Three monitors round the eye at `frame`, 40 degrees apart, the middle one a row
    /// over the others' too.
    fn round(frame: &Frame) -> Vec<Placement> {
        let at = |az: f32, el: f32| {
            let dir = Vec3::new(
                m::sin(az) * m::cos(el),
                m::sin(el),
                -m::cos(az) * m::cos(el),
            );
            let local = dir * 1.1;
            frame.place(Placement {
                position: local,
                rotation: prostir_layout::space::facing(local, Vec3::ZERO),
                width: 0.7,
            })
        };
        let deg = |d: f32| d.to_radians();
        vec![
            at(deg(-40.0), 0.0),
            at(0.0, 0.0),
            at(deg(40.0), 0.0),
            at(0.0, deg(22.0)),
        ]
    }

    /// The box of "All together" holds every monitor in "Around me", on a wall, and
    /// "Around me" tilted by the home tilt (lying down, 70 degrees): the same in the
    /// arrangement's frame.
    #[test]
    fn the_set_box_holds_every_monitor() {
        let eye = Vec3::new(0.2, 1.2, 0.1);
        let around = frame((eye, 0.3), 0.0);
        set_holds_all(&around, &round(&around));
        // A wall: flat in a plane ahead.
        let wall: Vec<Placement> = [-0.75f32, 0.0, 0.75]
            .into_iter()
            .map(|x| {
                around.place(Placement {
                    position: Vec3::new(x, 0.0, -1.2),
                    rotation: Quat::IDENTITY,
                    width: 0.7,
                })
            })
            .collect();
        set_holds_all(&around, &wall);
        // The tilt the gaze gives lying down (design/eye-and-pose.md, "Home").
        let lying = frame((eye, 0.3), 70f32.to_radians());
        set_holds_all(&lying, &round(&lying));
    }

    /// A set round the eye further than half a turn keeps its box in one piece: no seam
    /// behind the eye.
    #[test]
    fn a_set_round_the_eye_has_no_seam() {
        let f = frame((Vec3::ZERO, 0.0), 0.0);
        let deg = |d: f64| d.to_radians();
        let points = [-110.0, -50.0, 0.0, 50.0, 110.0]
            .into_iter()
            .map(|a: f64| DVec3::new(m::sin(deg(a)), 0.0, -m::cos(deg(a))).as_vec3());
        let o = outline_of_set(&f, points, 1.0).expect("a set");
        assert!((o.width - deg(220.0) as f32).abs() < 1e-3, "{}", o.width);
        // The bar under the middle, ahead.
        assert!(o.bar.z < -0.9 && o.bar.x.abs() < 1e-4, "{:?}", o.bar);
        assert!(outline_of_set(&f, std::iter::empty(), 1.0).is_none());
    }
}

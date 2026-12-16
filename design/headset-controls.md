# Monitor controls in the headset

Status: design agreed, code in the branches `b2-curve`, `b2-menu`, `b2-handles`; the look of the handles in a separate note with a prototype.

## Decided

### Model
- A monitor is taken only by its handles: the bar under it moves it, the four corners resize it from the centre, the handle on the right bends it. A pinch or trigger on the picture is always a click. This holds in all builds. Other ways to take it (a fist, a middle-finger pinch with a hold, a hold, two hands on the picture) and the switch for the old controls are removed; the middle-finger pinch stays as a right click and scrolling.
- The handles act on the set that "Drag" moves (`Settings.drag`): `One` one monitor, `Row` the anchor's row, `All` the whole arrangement with one set of handles (the arrangement box: the bar under the middle of the bottom, corners at the corners, bend on the right; the anchor is the one nearest the centre). The anchor's handles act on the whole row (the row is highlighted), the handles of another monitor only on it. In `Locked` and cinema there are no handles.
- Detached windows: the same bar and corners, no bend; a pinch on the content is a click.
- Each monitor has its own bend: arc angle up to 120°, `World.bends: BTreeMap<DisplayKey, f32>` (radians; kept for a display away for now, as its place is); without an entry the monitor follows the menu (`Settings.curve`: Flat, Gentle, Strong). The "Curve" menu: "Flat", "Gentle", "Strong" and the segment "Custom" (selected and not pressable when at least one monitor is bent with a handle); pressing the selected segment also works. A new monitor follows the menu.
- The bend follows the hand's movement relative to where it was grabbed, equally in both directions: from 120° to flat ≈ 18 cm; less than 4° snaps to flat with a short controller haptic (an angle under 4° read from `layout.txt` or `profiles.txt` is flat too, not a cylinder a thousand times the monitor's width); releasing and grabbing again continues. The number of degrees is not shown near the bend. A monitor bent flat on a curved menu keeps an entry of 0: without it, it would follow the menu and curve again. Taking the handle writes nothing until the angle changes, so "Custom" does not appear for a hold that changed nothing. `World::bend_start` gives the anchor's curvature and the most it can take (120° for its width), so the handle's travel ends there with no dead stretch.
- Neighbours make room through the same `apart`; where they cannot, the bend stops at the largest clean one; monitors never intersect. The bend keeps the arc length (`space-and-clarity.md`). In a set the anchor stays, and the rest of the set make room too: monitors round the eye meet at an angle, and their edges coming toward the eye would cut into each other at the seams, so the seams open a little, away from the anchor. What the other hand holds stays where it is. A row bent with the magnet on, or the whole arrangement, is glued again after each step of the bend: each member sticks back to its neighbour, nearest the anchor first. The magnet, glued rows, the PC's displays and the room's bounds (`layout::within`, the arc bound of 120°) measure a curved monitor by its drawn chord (`Face::shown(..).at`), not its flat placement; the presets and "Line up" still lay monitors out by their arcs. A curve chosen in the menu follows the same rule as a hand's bend (owner, 2026-12-16): the neighbours make room; a monitor (or the PC's displays) left without room gets the largest bend between its old shape and the new one that cuts nothing and leaves the PC's displays room, its size unchanged, and keeps it as its own bend, so the menu shows "Custom". After a preset or "Line up", which lay out by arcs, the same holds from flat (`World::fit_bends`, `World::fit_many`). The PC's displays are cleared of the monitors by their drawn chords too. If the fit has no clean shape to start from once the neighbours moved, it starts from the layout as it stood before the curve was chosen. Only where even that flat shape of a monitor hides a PC screen that shows (no reduced bend can clear it) does the monitor get smaller, to the largest size that fits, by the same path as a hand's resize (`World::smaller_for_pc`, owner, 2026-12-16). "Custom" in the menu counts only a bent monitor that shows (`World::has_own_bends`).

### Mouse hand
- The "Mouse hand" setting: Left, Right, Both (Both by default). The other hand does not move the mouse and does not click on monitors, but takes handles, menus, the keyboard window; its ray over monitors is pale and short. The same for controllers.
- "Both" means an active hand with switching by click: one hand controls the mouse at a time; the ray of the other is pale. To hand the mouse over, click with the other hand (a pinch or trigger); this first click only switches the hand and does not reach the PC. Finger touch on the monitor and the handles works with both hands.
- A hand is resting when the palm faces down: no ray, no mouse, anywhere (above the keyboard, the mouse, the desk). Such a hand neither shows nor takes handles; finger touch works. A hand controls the mouse only when the palm is edge-on. The sign of resting: usually nothing; when a resting hand makes a pinch or trigger, a pale circle appears near the fingers for a moment. A tip in the tutorial (`tutorial.md`).

### Handles
- The corner of an "Auto" monitor changes the size in the headset, the text stays, with more or less content; on a fixed one the corner = magnification. During the move, near the handle there is a label with the upcoming resolution (for a fixed one, the magnification percentage) and ticks at the grid steps.
- States: rest (barely visible, only near the gaze or the ray) → hovered (a controller haptic once per entry) → holding → applying (a thin strip along the frame while the PC changes the mode; the handles of this monitor cannot be taken) → limit (90° flat, 120° arc, decoder limit, a neighbour with no room; the handle changes tone, one haptic).
- Start threshold: a press does not move anything until the hand has moved 2 cm or the ray has turned 3°; after that, with no jump. The numbers are in `Feel`.
- Zones between neighbours: a corner and the bend handle take up to half of the gap and do not lie over another picture; in a gap of up to 2 cm they extend onto their own edge. A forbidden strip of 0.5 cm between the corner's target and the picture, so that the corner does not take the "close" click in a window's corner. A release after a handle is never a click.
- Sizes: a corner target no smaller than 2° (ray tremor ≈ 0.5°), a visible mark 0.6-0.8°, lines no thinner than 2 headset pixels (0.08°).
- With a hand on the bar, the stick changes the distance.
- Resizing is done from the centre.
- Look: not little balls, but a coherent interface in the headset (handles, bar, corners, bend, hover and grab highlighting, states, limits of the set, menus and hints in one style). Before `b2-handles`, a separate note on the look with a throwaway prototype of several variants (#128), together with the input prototype (`cursor-and-input.md`), so that the `Feel` numbers are measured once; a branch `b2-look` is possible (own shaders, smoothing, thickness in pixels independent of distance).

### Where the state lives
| State | Where |
|---|---|
| own bend | `World.bends`, the line `bend <DisplayKey> <degrees>` in `layout.txt`, `bend <number> <degrees>` in `profiles.txt` |
| mouse hand | `Settings.mouse_hand`, the key `mouse-hand left/right/both` |
| handles | `interaction::handles::State` in `Hands`, geometry in `layout/outline.rs`, drawing in `view/fx.rs` |

- The protocol does not change; the file format stays 2. When the arrangement editor sends `Scene`, `Scene.curve` gets the value `OWN = 3`.
- Branches: `b2-curve` (bend, the arc rule), `b2-menu` (menu), `b2-handles` (handles, mouse hand; after the look note).
- After 0.2.0: vertical bend, bend from the PC and from the editor (a field at the end of `Curve`, `Spot`, `Place`).
- Deferred: a magnet only on slow movement (sticks below ~0.25 m/s after 80 ms, switches off above ~0.45 m/s), a manual bend radius, resizing two monitors by dragging the gap, "Lock size", a tap on the bar as a monitor menu, re-centring with a hold, the position of the bar (bottom, top, side), temporary enlargement with two hands, mouse only on touch, a hint near the hand on the first grab.
- p = 1 for the mouse, the controller by ray, 70° down for the hand: as they are for now, to be revisited after the check in the headset (#321).
- Not done: edges around a window for moving it, self-scaling when moved away, sticking to the room's walls, ray colour by button, eye gaze as a target on Quest 3.

## Open
- The look of the handles and the interface: choosing a variant in the headset. Open, decided by measurement: #128.
- Why in the prototype the handle could not unbend to flat (the test "bend, then away from you to flat" before `b2-handles` is merged). Open, decided by measurement: #131.
- "All together": the set of handles on an arrangement wider than 180° (parallax remains, `eye-and-pose.md`). Open, decided by measurement: #134.
- Check in the headset: the "Drag" modes, unbending, "Custom" in the menu, all four corners, curved monitors flush against each other, "Mouse hand", palm down, restart and profile, controllers. Open, decided by measurement: #321.

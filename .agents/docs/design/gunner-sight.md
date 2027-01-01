# The gunner's sight

Each tank's Gunner aims through that tank's own real sight: its lens beside the gun, its true field,
its marks and its way of reading the range. Vocabulary from `.agents/GLOSSARY.md` (Aim point, Mark,
Bore axis). Decided by the owner on 2026-12-26 from a playable mock (#495); the sources of every
number are in the data that states it. Other tanks' systems are #496.

## The law

The sight hangs beside the bore, so its line and the bore meet at one distance only: the lining-up
distance, one number for all tanks (`assets/ui/sight.ron`). The *zero line* runs from the lens to the
bore there. With a range set, the *mark* lies below the zero line by the superelevation the range
table gives; to lay the mark on a point, the gun therefore stands above it by as much. A round fired
at the set range lands on the mark at the lining-up distance, and beside it elsewhere, by the lens's
offset times `1 - distance / lining-up distance`.

`firecontrol::lay` owns the law and its inverse: the lay that puts the mark on a point, and the mark's
ray at a lay. It never reads where the turret stands, or the turret would chase its own turning.
Nothing else adds or subtracts a superelevation, except for an author with no sight to look through
(`aim::laying::ScriptedLay`).

**No lay exists** for a point almost under or over the turret. The one outcome is that the gun holds:
the client sends no aim, and the servos keep their targets until a point with a lay comes. In the
game's damage model a tank whose turret has been launched has no gun to lay, and nothing is sent.

## The aim point, and what is sent

- `aim::CommittedAim` holds one hull-local point: where the **mark** is meant to lie. Both views read
  and write it, so switching views moves neither gun nor mark. In third person the gunner puts the
  mark on the player's point with the range last set.
- Every frame, mouse or no mouse, the client works out the lay for it and sends **the point the gun
  must look at**, in the frame the view is anchored to (ADR-0038). The authority lays each servo on
  that point and knows of no sight. The point is chosen so that this gives the lay's own yaw and pitch
  back, for a gun beside the turret's axis too.
- The range set is the player's private view (ADR-0037) and never travels.

## Setting the range

The wheel moves the mark and nothing else: the gun's yaw and pitch stay, and the committed point
becomes the one the mark then lies on. The wheel runs from zero to the end of the instrument's main
scale; third person cannot turn it.

Nudging the mouse turns the lay, not the line of sight. Mouse motion alone is bounded, to a share of
the glass's radius about its centre; a far aim brought in from third person, or a range set while the
gun turns, may stand outside until the gun arrives. The servos' stops do not bound the lay asked for:
the gun goes to its stop, or to its own deck, and stays, the wanted point stands where the player put
it, and the gap between the two shows that the gun cannot follow (decided by the owner on 2026-12-27,
after play). With no lay to turn, on a fresh tank or for a held point that has none, mouse and wheel
start from where the gun stands.

## The picture

- The camera stands at the lens on the **drawn** gun and looks along the glass's axis, turned
  `gunner_blend` (0.8) of the way from the gun's lay toward the lay asked for, or toward the stop a
  servo meets on its way there, always the way the servo turns. So at rest, at a stop too, the glass is centred and the mark stands
  where the range puts it; while the gun turns, the view leads it. It looks for that lay no farther
  from the drawn gun than the glass's reach, the share of its radius that bounds the mouse, so the
  glass's centre is never more than 0.8 of that reach off the view's, however far round the point
  lies: the gunner sees what the gun sees as it comes round. The blend holds no state, so it cannot
  overshoot.
- The glass is the instrument's true field, drawn as a circle over nearly all of the view's *smaller*
  side, so every tank's glass is as large and a wider field shows as less magnification.
- The player's own barrel is in the picture, beside the glass where the lens stands beside the gun. It
  turns with the gun while the view leads, and recoils there. It is soft as anything so near is to an
  eye that looks far off (`src/near_blur.rs` states the law); nothing says that a barrel is to be soft.
  The eye looks past its own muzzle and is focused on all beyond it, so the world stays as sharp as
  it is drawn, a wall a few metres off too.
  Nothing nearer to the lens than `optic_near_m` is drawn, which leaves out the sight's own tube.
- A hollow copy of the mark stands where it is wanted and fades as the mark arrives; at a stop it
  stays, amber, with a bar on the side the gun cannot leave.

## The aiming signs

`sight::signs` says two things in either view: where the player aims, and how far the gun has come.
In third person the aim is a white dot, and the gun is the main mark of its own tank's sight: hollow
while it comes, solid when it is there, so every tank brings its own sign and a new one needs no
drawing. It stands where the gun's mark meets the aim's distance, whatever range is set. A gun off the
screen is shown on a circle about the middle, pointing the way to it. Where a stop or the tank's own
deck holds the gun, the mark stays hollow with a bar on the side it cannot go on to; where something
stands in the round's way to the aim, the mark is struck out there and dashes lead on to an open aim.

In the way is what a round laid for the place the player sees would meet well short of it, whatever
range is set. Two simpler lines strike the mark out falsely. The drawn bore rocks with the hull after a
shot: over level ground a quarter of a degree ends it well short of an aim 300 m off, with 300 m set
(DERIVED, a muzzle 2.2 m up). The straight line to the place holds still, but runs low: for 8 % of the
places 500 to 900 m off that the camera sees it meets a rise the round flies over, the signs' arc for
under 1 % (MEASURED 2026-12-27 on the ground of the map before Hreblyn, 2,164 places).

A held aim is seen on the mark's own line, so a crest that hides it from the lens too does not strike
the mark out while the player looks round.

The owner chose the sight's own mark over a ring that closes round the aim and over four strokes that
draw together (27 December 2026, on a page to play with; #550).

## An instrument is a file

`assets/sights/<id>.ron` states the glass, the mark's shapes and how the range is read, in the
instrument's own mils; several tanks may carry one. A tank's sheet states only the instrument's name
and where the lens stands: on the Tiger midway between its mantlet's two openings, at their front
face; on the T-34-85 at the front of the telescope's shade, inside the mantlet's opening, whose rim
reaches 7 to 14 cm farther ahead (MEASURED on the model) and stays outside the glass's field. Two
ways of reading exist:

- **`Thread`** (TSh-16): a scale for the main gun and one for the weapon beside it slide with the
  mark past a thread fixed on the glass.
- **`Ring`** (TZF 9b): a ring of dots and numbers turns under a fixed index.

Ticks stand where the range table of the weapon's first round puts them, never typed in. The table
runs to the scale's own end. The gate (`tank::GunnerView`) refuses a sight that cannot work, by field,
before play.

`sight::plate` draws every mark with one UI material: a plate per thing that moves as one, its strokes
in a buffer made when the tank or the view's size changes. Digits and letters are strokes, from
`assets/ui/sight_glyphs.ron`, since a font would not turn with the ring or stay sharp.

## Rejected

- **The gun solved for the player**, sight on the target at every range: ranging is the gunner's skill.
- **A sight on the bore** (the first build): no parallax, and every tank's picture alike.
- **The server lifting the gun for a range on the wire**: it would need every sight's offset to lay a
  gun, and the range is nobody else's to see.
- **A camera on the bore, or held on the aim point**: the two ends of the blend. On the first the view
  trails the mouse, on the second the gun lags in a still view. 0.8 was settled in play on 2026-10-20.
- **An optic whose camera the mouse steers while the gun chases it**: cut after play.
- **The player's own tank left out of the sight** (as it was): the glass hung in the air, and nothing in
  it showed the gun turning, stopping or firing.
- **A sharp barrel, or one made see-through**: sharp it draws the eye off the target, and see-through it
  is no thing at all.
- **A spring on the view**: a view with state of its own overshoots.
- **A circle over the view's larger side**: framing, not a glass; it cut off the top of the picture and
  let the aim leave the screen.
- **A blend or a bound of its own for each axis**: played; the bound felt tight and the split blend
  earned nothing.

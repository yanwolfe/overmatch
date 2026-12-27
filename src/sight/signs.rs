//! The aiming signs over the view: where the player aims, and how far the gun has come toward it. The
//! gun stands as the main mark of its own tank's sight, hollow while it comes and solid when it is
//! there, so a new tank needs no drawing of its own.
//!
//! [`GunWay`] works out how the gun, as this frame draws it, stands to the aim. [`outside`] and
//! [`in_the_glass`] turn that into signs at places on the screen, and [`place_signs`] puts them on
//! plates that [`fit_signs`] made once for the tank and the size of the view.

use std::f32::consts::FRAC_PI_2;

use avian3d::prelude::SpatialQuery;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::storage::ShaderBuffer;

use super::SightMode;
use super::glass::{MadeFor, OnScreen, PlatesFor, SightPose};
use super::instrument::Shape;
use super::look::{self, SignsLook};
use super::plate::{Ink, Marks, PlateMaterial, PlateNode, Shown};
use crate::aim::laying::{GunnerPost, Way};
use crate::aim::{CommittedAim, MAX_RANGE, aim_distance};
use crate::ballistics::armour_set::LiveArmour;
use crate::damage::TankKnockedOut;
use crate::flow::{Flow, FlowScoped};
use crate::overlay::Overlay;
use crate::settings::Settings;
use crate::tank::Controlled;

/// The root of the signs' plates.
#[derive(Component)]
pub(super) struct Signs {
    /// What its plates were made for.
    made_for: Option<MadeFor>,
    /// The box the gun's mark fills about its point (physical pixels).
    mark: Rect,
}

/// One sign, on a plate of its own: a frame shows each at most once.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Sign {
    /// The aim.
    Aim,
    /// The aim, open: the gun's way ends short of it.
    OpenAim,
    /// The view's middle, while the player looks away from the aim.
    Middle,
    /// The gun's mark: the gun is there.
    Solid,
    /// The gun's mark: the gun is coming.
    Hollow,
    /// The gun's mark, where the gun cannot go.
    Refused,
    /// Beside a mark, the side the gun cannot go on to; across it, struck out.
    Bar,
    /// From where the gun's way ends to the aim, down the plate.
    Dashes,
}

/// How the gun stands to the aim.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Gun {
    Coming,
    There,
    /// Its stops or its own deck let it no nearer, and the aim lies on toward this side of the
    /// screen: a unit step right, left, down or up.
    Stopped(Vec2),
    /// It is laid on the aim, and what stands at this place of the world is in the round's way there.
    Blocked(Vec3),
}

/// The controlled tank's gun on its way to the aim.
#[derive(SystemParam)]
pub(super) struct GunWay<'w, 's> {
    post: GunnerPost<'w, 's>,
    spatial: SpatialQuery<'w, 's>,
    armour: LiveArmour<'w, 's>,
    /// Whether the gun had come as near as it can when it was last looked at.
    rested: Local<'s, bool>,
}

impl GunWay<'_, '_> {
    /// How the gun of `sight` stands to `aim`, a point of the hull's frame, with the range set at
    /// `range_m`. `look` is the line on which this frame shows the player the aim. The place comes
    /// from it and not from `aim`, which was put on the simulated hull: a drawn hull that rocks stands
    /// up to a tick's turn from that, and swings a far point into the ground.
    ///
    /// `None` in the game's damage model for a tank whose turret is gone.
    fn gun(&mut self, sight: &SightPose, aim: Vec3, range_m: f32, look: Ray3d) -> Option<Gun> {
        let drawn = sight.hull.rotation.inverse() * sight.gun.rotation;
        let way = self.post.laying()?.way(drawn, aim, range_m);
        let (spatial, armour) = (&self.spatial, &self.armour);
        let meets = |ray, max_m| aim_distance(spatial, armour, ray, max_m, sight.tank);
        Some(standing(sight, way, &mut self.rested, look, meets))
    }
}

/// How the gun of `sight` stands with `way` to go. `rested` is whether it had come as near as it can
/// when it was last looked at. `look` is the line the player sees the aim on, and `meets` tells how
/// far a ray goes before it meets anything, at most as far as it is asked; it casts, so a gun on its
/// way does not ask.
fn standing(
    sight: &SightPose,
    way: Way,
    rested: &mut bool,
    look: Ray3d,
    meets: impl Fn(Ray3d, f32) -> f32,
) -> Gun {
    let (arrives, leaves) = look::get().signs.there_deg.0;
    let near = if *rested { leaves } else { arrives };
    *rested = way.left.length() < near.to_radians();
    if !*rested {
        return Gun::Coming;
    }
    if way.denied.length() > arrives.to_radians() {
        // A servo's positive turn is left, or up.
        let toward = -way.denied;
        return Gun::Stopped(if toward.x.abs() > toward.y.abs() {
            Vec2::new(toward.x.signum(), 0.0)
        } else {
            Vec2::new(0.0, toward.y.signum())
        });
    }
    let place = look.get_point(meets(look, *MAX_RANGE));
    if std::env::var("MUTANT").as_deref() == Ok("bore") {
        let bore = Ray3d::new(sight.muzzle, sight.gun.rotation * Dir3::NEG_Z);
        let ends = bore.get_point(meets(bore, *MAX_RANGE));
        let share = look::get().signs.blocked_share.0;
        return if sight.lens().distance(ends) < share * sight.lens().distance(place) {
            Gun::Blocked(ends)
        } else {
            Gun::There
        };
    }
    in_the_way(sight, place, meets).map_or(Gun::There, Gun::Blocked)
}

/// What first stands in the way of a round laid for `place`, well short of it, along the round's own
/// arc: `gunner-sight.md` says what the drawn bore and the straight line get wrong. The way starts at
/// the gun's pivot, since a round is born where its bore leaves the tank (`shooting::birth`) and the
/// muzzle may stand in or past the very wall that is aimed at.
fn in_the_way(sight: &SightPose, place: Vec3, meets: impl Fn(Ray3d, f32) -> f32) -> Option<Vec3> {
    /// Resolution: the straight pieces that stand for the arc. DERIVED: at 700 m/s they lie at most
    /// 10 cm under it on the way to 1,000 m.
    const PIECES: u8 = 4;

    let mutant = std::env::var("MUTANT").unwrap_or_default();
    let pivot = match mutant.as_str() {
        "lens" => sight.lens(),
        "muzzle" => sight.muzzle,
        _ => Vec3::from(sight.gun.translation),
    };
    let far = pivot.distance(place);
    let on_the_way = |piece: u8| {
        let of = if mutant == "whole" { 0.99 } else { look::get().signs.blocked_share.0 };
        let share = of * f32::from(piece) / f32::from(PIECES);
        let rise = if mutant == "line" { 0.0 } else { sight.gunner.main.rise(far, share * far) };
        pivot.lerp(place, share) + Vec3::Y * rise
    };
    (0..PIECES).find_map(|piece| {
        let from = on_the_way(piece);
        let Ok((toward, length)) = Dir3::new_and_length(on_the_way(piece + 1) - from) else {
            // The place is the pivot itself.
            return None;
        };
        let ray = Ray3d::new(from, toward);
        let met = meets(ray, length);
        (met < length).then(|| ray.get_point(met))
    })
}

/// Where a place of the world is for the player.
#[derive(Clone, Copy, Debug)]
enum Seen {
    /// On the screen, in physical pixels.
    On(Vec2),
    /// Off it: the way to turn to it, a unit step on the screen.
    Off(Vec2),
}

/// One sign for one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stand {
    sign: Sign,
    /// Where its plate's origin stands (physical pixels).
    at: Vec2,
    /// Clockwise, in radians.
    turn: f32,
    shown: Shown,
}

impl Stand {
    fn new(sign: Sign, at: Vec2) -> Self {
        Self {
            sign,
            at,
            turn: 0.0,
            shown: Shown::WHOLE,
        }
    }

    fn turned(self, turn: f32) -> Self {
        Self { turn, ..self }
    }

    fn shown(self, shown: Shown) -> Self {
        Self { shown, ..self }
    }
}

/// The signs' measures in one view, in physical pixels.
struct Measures<'a> {
    look: &'a SignsLook,
    /// Physical pixels to a UI pixel.
    px: f32,
    /// The box the gun's mark fills about its point.
    mark: Rect,
    /// How far from the view's middle a gun off the screen is shown.
    edge: f32,
}

impl Measures<'_> {
    fn gap(&self) -> f32 {
        self.look.gap_ui_px.0 * self.px
    }

    /// The bar on the side `toward` of a mark whose point is at `at`.
    fn bar_beside(&self, at: Vec2, toward: Vec2) -> Stand {
        let (_, thick) = self.look.bar_ui_px.0;
        let clear = self.gap() + thick * self.px / 2.0;
        let out = toward * (self.mark.half_size() + clear);
        Stand::new(Sign::Bar, at + self.mark.center() + out).turned(toward.to_angle() + FRAC_PI_2)
    }

    /// The mark about `at`, struck out from corner to corner.
    fn struck_out(&self, at: Vec2) -> [Stand; 2] {
        let half = self.mark.half_size();
        [
            Stand::new(Sign::Refused, at - self.mark.center()),
            Stand::new(Sign::Bar, at).turned(-half.to_angle()),
        ]
    }

    /// Dashes from a struck-out mark at `from` to the open aim.
    fn dashes(&self, from: Vec2, aim: Vec2) -> Stand {
        let way = aim - from;
        let to = way.length() - self.look.open_aim_ui_px() * self.px / 2.0 - self.gap();
        Stand::new(Sign::Dashes, from)
            .turned(way.to_angle() - FRAC_PI_2)
            .shown(Shown { to, ..Shown::WHOLE })
    }
}

/// The signs over the free view, whose middle is `middle`: the aim, where it is on the screen, and
/// the gun with the place it stands for. `away` says that the player looks away from the aim.
fn outside(
    aim: Option<Vec2>,
    gun: Option<(Gun, Seen)>,
    away: bool,
    middle: Vec2,
    measures: &Measures,
) -> Vec<Stand> {
    let mut signs = Vec::new();
    if away {
        signs.push(Stand::new(Sign::Middle, middle));
    }
    let blocked = matches!(gun, Some((Gun::Blocked(_), _)));
    let aim_sign = if blocked { Sign::OpenAim } else { Sign::Aim };
    signs.extend(aim.map(|aim| Stand::new(aim_sign, aim)));
    let Some((gun, seen)) = gun else {
        return signs;
    };
    let mark = measures.mark;
    let at = match seen {
        Seen::On(at) => at,
        Seen::Off(way) => {
            // On a circle about the middle, its point toward the gun.
            let turn = way.to_angle() + FRAC_PI_2;
            let out = way * measures.edge;
            let at = middle + out - Rot2::radians(turn) * mark.center();
            signs.push(Stand::new(Sign::Hollow, at).turned(turn));
            return signs;
        }
    };
    // The mark hangs under its place, so that it points at the aim and leaves it free.
    let under = at + Vec2::Y * (measures.gap() - mark.min.y);
    match gun {
        Gun::There => signs.push(Stand::new(Sign::Solid, under)),
        Gun::Coming => signs.push(Stand::new(Sign::Hollow, under)),
        Gun::Stopped(toward) => signs.extend([
            Stand::new(Sign::Hollow, under),
            measures.bar_beside(under, toward),
        ]),
        Gun::Blocked(_) => {
            signs.extend(measures.struck_out(at));
            signs.extend(aim.map(|aim| measures.dashes(at, aim)));
        }
    }
    signs
}

/// The signs over the glass, whose own mark, at `mark`, already says where the gun is laid: a pale copy
/// of it where it is `wanted`, which is gone when the mark arrives so that nothing covers the target.
/// `ends` is where the player sees what blocks the gun.
fn in_the_glass(
    gun: Gun,
    ends: Option<Vec2>,
    wanted: Option<Vec2>,
    mark: Vec2,
    measures: &Measures,
) -> Vec<Stand> {
    if let Gun::Blocked(_) = gun {
        return (ends.into_iter())
            .flat_map(|ends| measures.struck_out(ends))
            .collect();
    }
    // Behind the lens.
    let Some(wanted) = wanted else {
        return Vec::new();
    };
    let (gone, whole) = measures.look.fade_ui_px.0;
    let left = wanted.distance(mark) / measures.px;
    let share = ((left - gone) / (whole - gone)).clamp(0.0, 1.0);
    let signs = match gun {
        _ if share == 0.0 => Vec::new(),
        // The bar stands between the gun and the place it cannot go to.
        Gun::Stopped(toward) => vec![
            Stand::new(Sign::Refused, wanted),
            measures.bar_beside(wanted, -toward),
        ],
        _ => vec![Stand::new(Sign::Hollow, wanted)],
    };
    let paled = |sign: Stand| {
        let share = match sign.sign {
            Sign::Hollow => share * measures.look.pale_opacity.0,
            _ => share,
        };
        let to = sign.shown.to;
        sign.shown(Shown { share, to })
    };
    signs.into_iter().map(paled).collect()
}

/// Every sign's marks and ink, for a gun with the main mark `shape` in a view as large as `view`,
/// `px` physical pixels to a UI pixel.
fn plates(shape: &Shape, look: &SignsLook, view: Vec2, px: f32) -> [(Sign, Marks, Ink); 8] {
    let line = look.line_ui_px.0 * px;
    let ink = |colour, outline| Ink {
        colour,
        outline,
        rim: Some((look.rim(), look.rim_ui_px.0 * px)),
    };
    let dot = |across_ui_px: f32| {
        let mut dot = Marks::default();
        dot.stroke(across_ui_px * px, &[Vec2::ZERO]);
        dot
    };
    let mark = gun_mark(shape, look, px);

    let (length, thick) = look.bar_ui_px.0;
    let end = Vec2::X * (length - thick) / 2.0 * px;
    let mut bar = Marks::default();
    bar.stroke(thick * px, &[-end, end]);

    let (dash, every) = look.dashes_ui_px.0;
    let mut dashes = Marks::default();
    let clear = length / 2.0 + look.gap_ui_px.0;
    // No two places on the screen are farther apart than its corners.
    for nth in 0..=(view.length() / (every * px)) as u32 {
        let from = Vec2::Y * (clear + nth as f32 * every) * px;
        dashes.stroke(line, &[from, from + Vec2::Y * dash * px]);
    }

    [
        (Sign::Aim, dot(look.aim_ui_px.0), ink(look.ink(), None)),
        (
            Sign::OpenAim,
            dot(look.open_aim_ui_px()),
            ink(look.pale(), Some(line)),
        ),
        (
            Sign::Middle,
            dot(look.middle_ui_px.0),
            ink(look.pale(), None),
        ),
        (Sign::Solid, mark.clone(), ink(look.ink(), None)),
        (Sign::Hollow, mark.clone(), ink(look.ink(), Some(line))),
        (Sign::Refused, mark, ink(look.amber(), Some(line))),
        (Sign::Bar, bar, ink(look.amber(), None)),
        (Sign::Dashes, dashes, ink(look.pale(), None)),
    ]
}

/// The main mark `shape` of an instrument, at the signs' own size on any glass. A hollow stroke shows
/// its middle only where that has the room of a line between the two that bound it.
fn gun_mark(shape: &Shape, look: &SignsLook, px: f32) -> Marks {
    let (mil, thinnest) = (
        look.mark_ui_px.0 * px / shape.span(),
        3.0 * look.line_ui_px.0 * px,
    );
    let mut mark = Marks::default();
    mark.shape(shape, Vec2::ZERO, mil, thinnest);
    mark
}

pub(super) fn spawn_signs(mut commands: Commands) {
    commands.spawn((
        FlowScoped(Flow::InMatch),
        Signs {
            made_for: None,
            mark: Rect::EMPTY,
        },
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        GlobalZIndex(Overlay::RETICLE_Z),
    ));
}

/// Make the signs' plates with the main mark of the controlled tank's sight, when the tank or the
/// view's size changes.
pub(super) fn fit_signs(
    plates_for: PlatesFor,
    mut signs: Query<(Entity, &mut Signs, &ComputedUiRenderTargetInfo)>,
    old: Query<Entity, With<Sign>>,
    mut commands: Commands,
    mut materials: ResMut<Assets<PlateMaterial>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
) {
    let (root, mut signs, target) = signs
        .single_mut()
        .expect("entering a match spawns exactly one root of the signs");
    let wanted = plates_for.view(target);
    let made_for = wanted.map(|(made_for, _)| made_for);
    if signs.made_for == made_for {
        return;
    }
    signs.made_for = made_for;
    for plate in &old {
        commands.entity(plate).despawn();
    }
    let Some((made_for, gunner)) = wanted else {
        return;
    };
    let (look, px) = (&look::get().signs, made_for.ui_scale);
    let shape = gunner.instrument.main_mark();
    signs.mark = gun_mark(shape, look, px).bounds();
    for (sign, marks, ink) in plates(shape, look, made_for.viewport.as_vec2(), px) {
        let plate = marks.cut(ink, &mut buffers).node(px, &mut materials);
        commands.spawn((ChildOf(root), sign, plate, Visibility::Hidden));
    }
}

/// Put this frame's signs on their plates, and hide the others.
#[expect(
    clippy::too_many_arguments,
    reason = "a system spanning the view, the gun's way, the aim, the mouse, the settings and the plates"
)]
pub(super) fn place_signs(
    on_screen: OnScreen,
    mut way: GunWay,
    committed: Res<CommittedAim>,
    mouse: Res<ButtonInput<MouseButton>>,
    settings: Res<Settings>,
    out_of_action: Query<(), (With<Controlled>, With<TankKnockedOut>)>,
    root: Query<(&Signs, &ComputedUiRenderTargetInfo)>,
    mut plates: Query<(
        &Sign,
        &PlateNode,
        &MaterialNode<PlateMaterial>,
        &mut UiTransform,
        &mut Visibility,
    )>,
    mut materials: ResMut<Assets<PlateMaterial>>,
) {
    let (signs, target) = root
        .single()
        .expect("entering a match spawns exactly one root of the signs");
    let look = &look::get().signs;
    let px = target.scale_factor();
    let measures = Measures {
        look,
        px,
        mark: signs.mark,
        edge: look.edge_share.0 * look.circle(settings.reticle_size) * px,
    };
    // Nothing without a tank, nor while the camera has no view; and in the game's damage model
    // nothing for a tank that is knocked out, over whose view the kill camera plays.
    let stands = match on_screen.mode() {
        _ if !out_of_action.is_empty() => None,
        SightMode::ThirdPerson => {
            let away = mouse.pressed(MouseButton::Right);
            signs_outside(&on_screen, &mut way, &committed, away, &measures)
        }
        SightMode::Gunner => signs_in_the_glass(&on_screen, &mut way, &committed, &measures),
    }
    .unwrap_or_default();

    for (sign, node, material, mut transform, mut visibility) in &mut plates {
        let Some(stand) = stands.iter().find(|stand| stand.sign == *sign) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        transform.set_if_neq(node.stand(stand.at, stand.turn, measures.px));
        PlateMaterial::show(&mut materials, &material.0, stand.shown);
    }
}

/// [`outside`] with this frame's gun and aim. While the player looks away, the aim stays on the point
/// held on the hull, and without a held point there is none.
fn signs_outside(
    on_screen: &OnScreen,
    way: &mut GunWay,
    committed: &CommittedAim,
    away: bool,
    measures: &Measures,
) -> Option<Vec<Stand>> {
    let sight = on_screen.sight()?;
    let view = Rect::from_corners(Vec2::ZERO, on_screen.view()?);
    let point = committed.get(sight.tank);
    let aim = if away {
        // On the rendered hull, the pose the player is looking at.
        point
            .and_then(|point| on_screen.project(sight.hull * point))
            .filter(|&at| view.contains(at))
    } else {
        Some(view.center())
    };
    let range_m = on_screen.range_m();
    let gun = point.and_then(|point| {
        // A point held on the hull sweeps over other ground than it was picked on, so for one the
        // mark's own line tells what the player aims at.
        let away = match std::env::var("MUTANT").as_deref() {
            Ok("always_mark") => true,
            Ok("always_middle") => false,
            _ => away,
        };
        let look = if away {
            sight.mark(range_m)
        } else {
            on_screen.middle()
        };
        let gun = way.gun(&sight, point, range_m, look)?;
        let place = match gun {
            Gun::Blocked(ends) => ends,
            // Where the mark looks, as far off as the aim: there the two meet, whatever range is set.
            _ => {
                let mark = sight.mark(range_m);
                mark.get_point(mark.origin.distance(sight.hull * point))
            }
        };
        // Whole on the screen, or off it.
        let room = view.inflate(-measures.mark.size().max_element());
        let seen = (on_screen.project(place).filter(|&at| room.contains(at)))
            .map_or_else(|| Seen::Off(on_screen.way_to(place)), Seen::On);
        Some((gun, seen))
    });
    Some(outside(aim, gun, away, view.center(), measures))
}

/// [`in_the_glass`] with this frame's gun and aim.
fn signs_in_the_glass(
    on_screen: &OnScreen,
    way: &mut GunWay,
    committed: &CommittedAim,
    measures: &Measures,
) -> Option<Vec<Stand>> {
    let picture = on_screen.picture()?;
    let point = committed.get(picture.sight.tank)?;
    let range_m = on_screen.range_m();
    let gun = way.gun(&picture.sight, point, range_m, picture.sight.mark(range_m))?;
    let ends = match gun {
        Gun::Blocked(ends) => on_screen.project(ends),
        _ => None,
    };
    let wanted = on_screen.project(picture.sight.hull * point);
    Some(in_the_glass(gun, ends, wanted, picture.mark, measures))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::firecontrol::{RangeTable, lay::SightLine};
    use crate::sight::instrument::Instrument;
    use crate::tank::GunnerView;

    /// The signs on the screen, each with its place.
    pub(in crate::sight) fn shown(world: &mut World) -> Vec<(Sign, Vec2)> {
        world
            .query::<(&Sign, &PlateNode, &UiGlobalTransform, &Visibility)>()
            .iter(world)
            .filter(|(.., visibility)| **visibility != Visibility::Hidden)
            .map(|(sign, node, at, _)| (*sign, node.laid_out(at, Vec2::ZERO)))
            .collect()
    }

    /// The signs on the screen are these, each with its plate's origin at its place.
    pub(in crate::sight) fn assert_shown(
        world: &mut World,
        wanted: &[(Sign, Vec2)],
        slack: f32,
        case: &str,
    ) {
        let shown = shown(world);
        assert_eq!(shown.len(), wanted.len(), "{case}: {shown:?}");
        for &(sign, want) in wanted {
            let (_, at) = (shown.iter())
                .find(|(shown, _)| *shown == sign)
                .unwrap_or_else(|| panic!("{case}: no {sign:?} among {shown:?}"));
            assert!(
                (at - want).abs().max_element() <= slack,
                "{case}: {sign:?} stands at {at}, not {want}"
            );
        }
    }

    /// Fixture: a lens half a metre left of the bore, and a round that drops about 7 m on its way to
    /// 1,000 m.
    fn gunner() -> GunnerView {
        GunnerView::test(
            SightLine::new(
                Vec3::ZERO,
                Vec3::new(-0.5, 0.0, 0.0),
                Vec2::ZERO,
                1000.0,
                0.0,
            ),
            Instrument::test(16.0, 0.0, 4000.0),
            RangeTable::test_rows(&[
                (0.0, 0.0),
                (500.0, 0.0033),
                (1000.0, 0.0072),
                (4000.0, 0.06),
            ]),
        )
    }

    /// The gun of `gunner`, 2.2 m over the ground and pitched up by `pitch` radians, its muzzle 4 m
    /// ahead of the lens.
    fn pitched(gunner: &GunnerView, pitch: f32) -> SightPose<'_> {
        let gun = Isometry3d::new(Vec3::Y * 2.2, Quat::from_rotation_x(pitch));
        SightPose {
            tank: Entity::PLACEHOLDER,
            gunner,
            hull: Isometry3d::IDENTITY,
            gun,
            muzzle: gun * Vec3::new(0.0, 0.0, -4.0),
        }
    }

    /// The gun turns solid once it has settled and stays so through a rocking hull, and at a stop the
    /// bar names the side the aim lies on. Mutants: one threshold for coming and going; a gun at its
    /// stop taken for one that is there; the servo's left for the screen's; a gun on its way, or held
    /// at a stop, that casts and may blink as it sweeps past a wall.
    #[test]
    fn the_gun_is_there_or_stopped_only_at_rest() {
        let (arrives, leaves) = look::get().signs.there_deg.0;
        let deg = |yaw: f32, pitch: f32| Vec2::new(yaw.to_radians(), pitch.to_radians());
        let gunner = gunner();
        let sight = pitched(&gunner, 0.0);
        let stands = |rested: &mut bool, left: Vec2, denied: Vec2| {
            let cast = std::cell::Cell::new(false);
            let gun = standing(
                &sight,
                Way { left, denied },
                rested,
                sight.mark(0.0),
                |_, max_m| {
                    cast.set(true);
                    max_m
                },
            );
            assert_eq!(cast.get(), gun == Gun::There, "{gun:?} cast");
            gun
        };

        let (inside, between, outside) = (0.5 * arrives, 0.5 * (arrives + leaves), 1.1 * leaves);
        let mut rested = false;
        for (left, there) in [
            (outside, false),
            (between, false),
            (inside, true),
            (between, true),
            (outside, false),
            (between, false),
        ] {
            let gun = stands(&mut rested, deg(left, 0.0), Vec2::ZERO);
            let want = if there { Gun::There } else { Gun::Coming };
            assert_eq!(gun, want, "{left} degrees to go");
        }

        // A servo's positive turn is left and up; the screen's axes run right and down.
        for (denied, side) in [
            (deg(3.0, -1.0), Vec2::NEG_X),
            (deg(-3.0, 1.0), Vec2::X),
            (deg(1.0, -3.0), Vec2::Y),
            (deg(-1.0, 3.0), Vec2::NEG_Y),
        ] {
            let gun = stands(&mut true, Vec2::ZERO, denied);
            assert_eq!(gun, Gun::Stopped(side), "{denied} denied");
        }
    }

    /// The gun's mark is struck out by what stands between the muzzle and the place the player sees,
    /// and by nothing else, however the hull rocks the gun while it counts as laid: not by a plain,
    /// nor by a rise the round flies over, nor by what stands just before the place. Mutants: a ray
    /// along the drawn bore; the straight line; the sky's place given a round's arc; a way from the
    /// lens, or from a muzzle that is past the wall; the whole way looked along.
    #[test]
    fn only_what_stands_in_the_rounds_way_blocks_a_rocking_gun() {
        /// A wall across the way, `at` metres off and `top` high, from `left` metres on to the right.
        #[derive(Clone, Copy, Debug)]
        struct Wall {
            at: f32,
            top: f32,
            left: f32,
        }
        const WIDE: f32 = f32::NEG_INFINITY;

        let signs = &look::get().signs;
        let (_, leaves) = signs.there_deg.0;
        let gunner = gunner();
        // Behind the tank and over it, as the third-person camera.
        let eye = Vec3::new(0.0, 6.0, 12.0);
        let picked = |place: Vec3| Some(Ray3d::new(eye, Dir3::new(place - eye).unwrap()));
        // An aim that is not picked is seen on the mark's own line.
        let stands = |pitch: f32, rock: f32, picked: Option<Ray3d>, wall: Option<Wall>| {
            let sight = pitched(&gunner, pitch + rock);
            let way = Way {
                left: Vec2::new(0.0, -rock),
                denied: Vec2::ZERO,
            };
            let look = picked.unwrap_or_else(|| sight.mark(800.0));
            standing(&sight, way, &mut true, look, |ray, max_m| {
                let ground = -ray.origin.y / ray.direction.y;
                let wall = wall.and_then(|wall| {
                    let met = (-wall.at - ray.origin.z) / ray.direction.z;
                    let place = ray.get_point(met);
                    (place.y < wall.top && place.x > wall.left).then_some(met)
                });
                (wall.into_iter().chain([ground]))
                    .filter(|&met| met > 0.0)
                    .fold(max_m, f32::min)
            })
        };
        let blocked_by = |wall: Wall, gun: Gun, case: &str| match gun {
            Gun::Blocked(ends) => assert!((ends.z + wall.at).abs() < 1e-3, "{case}: {ends}"),
            _ => panic!("{case}: {gun:?} behind {wall:?}"),
        };
        let near = Wall {
            at: 15.0,
            top: 4.0,
            left: WIDE,
        };
        // The lens sees past it.
        let beside = Wall { left: -0.3, ..near };
        // The barrel is through it.
        let through = Wall { at: 2.0, ..near };

        for rock in [-0.99, -0.3, 0.0, 0.3, 0.99].map(|share: f32| share * leaves.to_radians()) {
            for far in [100.0_f32, 1000.0] {
                let laid = -(2.2 / far).atan();
                let aim = picked(Vec3::NEG_Z * far);
                let case = format!("{far} m, rocked by {rock}");

                assert_eq!(stands(laid, rock, aim, None), Gun::There, "{case}");
                assert_eq!(stands(laid, rock, None, None), Gun::There, "{case}, held");
                blocked_by(near, stands(laid, rock, aim, Some(near)), &case);
                blocked_by(beside, stands(laid, rock, None, Some(beside)), &case);
                blocked_by(through, stands(laid, rock, aim, Some(through)), &case);
            }

            let laid = -(2.2_f32 / 100.0).atan();
            let share = signs.blocked_share.0;
            for (share, blocks) in [(0.99 * share, true), (1.01 * share, false)] {
                // Over the gun's line there and under the eye's.
                let wall = Wall {
                    at: share * 100.0,
                    top: 5.0 * (1.0 - share),
                    left: WIDE,
                };
                let gun = stands(laid, rock, picked(Vec3::NEG_Z * 100.0), Some(wall));
                if blocks {
                    blocked_by(wall, gun, "well short of the place");
                } else {
                    assert_eq!(gun, Gun::There, "{wall:?}");
                }
            }

            // The straight line passes under its top, and the round over it.
            let rise = Wall {
                at: 500.0,
                top: 2.5,
                left: WIDE,
            };
            let laid = -(2.2_f32 / 1000.0).atan();
            let over = stands(laid, rock, picked(Vec3::NEG_Z * 1000.0), Some(rise));
            assert_eq!(over, Gun::There, "rocked by {rock}");

            let sky = Some(Ray3d::new(eye, Dir3::NEG_Z));
            assert_eq!(stands(0.0, rock, sky, None), Gun::There, "rocked by {rock}");
            let low = Wall { top: 2.5, ..near };
            blocked_by(low, stands(0.0, rock, sky, Some(low)), "the sky");
        }
    }

    /// Fixture: a retina view, and a mark that stands off its own point on both axes.
    fn measures() -> Measures<'static> {
        Measures {
            look: &look::get().signs,
            px: 2.0,
            mark: Rect::new(-10.0, -4.0, 16.0, 30.0),
            edge: 150.0,
        }
    }

    /// Where a stand draws the middle of `mark`.
    fn middle_of(stand: &Stand, mark: Rect) -> Vec2 {
        stand.at + Rot2::radians(stand.turn) * mark.center()
    }

    fn kinds(stands: &[Stand]) -> Vec<Sign> {
        stands.iter().map(|stand| stand.sign).collect()
    }

    /// The player tells the gun's states apart by these signs alone, and none of them covers the aim
    /// it speaks of. Mutants: a mark over the aim; a bar across the mark, or on the side the gun came
    /// from; a strike along one side; dashes that run away from the aim, or into it; a gun off the
    /// screen that points inward, or stands at its plate's corner.
    #[test]
    fn each_state_of_the_gun_has_its_signs_beside_the_aim() {
        let measures = measures();
        let (mark, gap) = (measures.mark, measures.gap());
        let middle = Vec2::new(640.0, 360.0);
        let place = Vec2::new(700.0, 420.0);
        let signs = |gun, away| outside(Some(middle), gun, away, middle, &measures);

        assert_eq!(kinds(&signs(None, false)), [Sign::Aim]);
        assert_eq!(kinds(&signs(None, true)), [Sign::Middle, Sign::Aim]);
        let hidden = outside(None, None, true, middle, &measures);
        assert_eq!(kinds(&hidden), [Sign::Middle]);

        for (gun, sign) in [(Gun::There, Sign::Solid), (Gun::Coming, Sign::Hollow)] {
            // Laid on the aim itself, its mark hangs a gap below.
            let stands = signs(Some((gun, Seen::On(middle))), false);
            assert_eq!(kinds(&stands), [Sign::Aim, sign]);
            assert_eq!(stands[1].at + Vec2::Y * mark.min.y, middle + Vec2::Y * gap);
        }

        let (_, thick) = measures.look.bar_ui_px.0;
        for toward in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
            let stands = signs(Some((Gun::Stopped(toward), Seen::On(place))), false);
            assert_eq!(kinds(&stands), [Sign::Aim, Sign::Hollow, Sign::Bar]);
            let (drawn, bar) = (&stands[1], &stands[2]);
            let along = Rot2::radians(bar.turn) * Vec2::X;
            assert!(along.dot(toward).abs() < 1e-5, "{toward}: {bar:?}");
            let clear = (bar.at - middle_of(drawn, mark)).dot(toward)
                - mark.half_size().dot(toward.abs())
                - thick * measures.px / 2.0;
            assert!((clear - gap).abs() < 1e-3, "{toward}: {clear} clear");
        }

        let blocked = Some((Gun::Blocked(Vec3::ZERO), Seen::On(place)));
        let stands = signs(blocked, false);
        let all = [Sign::OpenAim, Sign::Refused, Sign::Bar, Sign::Dashes];
        assert_eq!(kinds(&stands), all);
        let [_, drawn, strike, dashes] = stands[..] else {
            unreachable!("four signs, as just asserted");
        };
        assert!(middle_of(&drawn, mark).distance(place) < 1e-3);
        assert_eq!(strike.at, place);
        // From the mark's low left corner to its high right one.
        let slant = Rot2::radians(strike.turn) * Vec2::X;
        let corner = mark.half_size() * Vec2::new(1.0, -1.0);
        assert!(slant.distance(corner.normalize()) < 1e-5, "{strike:?}");
        let end = dashes.at + Rot2::radians(dashes.turn) * Vec2::Y * dashes.shown.to;
        let open = measures.look.open_aim_ui_px() * measures.px / 2.0;
        assert_eq!(dashes.at, place);
        assert!((end.distance(middle) - open - gap).abs() < 1e-3, "{end}");

        for way in [Vec2::X, Vec2::NEG_Y, Vec2::new(-0.6, 0.8)] {
            // Whatever the gun's state: nothing else of it can be seen.
            let gun = Some((Gun::Stopped(Vec2::X), Seen::Off(way)));
            let stands = signs(gun, false);
            assert_eq!(kinds(&stands), [Sign::Aim, Sign::Hollow]);
            let out = middle_of(&stands[1], mark) - middle;
            assert!(out.distance(way * measures.edge) < 1e-3, "{way}: {out}");
            let up = Rot2::radians(stands[1].turn) * Vec2::NEG_Y;
            assert!(up.distance(way) < 1e-5, "{way}: its point looks {up}");
        }
    }

    /// In the glass nothing may cover a target the mark lies on, and a gun held back shows on which
    /// side it was left. Mutants: a copy that stays over the mark that has reached it; a fade counted
    /// in physical pixels; the bar beyond the wanted place, where it says that the gun went past it;
    /// a blocked bore that says nothing because the mark is on the aim.
    #[test]
    fn the_wanted_places_sign_leaves_the_glass_as_the_mark_arrives() {
        let measures = measures();
        let (gone, whole) = measures.look.fade_ui_px.0;
        let mark = Vec2::new(600.0, 300.0);
        let signs = |gun, away_ui_px: f32| {
            let wanted = mark + Vec2::Y * away_ui_px * measures.px;
            (
                wanted,
                in_the_glass(gun, None, Some(wanted), mark, &measures),
            )
        };
        let (_, stands) = signs(Gun::Coming, gone);
        assert!(stands.is_empty(), "{stands:?}");
        for (away, share) in [((gone + whole) / 2.0, 0.5), (2.0 * whole, 1.0)] {
            let (wanted, stands) = signs(Gun::Coming, away);
            assert_eq!(kinds(&stands), [Sign::Hollow]);
            assert_eq!(stands[0].at, wanted);
            let shown = stands[0].shown.share;
            let share = share * measures.look.pale_opacity.0;
            assert!((shown - share).abs() < 1e-4, "{away} away: {shown}");
        }

        // The aim lies below what the gun reaches, so the gun stands above the place.
        let (wanted, stands) = signs(Gun::Stopped(Vec2::Y), 2.0 * whole);
        assert_eq!(kinds(&stands), [Sign::Refused, Sign::Bar]);
        assert_eq!(stands[0].at, wanted);
        assert!(
            stands[1].at.y < wanted.y + measures.mark.min.y,
            "{stands:?}"
        );

        let ends = Vec2::new(650.0, 500.0);
        let blocked = Gun::Blocked(Vec3::ZERO);
        let stands = in_the_glass(blocked, Some(ends), Some(mark), mark, &measures);
        assert_eq!(kinds(&stands), [Sign::Refused, Sign::Bar]);
        assert!(middle_of(&stands[0], measures.mark).distance(ends) < 1e-3);
        // Behind the lens there is no place in the picture.
        let nowhere = [
            in_the_glass(blocked, None, Some(mark), mark, &measures),
            in_the_glass(Gun::Coming, None, None, mark, &measures),
        ];
        assert!(nowhere.iter().all(Vec::is_empty), "{nowhere:?}");
    }

    /// Every instrument's mark makes a sign as large as any other's, and hollow must differ from
    /// solid on it. Mutants: a mark at the glass's own scale; hair lines left as thin as they are,
    /// where hollow and solid look alike.
    #[test]
    fn every_mark_is_as_large_and_can_be_hollow() {
        let look = &look::get().signs;
        // Fixture: a retina view.
        let px = 2.0;
        let line = look.line_ui_px.0 * px;
        let size = |shape: Shape| gun_mark(&shape, look, px).bounds().size();
        let broad = size(Shape::Triangle((0.0, 0.0), (1.0, -3.0), (-1.0, -3.0)));
        assert!((broad.max_element() - look.mark_ui_px.0 * px).abs() < 1e-3);
        let thin = size(Shape::Stroke(0.1, vec![(0.0, 0.0), (0.0, -30.0)]));
        assert!((thin.x - 3.0 * line).abs() < 1e-3, "{thin}");
    }
}

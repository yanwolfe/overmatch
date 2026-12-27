//! The shells of the loading display as pictures, filled in from the outlines of
//! `assets/ui/round_icons.ron` for one size of pixel, so that none is ever stretched.

use std::collections::HashMap;
use std::sync::LazyLock;

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use serde::Deserialize;

use super::look::{self, Srgb};
use crate::provenance::{Sourced, from_shipped_str};
use crate::rounds::{RoundFacts, RoundRegistry};

const FILE: &str = "assets/ui/round_icons.ron";

/// A closed shape's corners, right and down of the picture's middle.
type Outline = Vec<Vec2>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoundIcons {
    paint: Paints,
    /// Its tip to the right.
    ready_shell: Sourced<Outline>,
    icons: Vec<Icon>,
}

/// What a part of a round is, by its colour.
#[derive(Clone, Copy, Deserialize)]
enum Part {
    Shell,
    Cap,
    Steel,
    Filler,
    Fuze,
    Plug,
    Band,
    Tracer,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Paints {
    shell: Paint,
    cap: Paint,
    steel: Paint,
    filler: Paint,
    fuze: Paint,
    plug: Paint,
    band: Paint,
    tracer: Paint,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Paint {
    srgb: Srgb,
    /// The width of the line a part clears along its edge before it is painted.
    gap: Gap,
}

/// In the outlines' unit: finite, and zero for no line.
#[derive(Clone, Copy, Deserialize)]
#[serde(try_from = "Sourced<f32>")]
struct Gap(f32);

impl TryFrom<Sourced<f32>> for Gap {
    type Error = String;
    fn try_from(Sourced(gap): Sourced<f32>) -> Result<Self, String> {
        if gap.is_finite() && gap >= 0.0 {
            Ok(Self(gap))
        } else {
            Err(format!("gap: {gap} must be finite and not negative"))
        }
    }
}

/// A kind of round, cut open.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Icon {
    of: IconOf,
    shapes: Sourced<Vec<Shape>>,
}

/// The rounds an icon stands for, by nothing but their data.
#[derive(Clone, PartialEq, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct IconOf {
    round_type: String,
    bursts: bool,
    traced: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Shape {
    part: Part,
    outlines: Vec<Outline>,
}

impl Paints {
    fn of(&self, part: Part) -> &Paint {
        match part {
            Part::Shell => &self.shell,
            Part::Cap => &self.cap,
            Part::Steel => &self.steel,
            Part::Filler => &self.filler,
            Part::Fuze => &self.fuze,
            Part::Plug => &self.plug,
            Part::Band => &self.band,
            Part::Tracer => &self.tracer,
        }
    }
}

impl IconOf {
    fn round(facts: &RoundFacts) -> Self {
        Self {
            round_type: facts.round_type.clone(),
            bursts: facts.burst.is_some(),
            traced: facts.effects.ember.is_some() || facts.effects.streak.is_some(),
        }
    }
}

impl RoundIcons {
    fn shipped() -> &'static Self {
        static SHIPPED: LazyLock<RoundIcons> = LazyLock::new(|| {
            RoundIcons::parse(include_str!("../../assets/ui/round_icons.ron"))
                .unwrap_or_else(|error| panic!("{error}"))
        });
        &SHIPPED
    }

    fn parse(text: &str) -> Result<Self, String> {
        let table: Self = from_shipped_str(FILE, text)?;
        for (at, icon) in table.icons.iter().enumerate() {
            if table.icons[..at].iter().any(|other| other.of == icon.of) {
                return Err(format!("{FILE}: icons: {:?} is drawn twice", icon.of));
            }
        }
        let drawn = |corners: &Outline| {
            corners.len() >= 3 && corners.iter().all(|corner| corner.is_finite())
        };
        let shapes = table.icons.iter().flat_map(|icon| &icon.shapes.0);
        let mut outlines = (shapes.flat_map(|shape| &shape.outlines)).chain([&table.ready_shell.0]);
        if let Some(outline) = outlines.find(|outline| !drawn(outline)) {
            return Err(format!(
                "{FILE}: an outline needs three finite corners or more, not {outline:?}"
            ));
        }
        drop(outlines);
        Ok(table)
    }

    /// The icon of the shipped round keyed `key`.
    fn icon(&self, key: &str) -> Result<&Icon, String> {
        let facts = RoundRegistry::shipped()
            .get(key)
            .map_err(|error| error.to_string())?;
        let wanted = IconOf::round(&facts);
        (self.icons.iter().find(|icon| icon.of == wanted))
            .ok_or_else(|| format!("{FILE}: icons has no {wanted:?}, which the round {key:?} is"))
    }
}

/// Why the round keyed `key` cannot be shown on a card, if it cannot.
pub(super) fn check(key: &str) -> Result<(), String> {
    RoundIcons::shipped().icon(key).map(|_| ())
}

/// The picture of the round keyed `key` for `scale` physical pixels to a UI pixel, and its size in UI
/// pixels.
pub(crate) fn icon(key: &str, scale: f32) -> (Image, Vec2) {
    let table = RoundIcons::shipped();
    let icon = table
        .icon(key)
        .expect("the plugin checks every shipped round that a card shows");
    (table.drawn(icon, scale), look::get().card.icon_px.0)
}

/// What a card is drawn with, painted for one size of pixel.
#[derive(Resource)]
pub(super) struct Pictures {
    /// Physical pixels to a UI pixel.
    pub(super) scale: f32,
    /// Of a kind of shell, by its round's key.
    pub(super) kinds: HashMap<String, Handle<Image>>,
    /// A ready shell, and its empty place.
    pub(super) shell: [Handle<Image>; 2],
    /// The mark over the kind in the gun, and over the next.
    pub(super) mark: [Handle<Image>; 2],
}

/// The room round a shape for its dark rim, in UI pixels on every side.
fn rim_room() -> f32 {
    look::get().rim_px.0.ceil()
}

impl Pictures {
    pub(super) fn painted<'a>(
        rounds: impl Iterator<Item = &'a str>,
        scale: f32,
        images: &mut Assets<Image>,
    ) -> Self {
        let table = RoundIcons::shipped();
        let mut kinds = HashMap::new();
        for key in rounds {
            (kinds.entry(key.to_owned())).or_insert_with(|| images.add(icon(key, scale).0));
        }
        Self {
            scale,
            kinds,
            shell: [true, false].map(|full| images.add(table.ready(full, scale))),
            mark: [true, false].map(|full| images.add(mark(full, scale))),
        }
    }

    /// A ready shell's picture, in UI pixels: whole pixels of the screen, so that every shell of a
    /// pile is drawn alike wherever it lies.
    pub(super) fn shell_size(&self) -> Vec2 {
        (shell_room() * self.scale).ceil() / self.scale
    }
}

/// From a ready shell's middle to its tip and its side, in UI pixels.
fn shell_reach() -> Vec2 {
    let corners = &RoundIcons::shipped().ready_shell.0;
    (corners.iter()).fold(Vec2::ZERO, |reach, corner| reach.max(corner.abs()))
}

pub(super) fn shell_half_length() -> f32 {
    shell_reach().x
}

/// A ready shell with its rim, in UI pixels.
fn shell_room() -> Vec2 {
    2.0 * (shell_reach() + rim_room())
}

/// A mark's picture, in UI pixels.
pub(super) fn mark_size() -> Vec2 {
    look::get().card.mark_px.0 + 2.0 * rim_room()
}

impl RoundIcons {
    fn drawn(&self, icon: &Icon, scale: f32) -> Image {
        let look = &look::get().card;
        let unit = look.icon_unit_px.0 * scale;
        let blur = look.icon_shade_px.0 * scale;
        picture(look.icon_px.0 * scale, |at| {
            let (mut ink, mut nearest) = (Ink::CLEAR, f32::INFINITY);
            for shape in &icon.shapes.0 {
                let paint = self.paint.of(shape.part);
                let off = distance(at / unit, &shape.outlines) * unit;
                nearest = nearest.min(off);
                ink = ink
                    .cleared(cover(off - paint.gap.0 * unit / 2.0))
                    .under(paint.srgb.0, cover(off));
            }
            // The logistic curve stands in for a blurred edge's: within a hundredth of it.
            let shade = look.icon_shade.0 / (1.0 + (1.7 * nearest / blur).exp());
            Ink::CLEAR.under(Vec3::ZERO, shade).beneath(ink)
        })
    }

    fn ready(&self, full: bool, scale: f32) -> Image {
        let look = look::get();
        let edge = (!full).then_some((look.edge_px.0, look.empty.0));
        shape(shell_room(), &self.ready_shell.0, edge, scale)
    }
}

/// A triangle standing on its tip.
fn mark(full: bool, scale: f32) -> Image {
    let look = &look::get().card;
    let corners = [(-0.5, -0.5), (0.5, -0.5), (0.0, 0.5)];
    let corners = corners.map(|(x, y)| Vec2::new(x, y) * look.mark_px.0);
    let edge = (!full).then_some((look.mark_edge_px.0, 1.0));
    shape(mark_size(), &corners, edge, scale)
}

/// A shape in one colour with a dark rim: whole, or only an `edge` this wide (UI pixels) and this
/// opaque.
fn shape(size: Vec2, corners: &[Vec2], edge: Option<(f32, f32)>, scale: f32) -> Image {
    let look = look::get();
    let white = super::ink(1.0).to_srgba().to_vec3();
    picture(size * scale, |at| {
        let off = distance(at / scale, [corners]) * scale;
        let along = |width: f32| cover(off.abs() - width * scale / 2.0);
        let rim = Ink::CLEAR.under(Vec3::ZERO, look.rim.0 * along(2.0 * look.rim_px.0));
        let ink = edge.map_or(cover(off), |(width, tone)| tone * along(width));
        rim.under(white, ink)
    })
}

/// A picture of `size` pixels, rounded up, each as `paint` gives it for its place from the middle.
fn picture(size: Vec2, paint: impl Fn(Vec2) -> Ink) -> Image {
    let size = size.ceil();
    let (width, height) = (size.x as u32, size.y as u32);
    let place = |x: u32, y: u32| Vec2::new(x as f32, y as f32) + 0.5 - size / 2.0;
    let pixels = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .flat_map(|(x, y)| paint(place(x, y)).bytes())
        .collect();
    Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// One pixel's colour, its channels multiplied by its opacity.
#[derive(Clone, Copy)]
struct Ink(Vec4);

impl Ink {
    const CLEAR: Self = Self(Vec4::ZERO);

    fn cleared(self, share: f32) -> Self {
        Self(self.0 * (1.0 - share))
    }

    /// This with `over` laid on it.
    fn beneath(self, over: Self) -> Self {
        Self(over.0 + self.0 * (1.0 - over.0.w))
    }

    /// This with `srgb` laid on it, as opaque as `share`.
    fn under(self, srgb: Vec3, share: f32) -> Self {
        self.beneath(Self(srgb.extend(1.0) * share))
    }

    fn bytes(self) -> [u8; 4] {
        let Vec4 { w: opacity, .. } = self.0;
        // A clear pixel has no colour to tell.
        let colour = self.0.truncate() / opacity.max(f32::MIN_POSITIVE);
        colour
            .extend(opacity)
            .to_array()
            .map(|channel| (channel * 255.0).round() as u8)
    }
}

/// How much of a pixel lies in a shape whose edge is `off` pixels away, negative within it.
fn cover(off: f32) -> f32 {
    (0.5 - off).clamp(0.0, 1.0)
}

/// How far `at` lies from the nearest of these outlines, negative where an odd number holds it.
fn distance<'a, O: AsRef<[Vec2]> + 'a + ?Sized>(
    at: Vec2,
    outlines: impl IntoIterator<Item = &'a O>,
) -> f32 {
    let (mut nearest, mut within) = (f32::INFINITY, false);
    for outline in outlines {
        let corners = outline.as_ref();
        let ends = corners.iter().zip(corners.iter().cycle().skip(1));
        for (&a, &b) in ends {
            let along = b - a;
            let share = ((at - a).dot(along) / along.length_squared()).clamp(0.0, 1.0);
            nearest = nearest.min(at.distance(a + along * share));
            // The side a ray to the right of `at` crosses.
            if (a.y > at.y) != (b.y > at.y) && at.x < a.x + along.x * (at.y - a.y) / along.y {
                within = !within;
            }
        }
    }
    if within { -nearest } else { nearest }
}

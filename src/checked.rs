//! Numbers that not every value fits, each a type that checks itself where it is read. Inside its
//! label, `Sourced<Positive>`, a number out of its domain is refused by the file's name, the line and
//! the column ([`crate::provenance::from_shipped_str`]).

use bevy::math::{Dir3, Vec2, Vec3, Vec4};
use serde::Deserialize;

/// The unit beside each number keeps its making to this file, so one in play has been checked.
macro_rules! checked {
    ($($(#[$doc:meta])* $name:ident: $holds:expr, $must:literal;)+) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
        #[serde(try_from = "f32")]
        pub(crate) struct $name(pub(crate) f32, ());

        impl TryFrom<f32> for $name {
            type Error = &'static str;

            fn try_from(number: f32) -> Result<Self, Self::Error> {
                let holds: fn(f32) -> bool = $holds;
                holds(number).then_some(Self(number, ())).ok_or($must)
            }
        }
    )+};
}

checked! {
    Finite: f32::is_finite, "must be finite";
    Positive: |number| number.is_finite() && number > 0.0, "must be finite and above zero";
    Amount: |number| number.is_finite() && number >= 0.0, "must be finite and 0 or more";
    Share: |number| (0.0..=1.0).contains(&number), "a share is from 0 to 1";
    /// A share that is never nothing.
    Fraction: |number| number > 0.0 && number <= 1.0, "a fraction is above 0, and 1 at most";
    /// A part of a whole, and never all of it.
    Part: |number| (0.0..1.0).contains(&number), "a part is 0 or more, and under 1";
}

/// A number of a test's own.
#[cfg(test)]
pub(crate) fn of<T: TryFrom<f32, Error = &'static str>>(number: f32) -> T {
    number.try_into().unwrap()
}

/// Two numbers above zero.
#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(from = "(Positive, Positive)")]
pub(crate) struct Positives(pub(crate) Vec2, ());

impl From<(Positive, Positive)> for Positives {
    fn from((one, other): (Positive, Positive)) -> Self {
        Self(Vec2::new(one.0, other.0), ())
    }
}

/// One to four numbers that a shader reads together, the rest of the four 0.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(try_from = "Vec<f32>")]
pub(crate) struct Lane(pub(crate) Vec4, ());

impl TryFrom<Vec<f32>> for Lane {
    type Error = &'static str;

    fn try_from(numbers: Vec<f32>) -> Result<Self, Self::Error> {
        let fits = (1..=4).contains(&numbers.len()) && numbers.iter().all(|one| one.is_finite());
        let at = |place: usize| numbers.get(place).copied().unwrap_or(0.0);
        fits.then(|| Self(Vec4::from_array(std::array::from_fn(at)), ()))
            .ok_or("a lane is one to four finite numbers")
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(try_from = "(f32, f32)")]
pub(crate) struct Span {
    pub(crate) low: f32,
    pub(crate) high: f32,
    _checked: (),
}

impl Span {
    pub(crate) fn holds(self, number: f32) -> bool {
        (self.low..=self.high).contains(&number)
    }
}

impl TryFrom<(f32, f32)> for Span {
    type Error = &'static str;

    fn try_from((low, high): (f32, f32)) -> Result<Self, Self::Error> {
        (low.is_finite() && high.is_finite() && low < high)
            .then_some(Self {
                low,
                high,
                _checked: (),
            })
            .ok_or("a span is two finite numbers, the lower first")
    }
}

/// An albedo, linear Rec.709, or what is left of one: a share of the light, a channel each.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(from = "(Share, Share, Share)")]
pub(crate) struct Albedo(pub(crate) Vec3, ());

impl From<(Share, Share, Share)> for Albedo {
    fn from((r, g, b): (Share, Share, Share)) -> Self {
        Self(Vec3::new(r.0, g.0, b.0), ())
    }
}

/// Light of a colour, linear Rec.709.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(try_from = "(f32, f32, f32)")]
pub(crate) struct Tint(pub(crate) Vec3, ());

impl TryFrom<(f32, f32, f32)> for Tint {
    type Error = &'static str;

    fn try_from((r, g, b): (f32, f32, f32)) -> Result<Self, Self::Error> {
        let light = Vec3::new(r, g, b);
        (light.is_finite() && light.min_element() >= 0.0)
            .then_some(Self(light, ()))
            .ok_or("a colour is three finite amounts of light, none below zero")
    }
}

/// A direction, of any length above zero.
#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(try_from = "(f32, f32, f32)")]
pub(crate) struct Toward(pub(crate) Dir3, ());

impl TryFrom<(f32, f32, f32)> for Toward {
    type Error = &'static str;

    fn try_from((x, y, z): (f32, f32, f32)) -> Result<Self, Self::Error> {
        Dir3::from_xyz(x, y, z)
            .map(|direction| Self(direction, ()))
            .map_err(|_| "a direction is three finite numbers, not all zero")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provenance::{Sourced, from_shipped_str};

    /// A number no law can take stops the load and is found by its line. Let through, it is a NaN
    /// in play. Mutants: an end of a domain moved in or out, a check that lets a NaN by.
    #[test]
    fn a_number_out_of_its_domain_is_refused_where_it_stands() {
        fn loads<T: for<'de> Deserialize<'de>>(numbers: &[&str]) -> Vec<bool> {
            let load = |number: &&str| ron::de::from_str::<T>(number).is_ok();
            numbers.iter().map(load).collect()
        }
        let numbers = ["-0.1", "0.0", "0.5", "1.0", "1.1", "inf", "NaN"];
        let (yes, no) = (true, false);
        assert_eq!(loads::<Finite>(&numbers), [yes, yes, yes, yes, yes, no, no]);
        assert_eq!(loads::<Positive>(&numbers), [no, no, yes, yes, yes, no, no]);
        assert_eq!(loads::<Amount>(&numbers), [no, yes, yes, yes, yes, no, no]);
        assert_eq!(loads::<Share>(&numbers), [no, yes, yes, yes, no, no, no]);
        assert_eq!(loads::<Fraction>(&numbers), [no, no, yes, yes, no, no, no]);
        assert_eq!(loads::<Part>(&numbers), [no, yes, yes, no, no, no, no]);
        let spans = ["(-1.0, 1.0)", "(1.0, 1.0)", "(0.0, inf)", "(NaN, 1.0)"];
        assert_eq!(loads::<Span>(&spans), [yes, no, no, no]);
        let tints = ["(0.0, 1.0, 2.0)", "(0.0, -0.1, 0.0)", "(0.0, 0.0, inf)"];
        assert_eq!(loads::<Tint>(&tints), [yes, no, no]);
        let directions = ["(0.0, -2.0, 0.0)", "(0.0, 0.0, 0.0)", "(0.0, 1.0, NaN)"];
        assert_eq!(loads::<Toward>(&directions), [yes, no, no]);

        let text = "(\n    1.0,\n    (0.0, Unit(\"a scale\")),\n)";
        let error = from_shipped_str::<(f32, Sourced<Positive>)>("numbers.ron", text).unwrap_err();
        assert!(error.starts_with("numbers.ron: 3:"), "{error}");
        assert!(error.contains("above zero"), "{error}");
    }
}

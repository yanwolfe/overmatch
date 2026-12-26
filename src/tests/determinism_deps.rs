//! Dependency-graph determinism tripwire.
//!
//! THE MECHANISM THIS GUARDS: the deterministic belt sim runs the same f32 arithmetic on every
//! peer, and that only holds while every math crate in the sim's float path compiles to SCALAR
//! IEEE operations. glam's SIMD backends re-associate dot products (4-lane horizontal adds), and
//! parry's raycasts ride on glam through its math shim — parry ≤ 0.29's raycasts were measurably
//! not cross-platform reproducible for exactly this reason (SIMD dot-product non-associativity;
//! parry 0.29 changelog). Our fix is the `scalar-math` feature pinned on glam in Cargo.toml —
//! but cargo features only UNIFY within one package instance: if a dependency bump ever splits
//! glam into two versions, the instance parry/bevy compile against silently stops receiving our
//! scalar pin, and the sim desyncs across platforms with no compile error at all. The pin is held
//! here; that the built graph holds one glam is `deny.toml`'s (`[bans] deny`), which reads the graph
//! as built, where `Cargo.lock` also lists every glam a feature nobody turns on would bring.

use std::path::Path;

/// Cargo.toml must keep the `scalar-math` feature on its glam dependency.
#[test]
fn cargo_toml_still_pins_glam_scalar_math() {
    let manifest =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
            .expect("Cargo.toml");
    let glam_line = manifest
        .lines()
        .find(|line| line.trim_start().starts_with("glam"))
        .expect("Cargo.toml must declare the glam dependency (the scalar-math pin)");
    assert!(
        glam_line.contains("scalar-math"),
        "glam's `scalar-math` feature is gone from Cargo.toml — glam's SIMD backends \
         re-associate dot products and the deterministic sim (and parry's raycasts, which \
         feature-unify into this same glam instance) desync across platforms: {glam_line}"
    );
}

"""hook.py: throwaway, never merged. Lets the video game's offline start fell a house by itself and tell what its loose bricks cost, for a picture (game state only)."""
import re
p = "src/lib.rs"; s = open(p).read()
for a, b in (("        dev_capture::offline_wall_plugin,\n", "        dev_capture::offline_wall_plugin,\n        probe_fell::plugin,\n"), ("\npub mod dev_capture;\n", "\npub mod dev_capture;\nmod probe_fell;\n")):
    assert s.count(a) == 1, (a, s.count(a)); s = s.replace(a, b)
open(p, "w").write(s)
p = "src/construction/view/crumbs.rs"; s = open(p).read()
new = "\nmod loose;\n" in s
def put(a, b):
    global s
    assert s.count(a) == 1, (a, s.count(a)); s = s.replace(a, b)
put("    let rubble = &mut *rubble;\n    if rubble.generation", "    let _spent = ProbeSpent(std::time::Instant::now());\n    let rubble = &mut *rubble;\n    if rubble.generation")
put("    matter::look(); // Its data is refused before play.\n    app.", "    matter::look(); // Its data is refused before play.\n    app.add_systems(PostUpdate, (probe_crush, probe_tell.after(draw::upload))).")
if new:
    put("            return Push::under(", "            info!(\"PROBE by track {} at {middle}\", crushed.source.of.1);\n            return Push::under(")
    put("            None => Push::landing(", "            None => { info!(\"PROBE by landing {} at {middle} {:.2} m/s {:.3} m3\", crushed.source.of.1, left.length(), breaks.m3); Push::landing(")
    put("left.length()),\n        }", "left.length()) }\n        }")
    put("            Some((closes, site, c)) => {\n", "            Some((closes, site, c)) => {\n                info!(\"PROBE by blow {} at {middle} {closes:.2} m/s {:.3} m3\", crushed.source.of.1, breaks.m3);\n")
COUNT = """
    let crumbs = &rubble.crumbs;
    let (bits, flying) = (crumbs.count(), crumbs.flying());
    let near = crumbs.all.iter().filter(|crumb| !matches!(crumb.place, Place::Lost) && crumb.record.is_some_and(|at| crumbs.records.near(at))).count();
    let far = crumbs.all.iter().filter(|crumb| !matches!(crumb.place, Place::Lost) && crumb.record.is_some_and(|at| !crumbs.records.near(at))).count();
    let (near_draws, far_draws) = (batches.iter().filter(|(mesh, _, seen)| **seen != Visibility::Hidden && crumbs.near_mesh.as_ref() == Some(&mesh.0)).count(), 0);
    let _ = (near_draws, far_draws);
    let triangles = near * forms::NEAR + far * forms::FAR;
""" if False else ("""
    let crumbs = &rubble.crumbs;
    let (bits, flying) = (crumbs.count(), crumbs.flying());
    let of = |want: bool| crumbs.all.iter().filter(|crumb| !matches!(crumb.place, Place::Lost) && crumb.record.is_some_and(|at| crumbs.records.near(at) == want)).count();
    let (near, far) = (of(true), of(false));
    let triangles = near * forms::NEAR + far * forms::FAR;
""" if new else """
    let crumbs = &rubble.crumbs.all;
    let bits = crumbs.iter().filter(|crumb| !matches!(crumb.place, Place::Lost)).count();
    let flying = crumbs.iter().filter(|crumb| matches!(crumb.place, Place::Air(_) | Place::Out(_))).count();
    let (near, far) = (bits.min(CAPACITY), 0);
    let triangles = near * 12;
""")
import os
if os.environ.get("PROBE_US"):
    i = s.index("    rubble.move_bodies(step"); j = s.index(";\n", i) + 2
    s = s[:i] + "    let _t0 = std::time::Instant::now();\n" + s[i:j] + "    let _t1 = _t0.elapsed().as_micros();\n" + s[j:]
    i = s.index("    rubble.stir(step"); j = s.index(";\n", i) + 2
    s = s[:i] + s[i:j] + "    let _t2 = _t0.elapsed().as_micros() - _t1;\n    info!(\"PROBE us {:.3} all {} bodies {_t1} stir {_t2} flying {} moving {}\", time.elapsed_secs(), _spent.0.elapsed().as_micros(), " + ("rubble.crumbs.flying()" if new else "rubble.crumbs.all.iter().filter(|crumb| matches!(crumb.place, Place::Air(_) | Place::Out(_))).count()") + ", rubble.bodies.moving());\n" + s[j:]
if os.environ.get("PROBE_US") and new:
    names = ["take_apart", "patter", "lay_bed", "follow_chunks", "follow_tanks", "lift", "knock_out"]
    d = s.index("fn drive(")
    for n, name in enumerate(names):
        if f"rubble.{name}(" not in s: continue
        i = s.index(f"rubble.{name}(", d); j = s.index(");\n", i) + 3
        s = s[:i] + "{ let _t = std::time::Instant::now(); " + s[i:j] + f" _tt[{n}] += _t.elapsed().as_micros(); }}\n" + s[j:]
    put("    let _t0 = std::time::Instant::now();\n", "    if broken > 0 { info!(\"PROBE parts {:.3} broken {broken} take {} patter {} bed {} chunks {} tanks {} lift {}\", time.elapsed_secs(), _tt[0], _tt[1], _tt[2], _tt[3], _tt[4], _tt[5]); }\n    let _t0 = std::time::Instant::now();\n")
    put("    let _spent = ProbeSpent(std::time::Instant::now());\n", "    let _spent = ProbeSpent(std::time::Instant::now());\n    let mut _tt = [0_u128; 7];\n")
    if "    rubble.review(budget);\n}" in s: put("    rubble.review(budget);\n}", "    let _t = std::time::Instant::now();\n    rubble.review(budget);\n    info!(\"PROBE review {} of {}\", _t.elapsed().as_micros(), rubble.crumbs.count());\n}")
    put("    rubble.bodies.make_room();\n", """    if time.elapsed_secs() > 20.0 && rubble.frame % 120 == 0 {
        for crumb in rubble.crumbs.all.iter().filter(|crumb| matches!(crumb.place, Place::Air(_))).take(12) {
            let near: Vec<String> = rubble.sites.iter().flat_map(|site| (0..site.spheres.len()).filter(move |&c| !site.gone(c)).map(move |c| (site, c))).filter_map(|(site, c)| {
                let (gap, normal) = site.nearest(c, crumb.at);
                (gap < 0.15).then(|| format!("{c} gap {gap:.3} up {:.2} moved {}", normal.y, site.chunk_moved(c, step.now)))
            }).collect();
            info!("PROBE stuck {:.2} at {:.2?} over {:.3} half {:.3?} {:?} {:.3?} near {near:?}", time.elapsed_secs(), crumb.at.to_array(), crumb.at.y - rubble.fine.floor(terrain).height_at(crumb.at.xz()), crumb.half.to_array(), crumb.cut, crumb.place);
        }
    }
    rubble.bodies.make_room();
""")
    put("    for (shown, breakage, matter, site) in broke {\n", "    let broken = broke.len();\n    for (shown, breakage, matter, site) in broke {\n")
if new:
    put("\n    let budget = matter::budget(detail);\n", "\n    let detail = if std::env::var_os(\"PROBE_LOW\").is_some() { RubbleDetail::Low } else { detail };\n    let budget = matter::budget(detail);\n")
TELL = """
struct ProbeSpent(std::time::Instant);
static PROBE_US: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
impl Drop for ProbeSpent {
    fn drop(&mut self) {
        PROBE_US.store(self.0.elapsed().as_micros() as u64, std::sync::atomic::Ordering::Relaxed);
    }
}
fn probe_crush(time: Res<Time>, mut breaks: MessageReader<BreakShown>) {
    for shown in breaks.read() {
        if let Broke::Chunk(c, lay, ..) = &shown.broke {
            info!("PROBE crush {:.4} {c} {:.3} {:.3} {:.3}", time.elapsed_secs(), lay.translation.x, lay.translation.y, lay.translation.z);
        }
    }
}
fn probe_tell(time: Res<Time>, rubble: Res<Rubble>, batches: Query<(&Mesh3d, &MeshMaterial3d<CrumbMaterial>, &Visibility), With<bevy::camera::primitives::Aabb>>, mounds: Query<&MeshMaterial3d<MoundMaterial>>, tanks: Query<&Transform, With<Tank>>, mut last: Local<i32>) {
    let tenth = (time.elapsed_secs() * 10.0) as i32;
    if tenth == *last { return; }
    *last = tenth;
COUNT
    let draws = batches.iter().filter(|(.., seen)| **seen != Visibility::Hidden).count();
    let (bodies, moving) = (rubble.bodies.all.len(), rubble.bodies.moving());
    let halves = rubble.bodies.all.iter().filter(|body| body.half.is_some()).count();
    let us = PROBE_US.load(std::sync::atomic::Ordering::Relaxed);
    let tank = tanks.iter().next().map_or(Vec3::ZERO, |pose| pose.translation);
    info!("PROBE frame {:.3} bits {bits} flying {flying} near {near} far {far} triangles {triangles} draws {draws} bodies {bodies} moving {moving} halves {halves} mounds {} us {us} tank {:.2} {:.2}", time.elapsed_secs(), mounds.iter().count(), tank.x, tank.z);
}
""".replace("COUNT\n", COUNT)
i = s.index("#[cfg(test)]\nmod tests"); s = s[:i] + TELL + "\n" + s[i:]
open(p, "w").write(s)

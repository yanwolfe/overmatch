# Instrument, second round: T4's mutant end to end, and T7's fixture strengthened under a knob.
# Applied on top of mutants2.py's result; never committed.
p='src/avian_ext/load_path.rs'
s=open(p).read()

def rep(old, new, count=1):
    global s
    assert s.count(old)==count, (old, s.count(old))
    s=s.replace(old,new)

# T4 (iii) end to end: the law's form below zero reaches the walk, which reads any nonzero force.
rep("""        bears |= force > 0.0;""", """        bears |= if mutant("unclamped_walk") {
            force != 0.0
        } else {
            force > 0.0
        };""")
rep("""        let force = if mutant("unclamped") && law.bears(contact.penetration) {""",
    """        let force = if (mutant("unclamped") || mutant("unclamped_walk"))
            && law.bears(contact.penetration)
        {""")
rep("""                        if law > 0.0 {
                            let arm""", """                        if law > 0.0 || (mutant("unclamped_walk") && law != 0.0) {
                            let arm""")
open(p,'w').write(s)

p='src/headless_test/track_scorecard.rs'
s=open(p).read()
rep("""    let upper = bed.spawn_piece(station + Vec3::Y * 1.5 * brick.y, brick);
    let bodies = [bed.tank, lower[0], lower[1], upper];""", """    let upper = bed.spawn_piece(station + Vec3::Y * 1.5 * brick.y, brick);
    let mut bodies = vec![bed.tank, lower[0], lower[1], upper];
    // Instrument: a row of such pairs along the run, each pair under an upper brick.
    let pairs: i32 = std::env::var("T7_PAIRS").map_or(0, |n| n.parse().expect("pairs"));
    for pair in 1..=pairs {
        for sign in [-1.0_f32, 1.0] {
            let along = station + Vec3::Z * sign * 0.3 * pair as f32;
            for end in [-1.0, 1.0] {
                let center = along + Vec3::new(0.0, brick.y / 2.0, end * 0.09);
                bodies.push(bed.spawn_piece(center, across));
            }
            bodies.push(bed.spawn_piece(along + Vec3::Y * 1.5 * brick.y, brick));
        }
    }""")
open(p,'w').write(s)
print("ok")

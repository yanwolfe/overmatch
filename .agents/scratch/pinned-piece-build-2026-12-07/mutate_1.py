# Instrument: every named mutant behind LP_MUTANT, one build for all red runs. Never committed:
# the originals are copied to tmp/ first and restored after the runs.
p='src/avian_ext/load_path.rs'
s=open(p).read()

def rep(old, new, count=1):
    global s
    assert s.count(old)==count, (old, s.count(old))
    s=s.replace(old,new)

rep("""/// A dynamic body in this step's solver, by its solver index.
type Body = u32;""", """/// Instrument: the mutant `LP_MUTANT` names.
pub(super) fn mutant(name: &str) -> bool {
    std::env::var("LP_MUTANT").is_ok_and(|value| value == name)
}

/// A dynamic body in this step's solver, by its solver index.
type Body = u32;""")

# T6: a delivery into a settled tank.
rep("""                && this == body
                && !is_end(other)
                && outward.dot(direction) > 0.0""", """                && this == body
                && (mutant("reach_ends") || !is_end(other))
                && outward.dot(direction) > 0.0""")

# T4 (ii): the release root left unwalked.
rep("""    let released: Vec<(Body, DVec3)> = (walked.iter())
        .filter(|&&body| !is_end(body) && !directions.contains_key(&body))""", """    let released: Vec<(Body, DVec3)> = (walked.iter())
        .filter(|_| !mutant("release_unwalked"))
        .filter(|&&body| !is_end(body) && !directions.contains_key(&body))""")

# T6: Walked keeping a release root.
rep("""    let mut walk = Walk {
        path,
        walked: reached,
        ..default()
    };""", """    let walked = if mutant("walked_path") {
        path.clone()
    } else {
        reached
    };
    let mut walk = Walk {
        path,
        walked,
        ..default()
    };""")

# T6: a skip for the panic.
rep("""            (_, Side::Unsolved(other)) => panic!(""", """            (_, Side::Unsolved(_)) if mutant("skip_unsolved") => Kind::Prepared,
            (_, Side::Unsolved(other)) => panic!(""")

# T5: the law's force at the box's centre.
rep("""                        if law > 0.0 {
                            rests.push(Rest {
                                arm,""", """                        if law > 0.0 {
                            let arm = if mutant("law_centre") { DVec3::ZERO } else { arm };
                            rests.push(Rest {
                                arm,""")

# T5: a rest's cone at the other face's mu (the run's).
rep("""                Kind::Rest | Kind::RestOn(_) => {
                    for (index, point) in link.touch.points.iter().enumerate() {
                        rests.push(Rest {
                            arm: point.anchors[link.side],
                            normal: link.push(),
                            mu: link.touch.mu,
                            law: None,
                        });""", """                Kind::Rest | Kind::RestOn(_) => {
                    let law_mu = (links.iter())
                        .find(|link| matches!(link.kind, Kind::Law(_)))
                        .map(|link| link.touch.mu);
                    for (index, point) in link.touch.points.iter().enumerate() {
                        rests.push(Rest {
                            arm: point.anchors[link.side],
                            normal: link.push(),
                            mu: match law_mu {
                                Some(mu) if mutant("other_mu") => mu,
                                _ => link.touch.mu,
                            },
                            law: None,
                        });""")

# T1: bear's body emptied.
rep("""    let started = Instant::now();
    if sources.sources.is_empty() && walked.0.is_empty() {""", """    let started = Instant::now();
    if mutant("bear_emptied") {
        *walks = Walks::default();
        return;
    }
    if sources.sources.is_empty() && walked.0.is_empty() {""")

# T4 (i): the predictor fed last step's points.
rep("""    let pressed: Vec<Pressed> = (sources.sources.iter())
        .filter_map(|source| resolve(&step, source, &slots))
        .collect();""", """    let mut pressed: Vec<Pressed> = (sources.sources.iter())
        .filter_map(|source| resolve(&step, source, &slots))
        .collect();
    if mutant("last_points") {
        static LAST: std::sync::Mutex<Vec<SmallVec<[(DVec3, f64); 4]>>> =
            std::sync::Mutex::new(Vec::new());
        let mut last = LAST.lock().expect("instrument");
        let now: Vec<_> = pressed.iter().map(|p| p.points.clone()).collect();
        for (p, old) in pressed.iter_mut().zip(last.iter()) {
            if old.len() == p.points.len() {
                p.points = old.clone();
            }
        }
        *last = now;
    }""")

# T3: N_L left out.
rep("""            loaded: point.loaded.map(|loaded| loaded as f32),""", """            loaded: point
                .loaded
                .map(|loaded| if mutant("nl_out") { 0.0 } else { loaded as f32 }),""")

# T2: (a) written on every prepared point, its load its prepared impulse.
rep("""    walked.0 = next;
    apply(&mut constraints.colors, writes, avian.gravity.0.length());""", """    walked.0 = next;
    if mutant("warm_all") {
        for color in constraints.colors.iter_mut() {
            for c in color.contact_constraints.iter_mut() {
                for point in c.points.iter_mut() {
                    let load = point.normal_part.impulse / h;
                    soften(&mut point.normal_part, load, avian.gravity.0.length());
                }
            }
        }
    }
    apply(&mut constraints.colors, writes, avian.gravity.0.length(), h);""")

# T4 (iii): force unclamped.
rep("""        let force = law.force(contact.penetration, -point.normal_speed);""", """        let force = if mutant("unclamped") && law.bears(contact.penetration) {
            law.stiffness * (contact.penetration + law.rest) + law.damping * -point.normal_speed
        } else {
            law.force(contact.penetration, -point.normal_speed)
        };""")

# T3, T7: the reference read from the point's warm start; T4 (ii): rest friction left prepared.
rep("""fn apply(colors: &mut [GraphColor], writes: Vec<Write>, gravity: f32) {""",
    """fn apply(colors: &mut [GraphColor], writes: Vec<Write>, gravity: f32, h: f32) {""")
rep("""                let point = &mut c.points[write.point];
                point.normal_part.impulse = write.normal;
                if let Some(part) = &mut point.tangent_part {""", """                let point = &mut c.points[write.point];
                let prepared = point.normal_part.impulse;
                point.normal_part.impulse = write.normal;
                let keep = mutant("rest_friction") && write.loaded.is_some();
                if let Some(part) = &mut point.tangent_part
                    && !keep
                {""")
rep("""                if let Some(loaded) = write.loaded {
                    soften(&mut point.normal_part, loaded, gravity);
                }""", """                if let Some(loaded) = write.loaded {
                    let loaded = if mutant("ref_warm") { prepared / h } else { loaded };
                    soften(&mut point.normal_part, loaded, gravity);
                }""")
open(p,'w').write(s)

p='src/avian_ext/load_path/statics.rs'
s=open(p).read()
# T5: no slip rule.
rep("""                    if friction.length() <= rest.mu * normal {
                        continue;
                    }""", """                    if friction.length() <= rest.mu * normal || super::mutant("no_slip") {
                        continue;
                    }""")
open(p,'w').write(s)
print("ok")

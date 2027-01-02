use super::*;

/// Every recorded scenario, by name, name-sorted.
fn records() -> Vec<(String, PenetrationReport)> {
    let dir = crate::assets::asset_root().join("dev/pen_cam");
    let mut out: Vec<(String, PenetrationReport)> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension().is_some_and(|ext| ext == "ron")
                && path.file_name().is_some_and(|name| name != "scenarios.ron")
        })
        .map(|path| {
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            (name, PenetrationReport::load(&path).unwrap())
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    assert!(!out.is_empty(), "no recorded scenario in {}", dir.display());
    out
}

/// The vocabulary of every vehicle the recorded scenarios name.
fn vocabulary(records: &[(String, PenetrationReport)]) -> ShotVocabulary {
    let mut names: Vec<&str> = records
        .iter()
        .filter_map(|(_, report)| report.vehicle.as_deref())
        .collect();
    names.sort();
    names.dedup();
    let kinds = crate::kind::shipped();
    crate::kind::shot_vocabulary(names.into_iter().map(|name| kinds.named(name).unwrap()))
}

/// Fixture identities: the shooter combatant 7, the struck combatant 9 in its second life.
fn recorded(report: &PenetrationReport) -> RecordedShot {
    RecordedShot {
        life: Some(TankLife {
            combatant: CombatantId(9),
            life: CombatantLife(1),
        }),
        shot: Some(ShotId {
            combatant: CombatantId(7),
            weapon: 0,
            fire_tick: 1200,
        }),
        encounter: 0,
        contact_tick: 1201,
        completion_tick: 1203,
        outcome: Some(0),
        hull: Some((
            Vec3::new(12.3456, 0.8, -40.25),
            Quat::from_rotation_y(0.7) * Quat::from_rotation_x(0.05),
        )),
        report: report.clone(),
    }
}

/// The angle (rad) between `a` and `b`, in f64 by `atan2`: an f32 `acos` cannot tell apart angles
/// under 3.5e-4 rad, five times the octahedral bound.
fn angle(a: Vec3, b: Vec3) -> f32 {
    let (a, b) = (a.as_dvec3(), b.as_dvec3());
    a.cross(b).length().atan2(a.dot(b)) as f32
}

/// The angle (rad) of the rotation from `a` to `b`, in f64 as [`angle`].
fn rotation_angle(a: Quat, b: Quat) -> f32 {
    let d = a.as_dquat().inverse() * b.as_dquat();
    (2.0 * d.xyz().length().atan2(d.w.abs())) as f32
}

/// Half an f32 ulp of `value`, the most an f64-exact quantum loses on its way back to f32.
fn half_ulp(value: f32) -> f32 {
    (value.abs().max(f32::MIN_POSITIVE) * f32::EPSILON) * 0.5
}

#[track_caller]
fn assert_point(what: &str, decoded: [f32; 3], recorded: [f32; 3]) {
    for (d, r) in decoded.into_iter().zip(recorded) {
        assert!(
            (d - r).abs() <= 0.000_5 + half_ulp(r) + half_ulp(d),
            "{what}: {decoded:?} vs {recorded:?}"
        );
    }
}

#[track_caller]
fn assert_time(what: &str, decoded: f32, recorded: f32) {
    assert!(
        (decoded - recorded).abs() <= 0.5e-6 + half_ulp(recorded) + half_ulp(decoded),
        "{what}: {decoded} vs {recorded}"
    );
}

#[track_caller]
fn assert_direction(what: &str, decoded: [f32; 3], recorded: [f32; 3]) {
    let off = angle(Vec3::from(decoded), Vec3::from(recorded));
    assert!(
        off <= DIRECTION_BOUND,
        "{what}: {off} rad off ({decoded:?} vs {recorded:?})"
    );
}

/// `decoded` is `recorded` up to the quanta of the module's table, but for the shooter's name,
/// which no explanation carries.
fn assert_round_trip(name: &str, decoded: &PenetrationReport, recorded: &PenetrationReport) {
    assert_eq!(decoded.synthetic, recorded.synthetic, "{name}");
    assert_eq!(decoded.vehicle, recorded.vehicle, "{name}");
    assert_eq!(decoded.round, recorded.round, "{name}");
    assert_eq!(decoded.shooter, None, "{name}");
    assert_eq!(decoded.projectile, recorded.projectile, "{name}");
    assert_eq!(
        decoded.stance.open_blocks, recorded.stance.open_blocks,
        "{name}"
    );
    let barrels = |report: &PenetrationReport| -> Vec<String> {
        report.stance.recoil_m.keys().cloned().collect()
    };
    assert_eq!(barrels(decoded), barrels(recorded), "{name}");
    for (barrel, back) in &decoded.stance.recoil_m {
        let want = recorded.stance.recoil_m[barrel];
        assert!(
            (back - want).abs() <= 0.000_501,
            "{name}: {barrel} {back} vs {want}"
        );
    }
    let turn = std::f32::consts::PI / 65_536.0;
    for (servo, &deg) in &decoded.stance.servo_deg {
        let want = recorded.stance.servo_deg.get(servo).copied().unwrap_or(0.0);
        let off = (deg - want).to_radians().rem_euclid(std::f32::consts::TAU);
        let off = off.min(std::f32::consts::TAU - off);
        assert!(off <= turn * 1.01, "{name}: servo {servo} {deg} vs {want}");
    }
    assert!(
        recorded
            .stance
            .servo_deg
            .keys()
            .all(|servo| decoded.stance.servo_deg.contains_key(servo)),
        "{name}"
    );
    assert_point(name, decoded.origin, recorded.origin);
    assert_eq!(
        decoded.muzzle.is_some(),
        recorded.muzzle.is_some(),
        "{name}"
    );
    if let (Some(d), Some(r)) = (decoded.muzzle, recorded.muzzle) {
        assert_point(name, d, r);
    }

    let (d, r) = (&decoded.impact, &recorded.impact);
    assert_point(name, d.point, r.point);
    assert_direction(name, d.normal, r.normal);
    assert_direction(name, d.incoming, r.incoming);
    assert_eq!(d.verdict, r.verdict, "{name}");
    assert_eq!(
        d.incidence_deg.to_bits(),
        r.incidence_deg.to_bits(),
        "{name}: incidence {} vs {}",
        d.incidence_deg,
        r.incidence_deg
    );

    assert_eq!(decoded.plates.len(), recorded.plates.len(), "{name}");
    for (d, r) in decoded.plates.iter().zip(&recorded.plates) {
        assert_eq!(
            (&d.name, d.class, d.chord_mm, d.steel_equiv_mm, d.cost_mm),
            (&r.name, r.class, r.chord_mm, r.steel_equiv_mm, r.cost_mm),
            "{name}"
        );
        assert_time(name, d.t, r.t);
        assert_point(name, d.entry, r.entry);
        assert_eq!(d.exit.is_some(), r.exit.is_some(), "{name}");
        if let (Some(de), Some(re)) = (d.exit, r.exit) {
            assert_point(name, de, re);
        }
        assert!(
            (d.factor - r.factor).abs() <= 4.0 * f32::EPSILON * r.factor.abs(),
            "{name}: factor {} vs {}",
            d.factor,
            r.factor
        );
    }

    assert_eq!(decoded.ricochets.len(), recorded.ricochets.len(), "{name}");
    for (d, r) in decoded.ricochets.iter().zip(&recorded.ricochets) {
        assert_eq!(d.volume, r.volume, "{name}");
        assert_time(name, d.t, r.t);
        assert_point(name, d.point, r.point);
        assert_direction(name, d.normal, r.normal);
        assert_direction(name, d.incoming, r.incoming);
        assert_direction(name, d.outgoing, r.outgoing);
    }

    assert_eq!(decoded.path.len(), recorded.path.len(), "{name}");
    for (d, r) in decoded.path.iter().zip(&recorded.path) {
        assert_time(name, d.t, r.t);
        assert_point(name, d.point, r.point);
    }

    assert_eq!(decoded.spall.len(), recorded.spall.len(), "{name}");
    for (d, r) in decoded.spall.iter().zip(&recorded.spall) {
        assert_time(name, d.t, r.t);
        assert_point(name, d.origin, r.origin);
        assert_direction(name, d.axis, r.axis);
        assert_eq!((d.ratio, d.energy), (r.ratio, r.energy), "{name}");
    }

    assert_eq!(decoded.burst.is_some(), recorded.burst.is_some(), "{name}");
    if let (Some(d), Some(r)) = (&decoded.burst, &recorded.burst) {
        assert_time(name, d.t, r.t);
        assert_point(name, d.point, r.point);
        assert_eq!(
            (d.speed_mps, d.sideways_mps, d.nose_kg),
            (r.speed_mps, r.sideways_mps, r.nose_kg),
            "{name}"
        );
        assert_eq!(d.field.is_some(), r.field.is_some(), "{name}");
        if let (Some(df), Some(rf)) = (&d.field, &r.field) {
            assert_field(name, (d.point, df), (r.point, rf));
        }
    }

    match (&decoded.end, &recorded.end) {
        (RoundEnd::Left { at: d }, RoundEnd::Left { at: r }) => assert_point(name, *d, *r),
        (d, r) => assert_eq!(d, r, "{name}"),
    }

    assert_eq!(decoded.doses.len(), recorded.doses.len(), "{name}");
    for (d, r) in decoded.doses.iter().zip(&recorded.doses) {
        assert_eq!(
            (&d.volume, d.line, d.field, d.taken, d.shown_taken),
            (&r.volume, r.line, r.field, r.taken, r.shown_taken),
            "{name}"
        );
        assert_eq!(d.entered.is_some(), r.entered.is_some(), "{name}");
        if let (Some(de), Some(re)) = (d.entered, r.entered) {
            assert_point(name, de, re);
        }
        assert_eq!(d.field_at.is_some(), r.field_at.is_some(), "{name}");
        if let (Some(d), Some(r)) = (d.field_at, r.field_at) {
            assert_time(name, d, r);
        }
    }

    assert_eq!(
        decoded.consequences.len(),
        recorded.consequences.len(),
        "{name}"
    );
    for (d, r) in decoded.consequences.iter().zip(&recorded.consequences) {
        assert_eq!(
            (&d.volume, d.state, &d.function),
            (&r.volume, r.state, &r.function),
            "{name}"
        );
        assert_time(name, d.t, r.t);
    }

    assert_eq!(decoded.components, recorded.components, "{name}");
}

/// A burst's field beside the point it was thrown from: as decoded against as recorded.
fn assert_field(
    name: &str,
    (d_point, d): ([f32; 3], &BurstField),
    (r_point, r): ([f32; 3], &BurstField),
) {
    assert_direction(name, d.axis, r.axis);
    assert_eq!(
        (d.field, d.strength, d.fragments.len()),
        (r.field, r.strength, r.fragments.len()),
        "{name}"
    );
    let (d_origin, r_origin) = (Vec3::from(d_point), Vec3::from(r_point));
    for (df, rf) in d.fragments.iter().zip(&r.fragments) {
        assert_eq!(df.strength, rf.strength, "{name}");
        let reach = (Vec3::from(rf.end) - r_origin).length();
        let off = (Vec3::from(df.end) - Vec3::from(rf.end)).length();
        assert!(
            off <= end_bound(reach),
            "{name}: a ray of reach {reach} m ends {off} m off"
        );
        let decoded_reach = (Vec3::from(df.end) - d_origin).length();
        assert!(
            (decoded_reach - reach).abs() <= 0.000_5 + 4.0 * half_ulp(reach.max(1.0)),
            "{name}: reach {decoded_reach} vs {reach}"
        );
    }
}

/// Every recorded scenario comes back from its victim's explanation as it was recorded, up to the
/// quanta, and each ray's reach is the record's to the millimetre on the wire.
#[test]
fn every_recorded_scenario_round_trips() {
    let records = records();
    let vocabulary = vocabulary(&records);
    for (name, report) in &records {
        let built = BuiltExplanation::build(&vocabulary, &recorded(report))
            .unwrap_or_else(|err| panic!("{name}: {err}"));
        let decoded = built.full.decode(&vocabulary).unwrap();
        assert_round_trip(name, &decoded, report);
        let bytes = postcard::to_allocvec(&built.full).unwrap();
        let read: ShotExplanation = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(read, built.full, "{name}: postcard round trip");

        let wire = built.full.record.burst.iter();
        for (wire, burst) in wire.zip(&report.burst) {
            let (Some(wire), Some(field)) = (&wire.field, &burst.field) else {
                continue;
            };
            let origin = Vec3::from(burst.point);
            let mut overflow = wire.overflow.iter();
            for (&reach, fragment) in wire.reaches.iter().zip(&field.fragments) {
                let mm = if reach == REACH_OVERFLOW {
                    *overflow.next().unwrap()
                } else {
                    reach as u32
                };
                let want = ((Vec3::from(fragment.end) - origin).length() as f64 * 1000.0).round();
                assert_eq!(mm as f64, want, "{name}");
            }
        }
    }
}

/// `report` with the struck tank's main gun recoiled and its breech open, and the names of its
/// barrel and its block.
fn just_fired(report: &PenetrationReport) -> (PenetrationReport, String, String) {
    let gun = crate::kind::fixture().sheet().main_gun();
    let barrel = gun.barrel.clone().expect("the fixture's gun recoils");
    let block = (gun.block().expect("the fixture's gun has a block").node).clone();
    let mut report = report.clone();
    let back = report.stance.recoil_m.get_mut(&barrel);
    *back.expect("every barrel is recorded") = 0.2504;
    report.stance.open_blocks.insert(block.clone());
    (report, barrel, block)
}

/// The game's damage model: how the gun stood crosses the wire, or the struck tank's player would
/// see the round drawn against a barrel at battery and a shut block.
#[test]
fn how_the_gun_stood_survives_the_wire() {
    let records = records();
    let vocabulary = vocabulary(&records);
    let (name, report) = &records[0];
    let (report, ..) = just_fired(report);
    let built = BuiltExplanation::build(&vocabulary, &recorded(&report)).unwrap();
    assert_round_trip(name, &built.full.decode(&vocabulary).unwrap(), &report);
}

/// The game's damage model: the shooter learns what the shot met and no more. A barrel back from
/// battery and an open breech say that the other tank has just fired and must load, so each is told
/// only by a shot that met what the barrel carries, or the block's component.
#[test]
fn the_shooter_learns_how_the_gun_stood_only_where_the_shot_met_it() {
    let records = records();
    let vocabulary = vocabulary(&records);
    for (scenario, is_barrel_told, is_block_told) in [
        ("s1_through_crew", false, false),
        ("s9_breech_and_loader", true, true),
        ("s10_gun_barrel_struck", true, false),
    ] {
        let (_, report) = (records.iter().find(|(name, _)| name == scenario)).unwrap();
        let (report, barrel, block) = just_fired(report);
        let built = BuiltExplanation::build(&vocabulary, &recorded(&report)).unwrap();
        let projections = built.projections();
        let (_, to_shooter) = &projections[1];
        assert_eq!(to_shooter.audience, Audience::Shooter);
        let told = to_shooter.decode(&vocabulary).unwrap().stance;
        assert_eq!(told.recoil_m[&barrel] > 0.0, is_barrel_told, "{scenario}");
        assert_eq!(
            told.open_blocks.contains(&block),
            is_block_told,
            "{scenario}"
        );
    }
}

/// The first recorded scenario whose burst threw a field.
fn with_a_burst(records: &[(String, PenetrationReport)]) -> &(String, PenetrationReport) {
    let threw = |(_, report): &&(String, PenetrationReport)| {
        (report.burst.as_ref()).is_some_and(|burst| burst.field.is_some())
    };
    records.iter().find(threw).expect("a recorded burst field")
}

/// The first recorded scenario whose lines threw debris.
fn with_an_exit(records: &[(String, PenetrationReport)]) -> &(String, PenetrationReport) {
    (records.iter())
        .find(|(_, report)| !report.spall.is_empty())
        .expect("a recorded scenario throws debris")
}

/// A reach past `u16` mm rides the overflow list and comes back to the millimetre.
#[test]
fn a_reach_past_u16_millimetres_overflows() {
    let records = records();
    let vocabulary = vocabulary(&records);
    let (name, report) = with_a_burst(&records);
    let mut report = report.clone();
    let burst = report.burst.as_mut().unwrap();
    let (origin, field) = (Vec3::from(burst.point), burst.field.as_mut().unwrap());
    // The recorded reaches past the wire's short ones, which keep their place in the list.
    let mut want = vec![];
    let last = field.fragments.len() - 1;
    for (ray, fragment) in field.fragments.iter_mut().enumerate() {
        let span = Vec3::from(fragment.end) - origin;
        let far = match ray {
            3 => 70.0,
            _ if ray == last => 4_000.25,
            _ => span.length().min(60.0),
        };
        fragment.end = (origin + span.normalize() * far).to_array();
        if far > 65.0 {
            want.push((f64::from(far) * 1000.0) as u32);
        }
    }
    let built = BuiltExplanation::build(&vocabulary, &recorded(&report)).unwrap();
    let wire = built.full.record.burst.as_ref().unwrap();
    assert_eq!(wire.field.as_ref().unwrap().overflow, want);
    let decoded = built.full.decode(&vocabulary).unwrap();
    assert_round_trip(name, &decoded, &report);
}

/// Every exit comes back at its own place, time and energy though the wire tells each from the one
/// before it and the face it left once: exits of two faces taken in turn, one before contact and
/// one behind the last, fixture data. A step the wire's range does not hold is refused on both
/// sides, never wrapped.
#[test]
fn exits_told_from_one_another_come_back_each_its_own() {
    let exit = |t: f32, x: f32, ratio: f32| SpallExit {
        t,
        origin: [x, 1.25, -0.5 * x],
        axis: if ratio < 2.0 {
            [0.0, 0.0, -1.0]
        } else {
            [0.6, 0.0, -0.8]
        },
        ratio,
        energy: 1000.0 * ratio + x,
    };
    let exits = [
        exit(-0.000_25, 0.031, 1.5),
        exit(0.0, -0.019, 2.5),
        exit(0.004_5, 3.75, 1.5),
        exit(0.001, -2.0, 2.5),
    ];
    let wire = encode_spall(&exits).unwrap();
    assert_eq!(wire.faces.len(), 2, "a face is told once");
    for (d, r) in decode_spall(&wire).unwrap().iter().zip(&exits) {
        assert_time("exit", d.t, r.t);
        assert_point("exit", d.origin, r.origin);
        assert_direction("exit", d.axis, r.axis);
        assert_eq!((d.ratio, d.energy), (r.ratio, r.energy));
    }

    let ends = [exit(0.0, -2.0e6, 1.5), exit(0.0, 2.0e6, 1.5)];
    assert!(encode_spall(&ends[..1]).is_ok(), "either end alone is told");
    assert!(encode_spall(&ends).is_err());
    let mut hostile = wire.clone();
    hostile.exits[1].t = i32::MIN;
    assert!(decode_spall(&hostile).is_err(), "a time past the range");
    let mut hostile = wire;
    hostile.exits[0].face = 2;
    assert!(decode_spall(&hostile).is_err(), "a face the spall has not");
}

/// A record off the game's damage model is refused both ways, or the client would draw debris and a
/// field the authority never threw: an exit whose ratio is outside the ball's domain or whose
/// energy is negative, and a burst's ray one ulp off its weight or a ratio outside the ring's domain.
#[test]
fn a_field_off_its_law_is_refused() {
    let records = records();
    let vocabulary = vocabulary(&records);
    let builds = |report: &PenetrationReport| {
        BuiltExplanation::build(&vocabulary, &recorded(report)).map(|built| built.full)
    };
    let (_, exited) = with_an_exit(&records);
    let exits: [fn(&mut SpallExit); 2] = [|exit| exit.ratio = -0.5, |exit| exit.energy = -1.0];
    for (index, spoil) in exits.into_iter().enumerate() {
        let mut report = exited.clone();
        spoil(&mut report.spall[0]);
        assert!(builds(&report).is_err(), "an exit, spoiler {index}");
    }
    let mut explanation = builds(exited).unwrap();
    explanation.record.spall.faces[0].1 = -0.5;
    assert!(explanation.decode(&vocabulary).is_err());

    let (_, burst) = with_a_burst(&records);
    let fields: [fn(&mut BurstField); 2] = [
        |field| {
            let strength = &mut field.fragments[5].strength;
            *strength = f32::from_bits(strength.to_bits() + 1);
        },
        |field| field.field.ratio = -0.5,
    ];
    for (index, spoil) in fields.into_iter().enumerate() {
        let mut report = burst.clone();
        spoil(report.burst.as_mut().unwrap().field.as_mut().unwrap());
        assert!(builds(&report).is_err(), "a burst, spoiler {index}");
    }
    let mut explanation = builds(burst).unwrap();
    let wire = explanation.record.burst.as_mut().unwrap();
    wire.field.as_mut().unwrap().field.ratio = -0.5;
    assert!(explanation.decode(&vocabulary).is_err());
}

/// In the game's damage model every burst field is a ring. Reweighting a recorded burst with
/// a valid ball descriptor must not let the authority encode the retired option. The pen cam
/// relies on the codec enforcing the cause's law as well as each ray's weight.
#[test]
fn a_burst_ball_is_refused_by_the_encoder() {
    let records = records();
    let vocabulary = vocabulary(&records);
    let (_, report) = with_a_burst(&records);
    let mut report = report.clone();
    let cone = report.burst.as_mut().unwrap().field.as_mut().unwrap();
    cone.field = FieldDescriptor::ball(cone.field.ratio);
    let spread = vocabulary.burst.shape().spread(cone.field).unwrap();
    for (fragment, [.., weight]) in cone.fragments.iter_mut().zip(spread.strata()) {
        fragment.strength = cone.strength * weight;
    }
    let error = BuiltExplanation::build(&vocabulary, &recorded(&report))
        .expect_err("a burst cannot carry the ball law");
    assert!(error.to_string().contains("burst"), "{error}");
}

/// In the game's damage model a received burst cannot select the ball law even when its ratio
/// and ray count are valid. Otherwise the client reconstructs the retired field from a ring
/// record's reaches. The decoder guards the pen cam independently of the authority's encoder.
#[test]
fn a_burst_ball_is_refused_by_the_decoder() {
    let records = records();
    let vocabulary = vocabulary(&records);
    let (_, report) = with_a_burst(&records);
    let mut explanation = BuiltExplanation::build(&vocabulary, &recorded(report))
        .unwrap()
        .full;
    let cone = explanation
        .record
        .burst
        .as_mut()
        .unwrap()
        .field
        .as_mut()
        .unwrap();
    cone.field = FieldDescriptor::ball(cone.field.ratio);
    let error = explanation
        .decode(&vocabulary)
        .expect_err("a received burst cannot carry the ball law");
    assert!(error.to_string().contains("burst"), "{error}");
}

/// In the game's damage model local scenario records obey the same ring-only burst invariant as
/// network explanations. A hand-edited record must not bring the retired ball back into the demo.
#[test]
fn a_burst_ball_is_refused_by_the_record_parser() {
    let records = records();
    let (_, report) = with_a_burst(&records);
    let mut report = report.clone();
    let text = ron::ser::to_string(&report).unwrap();
    assert_eq!(PenetrationReport::from_ron(&text).unwrap(), report);
    let cone = report.burst.as_mut().unwrap().field.as_mut().unwrap();
    cone.field = FieldDescriptor::ball(cone.field.ratio);
    let text = ron::ser::to_string(&report).unwrap();
    assert!(
        PenetrationReport::from_ron(&text).is_err(),
        "a local record cannot select the ball law for a burst"
    );
    report.burst.as_mut().unwrap().field = None;
    // The game's damage model permits unplaced field dose only in an explicitly synthetic clip.
    report.synthetic = true;
    let text = ron::ser::to_string(&report).unwrap();
    assert_eq!(PenetrationReport::from_ron(&text).unwrap(), report);
}

/// The fingerprint folds the law a decoder spreads a burst's field by: another exponent of the ball, or
/// another direction count, folds another, so a client whose law differs refuses an explanation
/// rather than rebuild other weights from the same descriptor.
#[test]
fn the_fingerprint_folds_the_field_law() {
    let shape = BurstFields::shipped().shape();
    let base = fold_shape(FNV_OFFSET_BASIS, shape, BALL_EXPONENT);
    assert_eq!(base, fold_shape(FNV_OFFSET_BASIS, shape, BALL_EXPONENT));
    assert_ne!(base, fold_shape(FNV_OFFSET_BASIS, shape, BALL_EXPONENT + 1));
    let wider = ConeShape::new(shape.directions_count() + 1).unwrap();
    assert_ne!(base, fold_shape(FNV_OFFSET_BASIS, &wider, BALL_EXPONENT));
}

/// The quanta's bounds hold over a dense sweep: every direction of a Fibonacci sphere, every angle
/// of a fine sweep, every rotation of a grid of axes and angles.
#[test]
fn the_quanta_hold_their_bounds() {
    let count = 200_000;
    let golden = std::f64::consts::PI * (3.0 - 5f64.sqrt());
    let mut worst = 0.0f32;
    for k in 0..count {
        let y = 1.0 - 2.0 * (k as f64 + 0.5) / count as f64;
        let r = (1.0 - y * y).sqrt();
        let phi = golden * k as f64;
        let v = Vec3::new((r * phi.cos()) as f32, y as f32, (r * phi.sin()) as f32);
        worst = worst.max(angle(Oct::of(v.to_array()).unwrap().direction(), v));
    }
    for axis in [
        Vec3::X,
        Vec3::NEG_X,
        Vec3::Y,
        Vec3::NEG_Y,
        Vec3::Z,
        Vec3::NEG_Z,
    ] {
        worst = worst.max(angle(Oct::of(axis.to_array()).unwrap().direction(), axis));
    }
    assert!(worst <= DIRECTION_BOUND, "octahedral: {worst} rad");

    let mut worst = 0.0f64;
    for k in -400_000..=400_000 {
        let deg = k as f32 * 0.000_9;
        let back = Turn::of_degrees(deg).unwrap().degrees() as f64;
        let off = (back - deg as f64).rem_euclid(360.0);
        worst = worst.max(off.min(360.0 - off));
        let rad = deg.to_radians();
        let back = Turn::of_radians(rad).unwrap().radians();
        assert!((-std::f32::consts::PI..=std::f32::consts::PI).contains(&back));
    }
    assert!(worst <= 0.002_8, "turn: {worst}°");

    let mut worst = 0.0f32;
    for i in 0..400 {
        let axis = Vec3::new((i as f32 * 0.37).sin(), (i as f32 * 0.91).cos(), 0.3).normalize();
        for j in 0..100 {
            let q = Quat::from_axis_angle(axis, j as f32 * 0.0634 - 3.1);
            worst = worst.max(rotation_angle(
                Rotation::of(q).unwrap().rotation().unwrap(),
                q,
            ));
        }
    }
    assert!(worst <= ROTATION_BOUND, "rotation: {worst} rad");
}

/// The shooter hears of no component the shot did not reach, and nothing from which one's prior
/// damage could be read: every byte of its projection is the same whatever HP the unreached
/// components held at the shot.
#[test]
fn the_shooter_learns_nothing_of_an_unreached_component() {
    let records = records();
    let vocabulary = vocabulary(&records);
    let mut perturbed_any = false;
    for (name, report) in &records {
        let built = BuiltExplanation::build(&vocabulary, &recorded(report)).unwrap();
        let (_, shooter) = built
            .projections()
            .into_iter()
            .find(|(_, explanation)| explanation.audience == Audience::Shooter)
            .unwrap();
        let decoded = shooter.decode(&vocabulary).unwrap();
        for component in &decoded.components {
            assert!(
                decoded
                    .doses
                    .iter()
                    .any(|dose| dose.volume == component.name),
                "{name}: the shooter hears of {}, which no dose names",
                component.name
            );
        }

        let mut damaged = report.clone();
        for component in &mut damaged.components {
            if !report
                .doses
                .iter()
                .any(|dose| dose.volume == component.name)
            {
                component.held /= 2;
                perturbed_any |= component.count > 1;
            }
        }
        let rebuilt = BuiltExplanation::build(&vocabulary, &recorded(&damaged)).unwrap();
        let (_, again) = rebuilt
            .projections()
            .into_iter()
            .find(|(_, explanation)| explanation.audience == Audience::Shooter)
            .unwrap();
        assert_eq!(
            postcard::to_allocvec(&again).unwrap(),
            postcard::to_allocvec(&shooter).unwrap(),
            "{name}: an unreached component's prior damage reaches the shooter"
        );
    }
    assert!(perturbed_any, "some scenario leaves a component unreached");
}

/// The struck tank's combatant gets its full record, the shooter the shooter's projection; one
/// message each; nobody else.
#[test]
fn each_party_gets_its_own_projection_once() {
    let records = records();
    let vocabulary = vocabulary(&records);
    let shot = recorded(&records[0].1);
    let built = BuiltExplanation::build(&vocabulary, &shot).unwrap();
    let projections = built.projections();
    assert_eq!(projections.len(), 2);
    let (to_victim, to_shooter) = (&projections[0], &projections[1]);
    assert_eq!(to_victim.0, shot.life.unwrap().combatant);
    assert_eq!(to_shooter.0, shot.shot.unwrap().combatant);
    assert_eq!(to_victim.1.audience, Audience::Victim);
    assert_eq!(to_victim.1.record, built.full.record);
    assert_eq!(to_shooter.1.audience, Audience::Shooter);
    for (_, explanation) in &projections {
        assert_eq!(
            (explanation.shot, explanation.encounter, explanation.struck),
            (built.full.shot, built.full.encounter, built.full.struck)
        );
        assert_eq!(
            (explanation.contact_tick, explanation.completion_tick),
            (1201, 1203)
        );
    }
}

/// A combatant both shooter and victim — a round of one life striking its next — gets one
/// message, the victim's.
#[test]
fn a_combatant_in_both_roles_gets_one_message() {
    let records = records();
    let vocabulary = vocabulary(&records);
    let mut shot = recorded(&records[0].1);
    shot.shot.as_mut().unwrap().combatant = shot.life.unwrap().combatant;
    let projections = BuiltExplanation::build(&vocabulary, &shot)
        .unwrap()
        .projections();
    assert_eq!(projections.len(), 1);
    assert_eq!(projections[0].0, shot.life.unwrap().combatant);
    assert_eq!(projections[0].1.audience, Audience::Victim);
}

/// The hull's pose comes back within the point and rotation quanta.
#[test]
fn the_hull_pose_rides_the_explanation() {
    let records = records();
    let vocabulary = vocabulary(&records);
    let shot = recorded(&records[0].1);
    let built = BuiltExplanation::build(&vocabulary, &shot).unwrap();
    let (at, turn) = built.full.hull_pose().unwrap().unwrap();
    let (want_at, want_turn) = shot.hull.unwrap();
    assert_point("hull", at.to_array(), want_at.to_array());
    assert!(rotation_angle(turn, want_turn) <= ROTATION_BOUND);
}

/// The vocabulary folds the same from the same data, and a client whose vocabulary folds another
/// refuses the explanation.
#[test]
fn a_foreign_vocabulary_is_refused() {
    let records = records();
    let vocabulary = vocabulary(&records);
    assert_eq!(
        vocabulary.fingerprint(),
        self::vocabulary(&records).fingerprint()
    );
    let built = BuiltExplanation::build(&vocabulary, &recorded(&records[0].1)).unwrap();
    let mut other = vocabulary.clone();
    other.rounds.push("another round".to_owned());
    other.fingerprint = other.fold();
    assert_ne!(other.fingerprint(), vocabulary.fingerprint());
    assert!(built.full.decode(&other).is_err());
}

/// No explanation is built for a record no match produced, nor for a synthetic one.
#[test]
fn only_a_matched_real_record_is_explained() {
    let records = records();
    let vocabulary = vocabulary(&records);
    let report = &records[0].1;
    let mut shot = recorded(report);
    shot.shot = None;
    assert!(BuiltExplanation::build(&vocabulary, &shot).is_err());
    let mut shot = recorded(report);
    shot.life = None;
    assert!(BuiltExplanation::build(&vocabulary, &shot).is_err());
    let mut shot = recorded(report);
    shot.report.synthetic = true;
    assert!(BuiltExplanation::build(&vocabulary, &shot).is_err());
}

/// A hull rotation the encoder could not have written — the zero quaternion, one of length two,
/// one just past the slack — is refused by the pose and by the whole decode, never normalized.
#[test]
fn a_malformed_hull_rotation_is_refused() {
    let records = records();
    let vocabulary = vocabulary(&records);
    let built = BuiltExplanation::build(&vocabulary, &recorded(&records[0].1)).unwrap();
    let rotation = |q: [i16; 4]| {
        let mut bytes = [0; 8];
        for (index, value) in q.into_iter().enumerate() {
            bytes[2 * index..2 * index + 2].copy_from_slice(&value.to_le_bytes());
        }
        Rotation(bytes)
    };
    let past_slack = (32_767.0 * (1.0 + 2.0 * ROTATION_SLACK) / 2f32.sqrt()).round() as i16;
    for hostile in [
        rotation([0; 4]),
        rotation([i16::MAX; 4]),
        rotation([i16::MIN; 4]),
        rotation([0, 0, past_slack, past_slack]),
    ] {
        let mut explanation = built.full.clone();
        explanation.hull.as_mut().unwrap().turn = hostile;
        let bytes = postcard::to_allocvec(&explanation).unwrap();
        let received: ShotExplanation = postcard::from_bytes(&bytes).unwrap();
        assert!(received.hull_pose().is_err(), "{hostile:?}");
        assert!(received.decode(&vocabulary).is_err(), "{hostile:?}");
    }
    let mut explanation = built.full;
    explanation.hull.as_mut().unwrap().turn = rotation([0, 0, 0, i16::MAX]);
    assert_eq!(explanation.hull_pose().unwrap().unwrap().1, Quat::IDENTITY);
}

/// A record holding a number that is not finite is refused, and so is one whose exits together throw
/// more than a number holds: the picture draws them as one.
#[test]
fn a_non_finite_number_is_refused() {
    let records = records();
    let vocabulary = vocabulary(&records);
    let (_, report) = records
        .iter()
        .find(|(_, report)| {
            !report.spall.is_empty() && !report.doses.is_empty() && !report.plates.is_empty()
        })
        .expect("a recorded scenario crosses a plate and doses through a cone");
    let built = BuiltExplanation::build(&vocabulary, &recorded(report)).unwrap();
    assert!(built.full.decode(&vocabulary).is_ok());
    let hostile: [fn(&mut Record); 7] = [
        |record| record.speed_mps = f32::NAN,
        |record| record.impact.incidence_deg = f32::INFINITY,
        |record| record.spall.exits[0].energy = f32::NEG_INFINITY,
        |record| record.spall.exits[0].energy = 0.75 * f32::MAX,
        |record| record.spall.faces[0].1 = f32::INFINITY,
        |record| record.doses[0].field = f32::NAN,
        |record| record.plates[0].cost_mm = f32::NAN,
    ];
    for (index, spoil) in hostile.into_iter().enumerate() {
        let mut explanation = built.full.clone();
        spoil(&mut explanation.record);
        assert!(explanation.decode(&vocabulary).is_err(), "spoiler {index}");
    }
}

/// Incidence comes back exactly as recorded, near normal impact too, where an `acos` of the decoded
/// directions would not: a sweep of normals, each struck head-on and up to 1° off it, the record's
/// incidence computed as the record computes it.
#[test]
fn incidence_is_the_records_near_normal_impact() {
    let records = records();
    let vocabulary = vocabulary(&records);
    let report = &records[0].1;
    let mut normals = vec![Vec3::new(0.059_412_46, -0.542_756_44, 0.837_786_2).normalize()];
    let count = 400;
    let golden = std::f32::consts::PI * (3.0 - 5f32.sqrt());
    for k in 0..count {
        let y = 1.0 - 2.0 * (k as f32 + 0.5) / count as f32;
        let r = (1.0 - y * y).sqrt();
        let phi = golden * k as f32;
        normals.push(Vec3::new(r * phi.cos(), y, r * phi.sin()));
    }
    for normal in normals {
        let side = normal.any_orthonormal_vector();
        for off_deg in [0.0f32, 0.001, 0.01, 0.1, 1.0] {
            let incoming = -(Quat::from_axis_angle(side, off_deg.to_radians()) * normal);
            let mut report = report.clone();
            report.impact.normal = normal.to_array();
            report.impact.incoming = incoming.to_array();
            report.impact.incidence_deg =
                (-incoming).dot(normal).clamp(-1.0, 1.0).acos().to_degrees();
            let built = BuiltExplanation::build(&vocabulary, &recorded(&report)).unwrap();
            let decoded = built.full.decode(&vocabulary).unwrap();
            assert_eq!(
                decoded.impact.incidence_deg.to_bits(),
                report.impact.incidence_deg.to_bits(),
                "{normal} {off_deg}°"
            );
        }
    }
}

/// In the game's damage model a record's settle-by-settle shown points (`BoxDose::shown_taken`)
/// cross the wire unchanged, and the decoded path reads them as the sent one does. The client's
/// pen cam relies on it where another round dosed a pool between the shot's marks; a codec that
/// drops the field re-derives the loss from what the pool held and what the shot took, and
/// erases or invents a shown point. Fixture: a record's first dose carrying none and one point.
#[test]
fn interleaved_shown_losses_survive_the_wire() {
    let records = records();
    let vocabulary = vocabulary(&records);
    let (name, report) = records
        .iter()
        .find(|(_, report)| !report.doses.is_empty())
        .unwrap();
    for shown in [0, 1] {
        let mut report = report.clone();
        report.doses[0].shown_taken = Some(shown);
        let component = report.component(&report.doses[0].volume).unwrap();
        assert_eq!(report.doses[0].shown_lost(component), shown);
        let built = BuiltExplanation::build(&vocabulary, &recorded(&report)).unwrap();
        let bytes = postcard::to_allocvec(&built.full).unwrap();
        let received: ShotExplanation = postcard::from_bytes(&bytes).unwrap();
        let decoded = received.decode(&vocabulary).unwrap();
        assert_round_trip(name, &decoded, &report);
        assert_eq!(decoded.steps(), report.steps());
    }
}

/// The game's damage model sends how every declared servo and barrel stood; one left out is never
/// encoded as an invented rest, and one the vehicle does not declare, a breech block too, is never
/// dropped unseen. The pen cam relies on the stance agreeing with its recorded path.
#[test]
fn a_recorded_stance_that_is_not_the_vehicles_is_refused() {
    let records = records();
    let vocabulary = vocabulary(&records);
    let base = &records[0].1;
    let refused = |report: &PenetrationReport, named: &str| {
        let error = BuiltExplanation::build(&vocabulary, &recorded(report)).unwrap_err();
        assert!(error.to_string().contains(named), "{error}");
    };
    let mut report = base.clone();
    let (servo, _) = report.stance.servo_deg.pop_first().unwrap();
    refused(&report, &servo);
    let mut report = base.clone();
    let (barrel, _) = report.stance.recoil_m.pop_first().unwrap();
    refused(&report, &barrel);
    let undeclared: [fn(&mut Stance, String); 3] = [
        |stance, name| {
            stance.servo_deg.insert(name, 0.0);
        },
        |stance, name| {
            stance.recoil_m.insert(name, 0.0);
        },
        |stance, name| {
            stance.open_blocks.insert(name);
        },
    ];
    for add in undeclared {
        let mut report = base.clone();
        add(&mut report.stance, "<undeclared>".to_owned());
        refused(&report, "<undeclared>");
    }
}

/// The game's damage model refuses malformed network semantics independently of its encoder:
/// the client must never pass unordered paths, longer ones than its picture has room for, invalid
/// projectile quantities or excess pool values to presentation. These mutations preserve the
/// vocabulary and wire structure.
#[test]
fn network_record_admission_refuses_invalid_semantics() {
    let records = records();
    let vocabulary = vocabulary(&records);
    let base = BuiltExplanation::build(&vocabulary, &recorded(&records[0].1))
        .unwrap()
        .full;
    let spoilers: &[fn(&mut Record)] = &[
        |r| r.mass_kg = 0.0,
        |r| r.caliber_mm = -1.0,
        |r| r.speed_mps = -1.0,
        |r| r.path[1].0 = r.path[0].0 - 1,
        |r| {
            let last = *r.path.last().unwrap();
            r.path
                .resize(crate::damage_cam::validation::MOST_POINTS + 1, last);
        },
        |r| r.components[0].held = u32::MAX,
        |r| r.doses[0].taken = u32::MAX,
        |r| r.doses[0].line = -1.0,
    ];
    for spoil in spoilers {
        let mut explanation = base.clone();
        spoil(&mut explanation.record);
        assert!(matches!(
            explanation.decode(&vocabulary),
            Err(CodecError::Semantic(_))
        ));
    }
}

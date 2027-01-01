//! What an owner's askings promise its tick (the game's environment destruction, game state only).

use std::sync::mpsc;

use bevy::math::Isometry3d;
use bevy::tasks::TaskPool;

use super::super::{FIXTURE_FOOTS, Hold, Site, Sited};
use super::*;

/// ONE ASKING IS OUT AT A TIME, AND NO CHANGE IS LOST TO IT. While it is out nothing enters and
/// nothing more is asked; a change that comes meanwhile waits, the oldest naming the wait, and is due
/// once the answer is in. An answer whose last round stayed open is entered and its owner asked again;
/// one whose first did lets go of nothing and leaves the forces the next asking starts from. Relied on
/// by the tick, which reads an owner's laws only when this says it is ready. Mutants: a second asking
/// put over the first; a change forgotten as the answer enters; a later change taken for the oldest;
/// what an open round left unsaid not asked again.
#[test]
fn one_asking_is_out_at_a_time_and_no_change_is_lost_to_it() {
    let kind = crate::construction::tests::column_construction();
    let whose = (0, &*kind, Vec3::ZERO);
    let forces = kind.carry().rests.clone();
    let pool = AsyncComputeTaskPool::get_or_init(TaskPool::default);
    // Fixture: an asking that ends when told its answer.
    let asked = |tick: u32| {
        let (tell, told) = mpsc::channel::<Answer>();
        let task = pool.spawn(async move {
            let answer = told.recv().expect("the fixture tells every asking");
            (answer, Duration::ZERO)
        });
        let changed = Since::Tick(tick);
        (tell, Some(Out { changed, task }))
    };
    let mut asking = Asking::default();
    assert!(asking.idle() && !asking.ready());
    let tell;
    (tell, asking.out) = asked(5);
    for tick in [7, 9] {
        asking.change(tick);
        assert!(!asking.ready() && !asking.due(), "one is out");
        assert_eq!(asking.ended(whose, tick), None);
    }
    let gone = Gone {
        blocks: vec![1],
        joints: vec![0],
    };
    let let_go = |rests: bool| Answer::LetGo {
        gone: gone.clone(),
        forces: forces.clone(),
        rests,
    };
    tell.send(let_go(true)).unwrap();
    asking.wait();
    assert!(asking.ready());
    assert_eq!(asking.ended(whose, 10), Some(gone.clone()));
    assert!(asking.due());
    assert_eq!(asking.changed, Some(Since::Tick(7)));

    for (rests, waits) in [(true, None), (false, Some(Since::Tick(11)))] {
        let tell;
        (asking.changed, (tell, asking.out)) = (None, asked(7));
        tell.send(let_go(rests)).unwrap();
        asking.wait();
        assert_eq!(asking.ended(whose, 11), Some(gone.clone()));
        assert_eq!(asking.changed, waits, "the last round ended: {rests}");
    }

    let last = asking.last.clone();
    let tell;
    (asking.changed, (tell, asking.out)) = (None, asked(12));
    tell.send(Answer::Open {
        blocks: 3,
        forces: 9,
    })
    .unwrap();
    asking.wait();
    assert_eq!(asking.ended(whose, 13), None);
    assert!(
        asking.idle(),
        "an open answer is asked again on a change alone"
    );
    assert_eq!(asking.last, last);
}

/// WHAT ONE BATTLE FOUND OF THE MAP SERVES THE NEXT. Once an asking found that the joints of a construction
/// hold it untouched on its own ground, it starts every later Battle with that answer and is not asked. One
/// that lost blocks there is asked again, or it would stand in the next Battle on joints that cannot hold
/// it; so is one whose asking stayed open, and one that was hit before it was asked. The server relies on it
/// at every Battle's start. Mutants: an answer of its own for every start; any answer kept as one that
/// holds; the forces left behind.
#[test]
fn a_construction_that_holds_untouched_is_asked_about_in_one_battle_alone() {
    let kind = crate::construction::tests::column_construction_from(-2.6);
    let forces = kind.carry().rests.clone();
    let pool = AsyncComputeTaskPool::get_or_init(TaskPool::default);
    // Fixture: level ground further under grade than the ground line, so it is a site of its own.
    let under = 1.1 * crate::avian_ext::narrow_phase::touching_distance();
    let grid = crate::construction::tests::planar_ground(0.0);
    let site = Site::Terrain(&grid, Isometry3d::from_translation(Vec3::Y * under));
    let sited = Sited::new(kind.clone(), 0, site).expect(FIXTURE_FOOTS);
    let start = || {
        let Hold::Placed(placed) = sited.start().hold else {
            unreachable!("a construction starts placed");
        };
        placed.asking
    };
    let battle = |changed: Since, answer: Answer| {
        let mut asking = start();
        assert_eq!(asking.changed.take(), Some(Since::Spawn), "it is due");
        // Fixture: its asking, begun since `changed`, ends in `answer`.
        let task = pool.spawn(async move { (answer, Duration::ZERO) });
        asking.out = Some(Out { changed, task });
        asking.wait();
        asking.ended((0, &*kind, Vec3::ZERO), 1);
    };
    let gone = Gone {
        blocks: vec![1],
        joints: vec![0],
    };
    let let_go = Answer::LetGo {
        gone,
        forces: forces.clone(),
        rests: true,
    };
    let open = Answer::Open {
        blocks: 3,
        forces: 9,
    };
    battle(Since::Spawn, let_go);
    battle(Since::Spawn, open);
    battle(Since::Tick(1), Answer::Holds(forces.clone()));
    battle(Since::Spawn, Answer::Holds(forces.clone()));
    let later = start();
    assert!(later.idle());
    assert_eq!(later.last.as_deref(), Some(&forces));
}

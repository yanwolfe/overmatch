//! What an owner's askings promise its tick (the game's environment destruction, game state only).

use std::sync::mpsc;

use bevy::tasks::TaskPool;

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

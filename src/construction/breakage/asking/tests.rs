//! What an owner's askings promise its tick (the game's environment destruction, game state only).

use std::sync::mpsc;

use bevy::tasks::TaskPool;

use super::*;

/// ONE ASKING IS OUT AT A TIME, AND NO CHANGE IS LOST TO IT. While it is out nothing enters and
/// nothing more is asked; a change that comes meanwhile waits, the oldest naming the wait, and is due
/// once the answer is in. An answer that stayed open lets go of nothing and leaves the forces the
/// next asking starts from. Relied on by the tick, which reads an owner's laws only when this says
/// it is ready. Mutants: a second asking put over the first; a change forgotten as the answer enters;
/// a later change taken for the oldest.
#[test]
fn one_asking_is_out_at_a_time_and_no_change_is_lost_to_it() {
    let rests = (crate::construction::tests::column_construction().carry)
        .rests
        .clone();
    let pool = AsyncComputeTaskPool::get_or_init(TaskPool::default);
    // Fixture: an asking that ends when told its answer.
    let asked = |changed: u32| {
        let (tell, told) = mpsc::channel::<Answer>();
        let task = pool.spawn(async move {
            let answer = told.recv().expect("the fixture tells every asking");
            (answer, Duration::ZERO)
        });
        (tell, Out { changed, task })
    };
    let mut asking = Asking::answered(rests.clone());
    assert!(asking.idle() && !asking.ready());
    let (tell, out) = asked(5);
    asking.out = Some(out);
    for tick in [7, 9] {
        asking.change(tick);
        assert!(!asking.ready() && asking.due().is_none(), "one is out");
        assert_eq!(asking.ended(0, tick), None);
    }
    let gone = Gone {
        blocks: vec![1],
        joints: vec![0],
    };
    tell.send(Answer::LetGo(gone.clone(), (*rests).clone()))
        .unwrap();
    asking.wait();
    assert!(asking.ready());
    assert_eq!(asking.ended(0, 10), Some(gone));
    assert_eq!(asking.due(), Some(7));

    let (tell, out) = asked(7);
    (asking.changed, asking.out) = (None, Some(out));
    let last = asking.last.clone();
    tell.send(Answer::Open {
        blocks: 3,
        forces: 9,
    })
    .unwrap();
    asking.wait();
    assert_eq!(asking.ended(0, 11), None);
    assert!(
        asking.idle(),
        "an open answer is asked again on a change alone"
    );
    assert_eq!(asking.last, last);
}

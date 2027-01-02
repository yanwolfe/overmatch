//! Work whose cost no count shows beforehand, handed out as the workers come free.

use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::tasks::TaskPool;

/// `work` on each of `units`, by as many of `pool`'s workers as it has threads, each claiming one
/// unit at a time from one cursor: shared out by count, one worker would wait for the other's dearer
/// half, and a task a unit would pay for a wake each. The results come back in the units' order,
/// whichever worker took which.
pub(crate) fn claimed<U: Sync, R: Send + 'static>(
    pool: &TaskPool,
    units: &[U],
    work: impl Fn(&U) -> R + Sync,
) -> Vec<R> {
    let workers = pool.thread_num().min(units.len());
    if workers < 2 {
        return units.iter().map(work).collect();
    }
    let next = AtomicUsize::new(0);
    let (next, work) = (&next, &work);
    let claims = pool.scope(|scope| {
        for _ in 0..workers {
            scope.spawn(async move {
                let mut done = Vec::new();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(unit) = units.get(i) else {
                        return done;
                    };
                    done.push((i, work(unit)));
                }
            });
        }
    });
    let mut results: Vec<Option<R>> = std::iter::repeat_with(|| None).take(units.len()).collect();
    for (i, result) in claims.into_iter().flatten() {
        assert!(
            results[i].replace(result).is_none(),
            "the cursor hands each index to one worker"
        );
    }
    (results.into_iter())
        .map(|result| result.expect("each worker claims until the cursor passes the end"))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use bevy::tasks::TaskPoolBuilder;

    use super::*;

    /// ONE DEAR UNIT HOLDS UP NO OTHER, AND THE RESULTS KEEP THE UNITS' ORDER, in which a tank's forces
    /// are summed. Mutants: units shared out by count; results in the order they were done.
    #[test]
    fn a_dear_unit_holds_up_no_other() {
        let pool = TaskPoolBuilder::new().num_threads(2).build();
        let units: Vec<usize> = (0..8).collect();
        let done = AtomicUsize::new(0);
        let began = Instant::now();
        let results = claimed(&pool, &units, |&unit| {
            // The first is done once all others are; a minute is for a claim that waits for it.
            while unit == 0
                && done.load(Ordering::Relaxed) < units.len() - 1
                && began.elapsed() < Duration::from_mins(1)
            {
                std::thread::yield_now();
            }
            (unit, done.fetch_add(1, Ordering::Relaxed))
        });
        assert!(results.iter().map(|(unit, _)| unit).eq(&units));
        assert_eq!(results[0].1, units.len() - 1);
    }
}

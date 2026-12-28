# A sample loaded to wait for its start is heard at once

**Target:** firewheel-nodes 0.15.0 `sampler.rs`, firewheel-graph 0.15.0 `event_scheduler.rs`, bevy_seedling 0.9.0. **Status:** LOCAL DRAFT, not filed; upstream head unchecked.

`PlaybackSettings::default().with_playback(false)` with `play_at` is bevy_seedling's own recipe for a start on a sample (`sample/mod.rs`, the doc of `play_at`). Three things go wrong with it.

1. **The wait is a pause, and a pause fades.** `SamplerProcessor::events` loads the sample, then takes the pause branch: `declicker.fade_to_0`, `paused = true`. `currently_processing_sample` holds until the fade is over, so the first 3 ms are heard at once, and the playhead moves on by the whole block. The start then resumes there, a block in (the game computes 512 samples at a time), and fades in. The game gives the wait `PlayFrom::BEGINNING`, which takes the stop branch.
2. **On a sampler that still sounds, the stop does it too.** `self.playing` is left from the old sample when the new one is loaded, so `stop` fades out the first 3 ms of the new one. The game lives with it: it takes a full pool.
3. **A stop with no time of its own is applied after a start that is already due.** `process_node` queues the scheduled events first, so in a picture longer than the wait the voice starts and is stopped in one breath. The game inserts `DiffTimestamp`.

READ in all three; 1 also MEASURED: a tone of 5 ms was heard at its hand-over and not at its start.

Proposal: in `events`, when one batch both loads a sample and says not to play it, set `self.playing` to `false` before the pause or the stop, and settle the declicker instead of fading it. In bevy_seedling, let the recipe name `DiffTimestamp`.

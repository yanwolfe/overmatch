# Audio devices that are missing, lost or swapped

**Targets:** bevy_seedling 0.9.0, firewheel 0.15.0, cpal 0.18.2. **Status:** LOCAL DRAFT, not filed; upstream heads unchecked. The game replaces the library's device plugin with one of its own (`src/sfx/output.rs`) and needs no fork.

Four separate faults, each with its own target.

## 1. bevy_seedling: no output device ends the app

`platform/cpal.rs` opens the stream in a startup system that returns the error, and Bevy 0.20.1 panics on a system's error by default. MEASURED on hosted Linux and Windows machines without a sound device: the app ends with exit 101 at start. `restart_stream` returns the same error the same way, so a device lost with no other to take its place should end the app in play (READ, not run).

Proposal: log it, keep the context inactive, and try again when a device appears. Sounds started meanwhile need a rule: ours run against a clock with no output, so they still end and are cleaned up.

## 2. cpal (ALSA) and firewheel-cpal: a dead sound server floods without end

When a PulseAudio server dies, `snd_pcm_poll_descriptors_revents` fails with -5. In `host/alsa/mod.rs`, `output_stream_worker` hands every error but `Xrun` and `DeviceNotAvailable` to the callback and polls again at once: a loop without a pause. `firewheel-cpal` sends each into an unbounded channel, and `poll_status` offers them as an iterator that callers collect to its end.

MEASURED with bevy_seedling's own plugin on Ubuntu 24.04, PulseAudio with a null sink, the server killed after 4 s: 4,083,448 lines of log and 862 MB resident about 10 s later, and the app never reached its own exit at 12 s. The backtrace shows the update system writing those errors.

- cpal: end the worker, or wait between tries, when the same backend error repeats.
- firewheel-cpal: send only the first error after which `is_running` is false. `impl Drop for CpalStream` drains and logs the channel while the stream's thread still runs, so it can also fail to end: drop the stream handle first.
- bevy_seedling: `BackendError` clears `output_stream_ok()` but does not trigger `RestartAudioStream`; the flag is the better trigger.

## 3. firewheel-graph: another block size after a swap panics on the audio thread

`FirewheelContext::activate` compiles the schedule against `prev_buffer_capacity`, which only `update()` clears, through `graph.deactivate()`, when it finds the context inactive. Dropping a stream and opening the next without an update in between, as bevy_seedling's `restart_stream` does, leaves it set. If the new `max_block_frames` differs, `sync_new_buffers` fails its assertion (`graph/compiler/schedule.rs:345`). MEASURED going from 1,024 to 512 frames.

`CpalStream::new` clamps the wished block to the device's range, so two devices can differ (DERIVED).

Proposal: call `self.graph.deactivate()` in `activate` before compiling. Workaround: `context.update()` between the two.

## 4. bevy_seedling: a clip that is not playing keeps the old sample rate

Clips are resampled to the stream's rate as they load. On a restart at another rate, `apply_snapshots` (`pool/mod.rs`) reloads only the samples of players that are queued or playing. Any other clip in memory plays later at the wrong speed: 8.8 % between 44.1 and 48 kHz (DERIVED).

Proposal: reload every `AudioSample` that has a path.

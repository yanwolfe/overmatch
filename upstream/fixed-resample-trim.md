# `trim_delay` panics when the filter's silence ends inside a packet

**Target:** fixed-resample 0.13.0. **Status:** LOCAL DRAFT, not filed; upstream head unchecked.

`Interleaved::output_copy_frames_within(src, dest, count)` copies the range `src * channels..count * channels` where it means `src * channels..(src + count) * channels` (`resampler.rs:728`); `Sequential` hands the same three numbers to `copy_frames_within`, which counts from `src`. `process` calls it with `trim_delay` when fewer frames of delay are left than the packet holds.

- `src > count`: the range is reversed and `copy_within` panics.
- `src <= count`: `src` frames too few move, and the packet ends in that many stale frames.

READ and DERIVED from the arithmetic, not run. The game passes `false` for `trim_delay` (`src/sfx/output.rs`) and hears a few milliseconds of silence once instead.

Proposal: `let start = src * self.channels; self.out_buffer.copy_within(start..start + count * self.channels, dest * self.channels)`.

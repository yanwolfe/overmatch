#!/usr/bin/env python3
"""Makes assets/sfx/head.bin, how a head hears a sound from each side, which src/sfx/head.rs reads.

    uv run --with h5py --with numpy --with scipy scripts/sfx/head_table.py <the measured head> assets/sfx/head.bin

The measured head is subject D1 of the SADIE II database, a Neumann KU 100 dummy head
(`D1_48K_24bit_256tap_FIR_SOFA.sofa`, https://sofacoustics.org/data/database/sadie/), under the Apache
License 2.0 (assets/sfx/head.txt).

One ear on a grid of 5 by 15 degrees, as a short minimum-phase filter and a delay: the other ear is its
mirror, so the head is made alike on both sides. The file holds the delays in samples (f32), then the
filters (i16, a sample of 1 is 8,192), little-endian, by height from -60 degrees up, then by direction from
straight ahead round to the left.
"""
import sys

import h5py
import numpy as np
from scipy.signal import get_window

SAMPLES, TAPS, ONE, FINER = 1024, 96, 8192, 8
HEIGHTS = np.arange(-60, 91, 15)
ROUND = np.arange(0, 360, 5)


def toward(round_deg, height_deg):
    a, e = np.radians(round_deg), np.radians(height_deg)
    return np.stack([np.cos(e) * np.cos(a), np.cos(e) * np.sin(a), np.sin(e)], -1)


def minimum_phase(level):
    """The shortest sound whose spectrum has this `level`."""
    folded = np.fft.irfft(np.log(level), SAMPLES)
    weights = np.zeros(SAMPLES)
    weights[0] = weights[SAMPLES // 2] = 1
    weights[1 : SAMPLES // 2] = 2
    return np.fft.irfft(np.exp(np.fft.rfft(folded * weights, SAMPLES)), SAMPLES)


def main():
    source, made = sys.argv[1:]
    with h5py.File(source) as head:
        places, sounds = head["SourcePosition"][:], head["Data.IR"][:]
        rate = float(head["Data.SamplingRate"][0])
    hz = np.fft.rfftfreq(SAMPLES, 1 / rate)
    measured = toward(places[:, 0], places[:, 1])
    levels = abs(np.fft.rfft(sounds, SAMPLES, axis=-1)) + 1e-9

    def near(round_deg, height_deg):
        """The four directions measured nearest to this one, and how much each counts."""
        off = np.degrees(np.arccos(np.clip(measured @ toward(round_deg, height_deg), -1, 1)))
        nearest = np.argsort(off)[:4]
        weights = 1 / (off[nearest] + 0.05) ** 2
        return nearest, weights / weights.sum()

    def delay(sound, level):
        """Where the minimum-phase twin of a `sound` best meets it, in samples, below 3 kHz."""
        twin = np.conj(np.fft.rfft(minimum_phase(level), SAMPLES))
        meets = np.fft.rfft(sound, SAMPLES) * twin * np.exp(-((hz / 2500) ** 4))
        at = np.argmax(np.fft.irfft(meets, SAMPLES * FINER))
        return (at if at < SAMPLES * FINER / 2 else at - SAMPLES * FINER) / FINER

    level = np.zeros((len(HEIGHTS), len(ROUND), len(hz)))
    late = np.zeros((len(HEIGHTS), len(ROUND)))
    for i, height in enumerate(HEIGHTS):
        for j, side in enumerate(ROUND):
            # The left ear's, and from the mirrored direction the right one's.
            ears = (near(side, height), near(-side % 360, height))
            level[i, j] = np.exp(
                0.5 * sum(w @ np.log(levels[at, ear]) for ear, (at, w) in enumerate(ears))
            )
            late[i, j] = 0.5 * sum(
                share * delay(sounds[k, ear], levels[k, ear])
                for ear, (at, w) in enumerate(ears)
                for k, share in zip(at, w)
            )

    # What all directions have in common goes: headphones are tuned to put that in themselves.
    wide = np.cos(np.radians(HEIGHTS))
    wide[-1] = np.sin(np.radians(3.75)) / 2
    wide = np.repeat((wide / wide.sum() / len(ROUND))[:, None], len(ROUND), 1)
    common = np.sqrt(np.einsum("ij,ijk->k", wide, level**2))
    third = [
        np.sqrt(np.mean(common[(hz >= f / 2 ** (1 / 6)) & (hz <= f * 2 ** (1 / 6))] ** 2)) if f else common[1]
        for f in hz
    ]
    third = np.array(third)
    most = 10 ** (14 / 20) / np.median(third[(hz > 300) & (hz < 8000)])
    level *= np.minimum(1 / third, most)
    # Under 250 Hz a head is no obstacle, and the small loudspeaker and the short window of the
    # measurement say nothing there; nor over 19 kHz.
    share = np.clip((np.log2(np.maximum(hz, 1)) - np.log2(160)) / (np.log2(450) - np.log2(160)), 0, 1)
    level = np.exp(np.log(level) * share * share * (3 - 2 * share))
    level[:, :, hz > 19000] = level[:, :, np.argmin(abs(hz - 19000))][:, :, None]

    ends = np.ones(TAPS)
    ends[-32:] = get_window("hann", 64)[32:]
    taps = np.array([[minimum_phase(one)[:TAPS] * ends for one in row] for row in level])
    with open(made, "wb") as out:
        out.write((late - late.min()).astype("<f4").tobytes())
        out.write(np.round(taps * ONE).astype("<i2").tobytes())


if __name__ == "__main__":
    main()

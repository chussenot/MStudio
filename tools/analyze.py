#!/usr/bin/env python3
"""Measure a render against the composition's form.

    python3 tools/analyze.py render.wav [--bars 8]

Prints the length, the peak, and for each section its loudness (RMS, dBFS),
crest factor, stereo correlation and spectral balance, so that "the climax
is the loudest part" and "the bass does not mask the mix" are numbers.
Needs numpy. Reads the 16-bit stereo WAV that sonomorph-render writes.
"""
import argparse
import importlib.util
import os
import sys
import wave

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("compose", os.path.join(HERE, "..", "compositions", "filament", "compose.py"))
compose = importlib.util.module_from_spec(spec)
spec.loader.exec_module(compose)

BANDS = [(20, 60, "sub"), (60, 250, "bass"), (250, 2000, "mid"), (2000, 6000, "pres"), (6000, 20000, "air")]


def db(x):
    return 20 * np.log10(max(float(x), 1e-9))


def bar_seconds(bar):
    """Seconds at the start of `bar`, through the score's tempo map."""
    t, beat, bpm = 0.0, 0.0, compose.TEMPO[0][1]
    for b, new in compose.TEMPO[1:]:
        if b >= bar * 4:
            break
        t += (b - beat) * 60.0 / bpm
        beat, bpm = b, new
    return t + (bar * 4 - beat) * 60.0 / bpm


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("wav")
    ap.add_argument("--bars", type=int, default=0, help="also print RMS every N bars")
    a = ap.parse_args()
    with wave.open(a.wav) as w:
        rate, n = w.getframerate(), w.getnframes()
        x = np.frombuffer(w.readframes(n), dtype="<i2").reshape(-1, 2).astype(np.float64) / 32768.0
    print(f"{a.wav}: {n / rate:.2f} s ({int(n / rate // 60)}:{n / rate % 60:04.1f}) at {rate} Hz, "
          f"peak {db(np.abs(x).max()):.2f} dBFS, RMS {db(np.sqrt((x ** 2).mean())):.1f} dBFS")
    bounds = compose.SECTIONS + [(compose.END, "tail")]
    print(f"{'bar':>4} {'time':>6} {'RMS':>6} {'peak':>6} {'crest':>5} {'corr':>5}  " + " ".join(f"{b[2]:>5}" for b in BANDS) + "  section")
    for (bar, name), (nxt, _) in zip(bounds, bounds[1:] + [(None, None)]):
        t0 = bar_seconds(bar)
        t1 = bar_seconds(nxt) if nxt is not None else n / rate
        seg = x[int(t0 * rate):int(t1 * rate)]
        if len(seg) < 1024:
            continue
        rms = np.sqrt((seg ** 2).mean())
        mono = seg.mean(axis=1)
        spec = np.abs(np.fft.rfft(mono * np.hanning(len(mono)))) ** 2
        freqs = np.fft.rfftfreq(len(mono), 1 / rate)
        total = spec.sum() + 1e-20
        bands = [10 * np.log10(spec[(freqs >= lo) & (freqs < hi)].sum() / total + 1e-12) for lo, hi, _ in BANDS]
        corr = float(np.corrcoef(seg[:, 0], seg[:, 1])[0, 1]) if seg[:, 0].std() > 0 and seg[:, 1].std() > 0 else 1.0
        print(f"{bar + 1:>4} {int(t0 // 60)}:{t0 % 60:04.1f} {db(rms):>6.1f} {db(np.abs(seg).max()):>6.1f} "
              f"{db(np.abs(seg).max()) - db(rms):>5.1f} {corr:>5.2f}  " + " ".join(f"{b:>5.1f}" for b in bands) + f"  {name}")
    if a.bars:
        print(f"\nRMS every {a.bars} bars:")
        row = []
        for bar in range(0, compose.END, a.bars):
            seg = x[int(bar_seconds(bar) * rate):int(bar_seconds(bar + a.bars) * rate)]
            row.append(f"{bar + 1}:{db(np.sqrt((seg ** 2).mean())):.1f}")
        for i in range(0, len(row), 8):
            print("  " + "  ".join(row[i:i + 8]))
    return 0


if __name__ == "__main__":
    sys.exit(main())

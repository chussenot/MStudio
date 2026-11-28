#!/usr/bin/env python3
"""Filament: the composition source.

Sonomorph's `.score` format is a flat list of timed notes and ramps: it has
no patterns, sections or repeats. This file is where the music is written:
harmony, motifs, patterns and the arrangement, section by section. Running
it writes `filament.score`, the native score the studio renders.

    python3 compose.py                 # writes filament.score
    python3 compose.py --solo drums    # a stem, for mix checks (see STEMS)

Everything is deterministic: the only randomness is a seeded generator used
for small velocity variations. Standard library only.
"""
import argparse
import itertools
import os
import random
import re

BPM = 114
TITLE = "Filament"
SEED = 1978

# ------------------------------------------------------------------ form
# Bars (4/4, zero-based) where each movement and section starts.
M1, M2, M3, M4, M5, END = 0, 36, 80, 128, 192, 248
SECTIONS = [
    (0, "I. Filament: a pad opens"),
    (4, "I. the motif, with space around it"),
    (12, "I. a pulse appears under the motif"),
    (24, "I. heartbeat and anticipation"),
    (36, "II. The machine: sequenced bass, four on the floor"),
    (44, "II. arpeggio, electronic percussion, the motif displaced"),
    (60, "II. cross-rhythm, denser sequences"),
    (76, "II. build"),
    (80, "III. The dancefloor: full groove, the dance theme"),
    (96, "III. middle eight: call and response"),
    (112, "III. the dance theme, in thirds"),
    (124, "III. break: the timpani announce the orchestra"),
    (128, "IV. The orchestra: celli theme over the pulse"),
    (136, "IV. violins take the theme, violas answer"),
    (144, "IV. spiccato strings and the horn call"),
    (160, "IV. tension: tremolo, low brass, soaring synth"),
    (176, "IV. subito piano, then the long crescendo to G major"),
    (192, "V. Synthesis: the motif returns, tutti, in G"),
    (208, "V. climax: the dance theme on brass and strings"),
    (224, "V. the arrangement thins"),
    (240, "V. coda: the motif resolves"),
]

# ---------------------------------------------------------------- pitches
PC = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}


def P(name):
    """'F#3' -> 54. Middle C is C4 = 60, as the studio reads names."""
    m = re.fullmatch(r"([A-G])([#b]*)(-?\d+)", name)
    pc = PC[m.group(1)] + m.group(2).count("#") - m.group(2).count("b")
    return 12 * (int(m.group(3)) + 1) + pc


def pc_of(name):
    return (PC[name[0]] + name.count("#") - name[1:].count("b")) % 12


# Chord qualities: intervals in voicing priority (most characteristic first)
# and, for arpeggios, in ascending order.
QUAL = {
    "": [4, 7, 0], "m": [3, 7, 0], "sus": [5, 7, 0],
    "maj7": [4, 11, 7, 0], "maj9": [4, 11, 2, 7], "add9": [4, 2, 7, 0],
    "m7": [3, 10, 7, 0], "m9": [3, 10, 2, 7],
    "7": [4, 10, 7, 0], "9": [4, 10, 2, 7],
    "7sus": [5, 10, 7, 0], "9sus": [5, 10, 2, 7],
    "m7b5": [3, 6, 10, 0],
}


class Chord:
    def __init__(self, text):
        m = re.fullmatch(r"([A-G][b#]?)([a-z0-9]*)(?:/([A-G][b#]?))?", text)
        self.text = text
        self.root = pc_of(m.group(1))
        self.iv = QUAL[m.group(2)]
        self.bass = pc_of(m.group(3)) if m.group(3) else self.root
        self.pcs = [(self.root + i) % 12 for i in self.iv]
        self.third = (self.root + self.iv[0]) % 12          # or the fourth of a sus chord
        self.fifth = (self.root + (6 if 6 in self.iv else 7)) % 12
        seventh = [i for i in self.iv if i in (9, 10, 11)]
        self.seventh = (self.root + (seventh[0] if seventh else 9)) % 12

    def tones(self, lo, hi):
        """Every chord tone between lo and hi, ascending."""
        return [p for p in range(lo, hi + 1) if p % 12 in self.pcs]

    def triad(self, lo, hi):
        """Root, third (or fourth) and fifth only, ascending."""
        core = {self.root, self.third, self.fifth}
        return [p for p in range(lo, hi + 1) if p % 12 in core]

    def voice(self, targets):
        """One chord tone near each target pitch, distinct pitch classes,
        the most characteristic tones first: smooth voice leading."""
        pcs = self.pcs[:len(targets)]
        while len(pcs) < len(targets):
            pcs.append(self.pcs[len(pcs) % len(self.pcs)])
        best = None
        for perm in itertools.permutations(pcs):
            ps = [near(pc, t) for pc, t in zip(perm, targets)]
            cost = sum(abs(p - t) for p, t in zip(ps, targets))
            cost += 100 * (len(ps) - len(set(ps)))      # a doubled pitch only as a last resort
            if best is None or cost < best[0]:
                best = (cost, ps)
        return sorted(best[1])

    def bass_note(self):
        """The bass in the octave E1..Eb2."""
        return 24 + self.bass if self.bass >= 4 else 36 + self.bass


def num(x):
    """A number as the score writes it: four decimals at most."""
    return f"{x:.4f}".rstrip("0").rstrip(".")


def above(pitch, pc):
    """The first pitch of class pc above `pitch`."""
    return pitch + ((pc - pitch) % 12 or 12)


def near(pc, target):
    """The pitch of class pc nearest to target."""
    base = int(round(target)) - 6
    return min((p for p in range(base, base + 13) if p % 12 == pc),
               key=lambda p: abs(p - target))


# ---------------------------------------------------------------- harmony
# One chord per bar. F major, then D minor for the orchestra, then G major.
P1 = "Fmaj9 Fmaj9 Dm9 Dm9 Bbmaj9 Bbmaj9 C9sus C7"
P1B = "Fmaj9 Am7 Dm9 Dm7/C Bbmaj9 Bbmaj9 C9sus C7"
P1C = "Fmaj9 Fmaj9/A Bbmaj9 C9sus Dm9 Dm7/C Bbmaj9 C7"
P2 = "Bbmaj7 C Am7 Dm7 Gm7 C7 Fmaj7 F7/A"
P2X = "Bbmaj7 C Am7 Dm7 Gm7 C7 Fmaj7 A7/C#"
MID = ("Dm9 Dm9 Bbmaj7 Bbmaj7 Gm9 Gm9 C9sus C7 "
       "Dm9 Dm9 Bbmaj7 Bbmaj7 Gm7 Am7 Bbmaj7 C9sus")
P3 = "Dm Bbmaj7 F C/E Dm Bbmaj7 Gm7 A7"
P4 = "Bb C Dm Dm7/C Bbmaj7 C A7sus A7"
P5 = ("Gm Gm/Bb A7sus A7 Dm Dm7/C Bbmaj7 A7 "
      "Bb Bbmaj7 C C7 Dm Dm7/C Em7b5 A7")
P6 = ("Bbmaj7 C Dm Dm Bbmaj7 C Dsus D "
      "D9sus D9sus D9sus D9sus D7 D7 D7 D7")
G1 = "Gmaj9 Gmaj9 Em9 Em9 Cmaj9 Cmaj9 D9sus D7"
G2 = "Cmaj7 D Bm7 Em7 Am7 D7 Gmaj7 G7/B"
G2X = "Cmaj7 D Bm7 Em7 Am7 Bm7 Cmaj7 D9sus"
OUT = "Gmaj9 Gmaj9 Cmaj9/G Cmaj9/G "

HARMONY_TEXT = " ".join([
    "Fmaj9 " * 8, "Bbmaj9/F " * 4,                      # 0-11
    P1, "Dm9 Dm9 Bbmaj9 Bbmaj9",                        # 12-23
    P1, "Gm9 Gm9 C9sus C9sus",                          # 24-35
    P1, P1, P1B, P1C, P1B, "C9sus " * 4,                # 36-79
    P2, P2X, MID, P2,                                   # 80-119
    "Bbmaj7 C Am7 Dm7 A7sus A7sus A7 A7",               # 120-127
    P3, P3, P4, P4, P5, P6,                             # 128-191
    G1, G1, G2, G2X,                                    # 192-223
    OUT * 4, "Gmaj9 Gmaj9 Cmaj9/G Cmaj9/G " + "Gadd9 " * 4,  # 224-247
])
HARMONY = [Chord(t) for t in HARMONY_TEXT.split()]
assert len(HARMONY) == END, len(HARMONY)

KEY_F = {5, 7, 9, 10, 0, 2, 4}
KEY_G = {7, 9, 11, 0, 2, 4, 6}


def key_at(bar):
    return KEY_G if bar >= 182 else KEY_F


def ch(bar):
    return HARMONY[min(bar, END - 1)]


# ------------------------------------------------------------- the score
class Song:
    def __init__(self):
        self.notes = []
        self.ramps = []
        self.rng = random.Random(SEED)

    def note(self, beat, dur, inst, pitch, vel):
        vel = max(1, min(127, int(round(vel))))
        self.notes.append((round(beat, 4), round(max(dur, 0.02), 4), inst, pitch, vel))

    def ramp(self, target, bar0, bar1, v0, v1, shape="smooth"):
        self.ramps.append((target, round(bar0 * 4, 4), round(bar1 * 4, 4), v0, v1, shape))

    def hum(self, vel, amount=5):
        """A velocity, a little uneven: nothing is played twice alike."""
        return vel + self.rng.uniform(-amount, amount)


S = Song()


def steps(bar, events, inst, vel=100, tr=0, gate=1.0, hum=4):
    """Notes on the sixteenth grid: (step, length in steps, pitch[, velocity
    offset]) from the start of `bar`. Pitches are names or numbers."""
    for ev in events:
        st, ln, pitch = ev[0], ev[1], ev[2]
        dv = ev[3] if len(ev) > 3 else 0
        p = (P(pitch) if isinstance(pitch, str) else pitch) + tr
        S.note(bar * 4 + st * 0.25, ln * 0.25 * gate, inst, p, S.hum(vel + dv, hum))


def beats(bar, events, inst, vel=100, tr=0, overlap=0.0, hum=4):
    """Notes in beats: (beat, length, pitch[, velocity offset]) from `bar`."""
    for ev in events:
        b, ln, pitch = ev[0], ev[1], ev[2]
        dv = ev[3] if len(ev) > 3 else 0
        p = (P(pitch) if isinstance(pitch, str) else pitch) + tr
        S.note(bar * 4 + b, ln + overlap, inst, p, S.hum(vel + dv, hum))


def chord(bar, st, ln, inst, pitches, vel, gate=1.0, strum=0.0):
    for i, p in enumerate(pitches):
        S.note(bar * 4 + st * 0.25 + i * strum, ln * 0.25 * gate, inst, p, S.hum(vel, 3))


# ============================================================== material
# The motif (F major): a 3+3+2 rise through the tonic chord that settles on
# the ninth, so it never quite closes. Three shapes follow the harmony; the
# last one (RESOLVED) is kept for the coda, where it finally reaches the tonic.
MOTIF_A = [(0, 3, "A4"), (3, 3, "C5"), (6, 2, "F5"), (8, 4, "E5"), (12, 2, "C5"), (14, 2, "D5"),
           (16, 6, "C5"), (22, 2, "A4"), (24, 8, "G4")]
MOTIF_B = [(0, 3, "A4"), (3, 3, "C5"), (6, 2, "F5"), (8, 4, "G5"), (12, 2, "E5"), (14, 2, "C5"),
           (16, 6, "D5"), (22, 2, "C5"), (24, 8, "A4")]
MOTIF_C = [(0, 3, "G4"), (3, 3, "C5"), (6, 2, "E5"), (8, 4, "D5"), (12, 2, "Bb4"), (14, 2, "C5"),
           (16, 6, "D5"), (22, 2, "E5"), (24, 8, "C5")]
MOTIF_RESOLVED = [(0, 3, "A4"), (3, 3, "C5"), (6, 2, "F5"), (8, 4, "G5"), (12, 2, "E5"), (14, 2, "C5"),
                  (16, 6, "D5"), (22, 2, "E5"), (24, 8, "F5")]
MOTIF_CYCLE = [MOTIF_A, MOTIF_B, MOTIF_A, MOTIF_C]   # over P1, two bars each

# The motif's rhythm displaced by an eighth, pushing across the barline.
DISPLACED = [(2, 2), (4, 3), (7, 3), (10, 2), (12, 2), (14, 4), (18, 4), (22, 2), (24, 8)]


def displaced(motif):
    return [(st, ln, ev[2]) for (st, ln), ev in zip(DISPLACED, motif)]


def stutter(motif):
    """Each motif note cut into machine sixteenths."""
    out = []
    for st, ln, p in motif:
        for k in range(min(ln, 6)):
            out.append((st + k, 1, p, 8 if k == 0 else -14))
    return out


def thirds_below(motif, key):
    """A diatonic third under each note."""
    out = []
    for st, ln, p in motif:
        q = P(p) - 3
        if q % 12 not in key:
            q -= 1
        out.append((st, ln, q))
    return out


# The dance theme (movement III), over P2. Bars 1, 3 start off the beat;
# bars 2 and 6 quote the motif's 3+3+2.
THEME = [
    [(2, 2, "D5"), (4, 2, "F5"), (6, 3, "A5"), (9, 3, "G5"), (12, 4, "F5")],
    [(0, 3, "E5"), (3, 3, "G5"), (6, 6, "E5"), (12, 2, "D5"), (14, 2, "E5")],
    [(2, 2, "C5"), (4, 2, "E5"), (6, 3, "G5"), (9, 3, "E5"), (12, 4, "C5")],
    [(0, 3, "D5"), (3, 3, "F5"), (6, 6, "A5"), (12, 4, "F5")],
    [(0, 2, "G5"), (2, 2, "F5"), (4, 2, "D5"), (6, 3, "Bb4"), (9, 3, "D5"), (12, 4, "F5")],
    [(0, 3, "E5"), (3, 3, "G5"), (6, 2, "Bb5"), (8, 4, "A5"), (12, 2, "G5"), (14, 2, "E5")],
    [(0, 6, "F5"), (6, 2, "E5"), (8, 4, "C5"), (12, 4, "A4")],
    [(0, 4, "C5"), (4, 4, "Eb5"), (8, 3, "F5"), (11, 5, "A5")],
]
THEME_END_DOMINANT = [(0, 4, "C#5"), (4, 4, "E5"), (8, 3, "G5"), (11, 5, "A5")]   # over A7
THEME_END_HIGH = [[(0, 6, "A5"), (6, 2, "G5"), (8, 8, "F5")],
                  [(0, 4, "A5"), (4, 4, "C6"), (8, 3, "A5"), (11, 5, "F5")]]

# The orchestral theme (movement IV, celli, D minor): the motif's contour
# (a third up, a fourth up, a step down) at a quarter of its speed.
ORCH = [
    [(0, 2, "F3"), (2, 1, "A3"), (3, 1, "D4")],
    [(0, 3, "C4"), (3, 1, "Bb3")],
    [(0, 2, "A3"), (2, 1, "C4"), (3, 1, "F4")],
    [(0, 2.5, "E4"), (2.5, 0.5, "D4"), (3, 1, "C4")],
    [(0, 2, "D4"), (2, 1, "F4"), (3, 1, "A4")],
    [(0, 3, "G4"), (3, 1, "F4")],
    [(0, 2, "Bb4"), (2, 1, "A4"), (3, 1, "G4")],
    [(0, 3, "E4"), (3, 1, "C#4")],
]
# Its counter-line: contrary motion, above.
COUNTER = [
    [(0, 4, "A5")], [(0, 2, "Bb5"), (2, 2, "F5")], [(0, 2, "C6"), (2, 2, "A5")],
    [(0, 3, "G5"), (3, 1, "E5")], [(0, 4, "F5")], [(0, 2, "D5"), (2, 2, "F5")],
    [(0, 2, "G5"), (2, 2, "Bb5")], [(0, 2, "A5"), (2, 2, "C#6")],
]
# The horn call, over P4.
HORN = [
    [(0, 1.5, "F4"), (1.5, 0.5, "F4"), (2, 2, "Bb4")],
    [(0, 3, "G4"), (3, 1, "E4")],
    [(0, 1.5, "F4"), (1.5, 0.5, "A4"), (2, 2, "D5")],
    [(0, 3, "C5"), (3, 1, "A4")],
    [(0, 1.5, "Bb4"), (1.5, 0.5, "Bb4"), (2, 2, "D5")],
    [(0, 3, "E5"), (3, 1, "C5")],
    [(0, 4, "D5")],
    [(0, 3, "C#5"), (3, 1, "A4")],
]
# Violins over the horn call's second time: a rising sequence.
SOAR = [
    [(0, 2, "D5"), (2, 2, "F5")], [(0, 2, "E5"), (2, 2, "G5")],
    [(0, 2, "F5"), (2, 2, "A5")], [(0, 3, "A5"), (3, 1, "G5")],
    [(0, 2, "F5"), (2, 2, "Bb5")], [(0, 2, "G5"), (2, 2, "C6")],
    [(0, 4, "D6")], [(0, 2, "C#6"), (2, 2, "E6")],
]
# The synth's counter-melody against the tremolo strings, over P5.
SYNTH_SONG = [
    [(0, 3, "D5"), (3, 1, "Bb4")], [(0, 2, "G4"), (2, 2, "Bb4")],
    [(0, 3, "A4"), (3, 1, "D5")], [(0, 2, "C#5"), (2, 2, "E5")],
    [(0, 3, "F5"), (3, 1, "D5")], [(0, 2, "E5"), (2, 2, "C5")],
    [(0, 3, "D5"), (3, 1, "F5")], [(0, 4, "E5")],
    [(0, 3, "F5"), (3, 1, "D5")], [(0, 2, "F5"), (2, 2, "A5")],
    [(0, 3, "G5"), (3, 1, "E5")], [(0, 2, "G5"), (2, 2, "Bb5")],
    [(0, 3, "A5"), (3, 1, "F5")], [(0, 2, "E5"), (2, 2, "C5")],
    [(0, 2, "D5"), (2, 2, "Bb5")], [(0, 4, "A5")],
]


# ================================================================== drums
KICK_NOTE = P("A1")


def kick(bar, at=(0, 4, 8, 12), vel=118, top=True):
    for st in at:
        S.note(bar * 4 + st * 0.25, 0.4, "kit_kick", KICK_NOTE, vel)
        if top:
            S.note(bar * 4 + st * 0.25, 0.1, "kit_kick_top", P("A3"), vel - 10)


def snare(bar, at=(4, 12), vel=108, body=True):
    for st in at:
        b = bar * 4 + st * 0.25
        S.note(b, 0.3, "kit_snare_wires", 60, S.hum(vel, 3))
        if body:
            S.note(b, 0.25, "kit_snare", P("G3"), S.hum(vel - 6, 3))


def clap(bar, at=(4, 12), vel=100):
    for st in at:
        b = bar * 4 + st * 0.25
        for k, dv in ((-0.055, -34), (-0.03, -22), (0, 0)):   # three hands, then the clap
            S.note(b + k, 0.2, "kit_clap", 60, vel + dv)


def hats(bar, vel=84, sixteenths=True, open_off=True, first=0, last=16):
    for st in range(first, last):
        off = st % 4 == 2
        if off and open_off:
            S.note(bar * 4 + st * 0.25, 0.22, "kit_hat_open", 60, S.hum(vel - 6, 4))
        elif st % 2 == 0:
            S.note(bar * 4 + st * 0.25, 0.1, "kit_hat", 60, S.hum(vel + (4 if off else -8), 4))
        elif sixteenths:
            S.note(bar * 4 + st * 0.25, 0.1, "kit_hat", 60, S.hum(vel - 34, 5))


def shaker(bar, vel=70):
    for st in range(16):
        S.note(bar * 4 + st * 0.25, 0.1, "kit_shaker", 60, S.hum(vel + (10 if st % 4 == 2 else 0) - (14 if st % 2 else 0), 5))


def roll(bar, first, last, v0, v1, div=1.0, body=True):
    """A snare crescendo from step `first` to `last`, `div` sixteenths apart."""
    n = int((last - first) / div)
    for k in range(n):
        v = v0 + (v1 - v0) * k / max(1, n - 1)
        b = bar * 4 + (first + k * div) * 0.25
        S.note(b, 0.1, "kit_snare_wires", 60, v)
        if body and k % 2 == 0:
            S.note(b, 0.1, "kit_snare", P("G3"), v - 10)


def toms(bar, pattern, vel=104):
    """A blip fill: (step, pitch)."""
    for st, p in pattern:
        S.note(bar * 4 + st * 0.25, 0.3, "kit_tom", P(p) if isinstance(p, str) else p, S.hum(vel, 4))


def crash(bar, vel=100, big=False):
    S.note(bar * 4, 8, "percussion", 49, vel)
    if big:
        S.note(bar * 4, 6, "percussion", 35, vel)


def swell(bar_end, length_beats, key=53, vel=100, peak=None):
    """A cymbal crescendo sample placed so that its peak lands on bar_end."""
    peak = peak if peak is not None else SWELL_PEAK[key]
    start = bar_end * 4 - peak * BPM / 60.0
    S.note(start, peak * BPM / 60.0 + length_beats, "percussion", key, vel)


# Seconds into each crescendo sample where it peaks (measured: see NOTES.md).
SWELL_PEAK = {52: 1.35, 53: 3.55, 54: 7.2}


def fill(bar, kind, tr=0):
    """The last half-bar of a phrase (`tr` moves the toms with the key)."""
    if kind == "snare":
        roll(bar, 12, 16, 70, 118)
    elif kind == "toms":
        toms(bar, [(st, P(p) + tr) for st, p in ((10, "D4"), (11, "D4"), (12, "A3"), (13, "A3"), (14, "F3"), (15, "D3"))])
        snare(bar, at=(8,), vel=112)
    elif kind == "push":
        snare(bar, at=(10, 13, 14, 15), vel=104)
    elif kind == "big":
        roll(bar, 8, 12, 64, 100)
        toms(bar, [(st, P(p) + tr) for st, p in ((12, "F4"), (13, "D4"), (14, "A3"), (15, "F3"))], 112)


def groove(bar, level=1.0, snare_on=True, clap_on=True, shake=True, sixteenths=True, open_off=True, kick_vel=120):
    """The dancefloor: four on the floor, backbeat, hats."""
    kick(bar, vel=kick_vel * level)
    if snare_on:
        snare(bar, vel=108 * level)
    if clap_on:
        clap(bar, vel=98 * level)
    hats(bar, vel=84 * level, sixteenths=sixteenths, open_off=open_off)
    if shake:
        shaker(bar, vel=68 * level)


# =================================================================== bass
def approach(root, nxt, key):
    """A step into the next bar's bass: a semitone below when that is in the
    key, else a tone; from above when the line is falling."""
    if nxt == root:
        return root + 7
    below = nxt - 1 if (nxt - 1) % 12 in key else nxt - 2
    above = nxt + 2 if (nxt + 2) % 12 in key else nxt + 1
    return below if nxt > root or nxt - root < -7 else above


SEQ_SPARSE = [(0, 0, 108), (2, 12, 80), (4, 0, 100), (6, 12, 84),
              (8, 0, 108), (10, 12, 80), (12, 0, 100), (14, 12, 88)]
SEQ_FULL = [(0, 0, 112), (1, 0, 62), (2, 12, 92), (3, 0, 70), (4, 0, 104), (5, 12, 72), (6, 0, 64), (7, 12, 88),
            (8, 0, 112), (9, 0, 62), (10, 12, 92), (11, 0, 70), (12, 0, 104), (13, 7, 76), (14, 12, 92), (15, 10, 72)]
SEQ_BUSY = [(0, 0, 114), (1, 12, 66), (2, 0, 88), (3, 7, 74), (4, 0, 106), (5, 12, 74), (6, 10, 70), (7, 12, 90),
            (8, 0, 114), (9, 0, 64), (10, 12, 94), (11, 7, 72), (12, 0, 106), (13, 12, 78), (14, None, 96), (15, None, 84)]


def seq_bass(bar, pattern, level=1.0):
    c, n = ch(bar), ch(bar + 1)
    root = c.bass_note()
    app = approach(root, n.bass_note(), key_at(bar))
    for st, off, vel in pattern:
        if off is None:                       # the last two steps walk into the next bar
            p = app + (12 if st == 14 and app < root + 5 else 0) if st == 14 else app
        elif off == 10:
            p = above(root, c.seventh)
        elif off == 7:
            p = above(root, c.fifth)
        else:
            p = root + off
        S.note(bar * 4 + st * 0.25, 0.25 * 0.62, "seq_bass", p, S.hum(vel * level, 3))


def disco_bass(bar, kind, level=1.0):
    c, n = ch(bar), ch(bar + 1)
    r = c.bass_note()
    app = approach(r, n.bass_note(), key_at(bar))
    fifth = above(r, c.fifth)
    third = above(r, c.third if c.third != c.bass else c.root)
    six = above(r + 5, c.seventh if c.seventh != c.bass else c.root)
    pats = {
        "a": [(0, 2, r, 116), (2, 1, r, 72), (3, 1, r + 12, 96), (4, 2, r, 106), (6, 2, r + 12, 100),
              (8, 2, r, 112), (10, 1, fifth, 84), (11, 1, r + 12, 96), (12, 2, r + 12, 100), (14, 1, fifth, 86), (15, 1, app, 94)],
        "b": [(0, 2, r, 116), (2, 2, r + 12, 96), (4, 2, r, 108), (6, 2, r + 12, 98),
              (8, 2, r, 112), (10, 2, r + 12, 96), (12, 2, third, 104), (14, 2, app, 100)],
        "c": [(0, 3, r, 116), (3, 1, r + 12, 92), (6, 2, fifth, 98), (8, 3, six, 106), (11, 1, r + 12, 94),
              (12, 2, fifth, 100), (14, 2, app, 100)],
        "d": [(0, 2, r, 116), (2, 1, r + 12, 90), (3, 1, r, 78), (4, 2, fifth, 102), (6, 1, r + 12, 96), (7, 1, six, 88),
              (8, 2, r + 12, 110), (10, 2, six, 96), (12, 1, fifth, 100), (13, 1, third, 92), (14, 1, app + (0 if app > r else 12), 96), (15, 1, app, 98)],
        "long": [(0, 6, r, 112), (6, 2, r + 12, 90), (8, 6, r, 106), (14, 2, app, 96)],
        "pedal": [(st, 2, r + (12 if st % 4 == 2 else 0), 108 if st % 4 == 0 else 88) for st in range(0, 16, 2)],
    }
    for st, ln, p, vel in pats[kind]:
        # A touch of overlap lets the mono voice glide into walked notes.
        slide = 0.04 if kind in ("d", "c") and ln == 1 else -0.06
        S.note(bar * 4 + st * 0.25, ln * 0.25 + slide, "band_bass", p, S.hum(vel * level, 3))


# ============================================================ chord parts
class Voicer:
    """A part that follows the harmony with as little motion as it can."""

    def __init__(self, home):
        self.home = list(home)
        self.prev = list(home)

    def __call__(self, c):
        targets = [0.55 * p + 0.45 * h for p, h in zip(self.prev, self.home)]
        self.prev = c.voice(targets)
        return self.prev


def pad(bar, voicer, vel=78, length=4.0):
    for p in voicer(ch(bar)):
        S.note(bar * 4, length + 0.2, "pad_warm", p, S.hum(vel, 2))


CLAV = {   # step: velocity offset (ghosts are the low ones)
    "a": {0: 6, 3: 0, 4: -34, 6: 4, 7: -36, 10: 2, 11: -34, 13: 0, 14: -30},
    "b": {0: 6, 2: -34, 3: 2, 6: 4, 8: -32, 9: 0, 11: -34, 12: 4, 14: 0, 15: -32},
    "c": {1: -32, 2: 4, 3: -34, 6: 6, 7: -34, 8: 0, 10: 4, 13: 2, 15: -30},
}


def clav(bar, voicer, kind, vel=96):
    v = voicer(ch(bar))
    for st, dv in CLAV[kind].items():
        if dv < -20:
            S.note(bar * 4 + st * 0.25, 0.09, "band_clav", v[-1], S.hum(vel + dv, 4))
        else:
            chord(bar, st, 1, "band_clav", v, vel + dv, gate=0.55)


def stab(bar, st, ln, voicer_notes, vel=100):
    chord(bar, st, ln, "band_stab", voicer_notes, vel, gate=0.85)


def keys(bar, st, ln, pitches, vel=92, strum=0.0):
    """The 'piano': a struck body, and a tine an octave up on the top notes."""
    for i, p in enumerate(pitches):
        b = bar * 4 + st * 0.25 + i * strum
        S.note(b, ln * 0.25, "band_piano", p, S.hum(vel, 3))
        if i >= len(pitches) - 2:
            S.note(b, ln * 0.25, "band_piano_tine", p + 12, S.hum(vel - 6, 3))


ARP_ACCENT = {0: 14, 3: 10, 6: 12, 8: 6, 11: 8, 14: 10}      # the motif's 3+3+2, twice
ARP_ORDERS = [
    [0, 1, 2, 3, 2, 1, 2, 3, 0, 1, 2, 3, 3, 2, 1, 2],
    [0, 2, 1, 3, 2, 3, 1, 2, 0, 2, 1, 3, 3, 1, 2, 0],
    [3, 2, 1, 0, 1, 2, 3, 2, 3, 2, 1, 0, 0, 1, 2, 3],
]


def arp(bar, order, lo=60, vel=80, inst="pluck", every=1):
    tones = ch(bar).tones(lo, lo + 19)[:4]
    for st in range(0, 16, every):
        p = tones[ARP_ORDERS[order][st] % len(tones)]
        S.note(bar * 4 + st * 0.25, 0.25 * 0.55, inst, p, S.hum(vel - 12 + ARP_ACCENT.get(st, 0), 3))


def cross(bar, lo=74, vel=76):
    """Dotted eighths against the bar, over two bars: three against four."""
    for k, st in enumerate(range(0, 32, 3)):
        b = bar + st // 16
        tones = ch(b).tones(lo, lo + 15)
        p = tones[[0, 2, 1, 3, 2, 0, 3, 1, 2, 3, 0][k] % len(tones)]
        S.note(bar * 4 + st * 0.25, 0.5, "glass", p, S.hum(vel + (8 if k % 4 == 0 else 0), 3))


# ================================================================ strings
def sustain(bar, inst, pitch, vel, length=4.0, early=0.1):
    """A sustained string note, begun a little early: the bow takes time."""
    S.note(max(0.0, bar * 4 - early), length + early, inst, pitch, S.hum(vel, 3))


def string_chord(bar, voicer, vel=74, bass=True, low=True, length=4.0, suffix=""):
    c = ch(bar)
    v = voicer(c)
    for inst, p in zip(("strings_low", "strings_mid", "strings_high"), v):
        if inst == "strings_low" and not low:
            continue
        sustain(bar, inst + suffix, p, vel, length)
    if bass and not suffix:
        sustain(bar, "strings_bass", c.bass_note() + (12 if c.bass_note() < 31 else 0), vel, length)


def spiccato(bar, inst, lo, pattern, vel=88, every=2, hum=6):
    """An ostinato on the chord's triad: `pattern` indexes its tones."""
    tones = ch(bar).triad(lo, lo + 16)
    for k, st in enumerate(range(0, 16, every)):
        p = tones[pattern[k % len(pattern)] % len(tones)]
        acc = 10 if st in (0, 6, 12) else (4 if st % 4 == 0 else -6)
        S.note(bar * 4 + st * 0.25, 0.2, inst, p, S.hum(vel + acc, hum))


def brass_chord(bar, vel, length=4.0, trumpets=False, low=True, st=0):
    c = ch(bar)
    b = bar * 4 + st * 0.25
    horns = c.voice([P("F3") + 2, P("C4") + 1])
    for p in horns:
        S.note(b, length, "brass_horns", p, S.hum(vel, 2))
    if low:
        S.note(b, length, "brass_trombones", near(c.root, P("D3")), S.hum(vel, 2))
        S.note(b, length, "brass_trombones", near(c.fifth, P("A3")), S.hum(vel - 4, 2))
    if trumpets:
        for p in c.voice([P("C5"), P("F5")]):
            S.note(b, length, "brass_trumpets", p, S.hum(vel, 2))


def low_brass_hits(bar, at=(0, 6, 12), vel=104, tuba=True):
    c = ch(bar)
    root = c.bass_note() + 12
    for st in at:
        b = bar * 4 + st * 0.25
        S.note(b, 0.3, "brass_trombones_stac", near(c.bass, P("D3")), S.hum(vel, 3))
        S.note(b, 0.3, "brass_trombones_stac", near(c.fifth, P("A3")), S.hum(vel - 6, 3))
        if tuba:
            S.note(b, 0.3, "brass_low_stac", root if root >= 31 else root + 12, S.hum(vel, 3))


def fanfare(bar, vel=104, start=8, tr=0):
    """Trumpets, staccato: two sixteenths, an eighth and a landing."""
    t = ch(bar).triad(P("A4") + tr, P("A5") + tr)
    for st, ln, i in ((start, 1, 0), (start + 1, 1, 0), (start + 2, 2, 1), (start + 4, 3, 2)):
        if st < 16:
            S.note(bar * 4 + st * 0.25, ln * 0.25 * 0.8, "brass_trumpets_stac", t[i % len(t)], S.hum(vel + (6 if ln > 1 else -6), 3))


def timp(bar, st=0, vel=104, pc=None):
    pc = ch(bar).bass if pc is None else pc
    S.note(bar * 4 + st * 0.25, 2.0, "timpani", near(pc, P("C3")) if 39 <= near(pc, P("C3")) <= 57 else near(pc, P("C3")) + 12, vel)


# ============================================================ MOVEMENT I
def movement_1():
    pv = Voicer([P("A3"), P("C4"), P("E4"), P("G4")])
    # The pad opens out of nothing; a low drone under it.
    S.note(0, 46, "drone", P("F2"), 70)
    S.note(0, 46, "drone", P("C3"), 56)
    for bar in range(0, 36):
        if bar < 12 and bar % 4:
            continue                          # the opening chords are held four bars
        end = 35.5 if bar == 35 else None
        pad(bar, pv, vel=66 if bar < 24 else 74, length=16.0 if bar < 12 else (1.9 if end else 4.0))
    S.ramp("pad_warm.cutoff", 0, 12, -1.6, -0.2)
    S.ramp("pad_warm.gain", 0, 3, -14, 0)
    S.ramp("synths.gain", 0, 0, -4, -4)
    S.ramp("synths.gain", 24, 36, -4, 0)
    S.ramp("leads.gain", 0, 0, -3, -3)
    S.ramp("leads.gain", 24, 36, -3, 0)
    S.ramp("drone.gain", 0, 4, -10, 0)
    S.ramp("drone.gain", 9, 12, 0, -40)

    # The motif, alone, with as much silence as sound.
    S.ramp("lead_warm.cutoff", 0, 4, -1.1, -1.1, "lin")
    S.ramp("lead_warm.cutoff", 4, 24, -1.1, 0.0)
    steps(4, MOTIF_A, "lead_warm", 84)
    steps(8, MOTIF_A, "lead_warm", 88)
    steps(6, [(8, 2, "C6"), (14, 2, "A5")], "glass", 60)
    steps(7, [(6, 2, "G5")], "glass", 54)
    steps(10, [(8, 2, "D6"), (14, 2, "A5")], "glass", 62)
    steps(11, [(6, 2, "F5"), (12, 2, "C6")], "glass", 56)

    # A pulse: one note, C, which belongs to every chord of the progression.
    S.ramp("pluck.cutoff", 0, 12, -2.4, -2.4, "lin")
    S.ramp("pluck.cutoff", 12, 36, -2.4, -0.4)
    S.ramp("pluck.gain", 12, 20, -12, 0)
    for bar in range(12, 36):
        last = 8 if bar == 35 else 16
        for st in range(0, last, 2 if bar < 24 else 1):
            hi = bar >= 24 and st % 2 == 1
            acc = ARP_ACCENT.get(st, 0)
            S.note(bar * 4 + st * 0.25, 0.14, "pluck", P("C5") if hi else P("C4"), S.hum((62 if hi else 76) + acc, 3))
    # The motif now runs on, phrase after phrase.
    for k, m in enumerate(MOTIF_CYCLE):
        steps(12 + 2 * k, m, "lead_warm", 92)
        steps(24 + 2 * k, m, "lead_warm", 98)
        steps(24 + 2 * k, m, "lead_warm", 70, tr=-12)
    steps(20, [(0, 3, "A5"), (3, 3, "C6"), (6, 2, "F6")], "glass", 64)
    steps(21, [(8, 2, "E6"), (12, 4, "D6")], "glass", 58)
    steps(22, [(0, 3, "A5"), (3, 3, "D6"), (6, 2, "F6")], "glass", 66)
    steps(23, [(8, 2, "D6"), (12, 4, "C6")], "glass", 60)

    # Heartbeat: a kick on one and three, hats ticking in, then four on the floor.
    for bar in range(24, 36):
        if bar < 32:
            kick(bar, at=(0, 8), vel=78 + 2 * (bar - 24), top=False)
        else:
            kick(bar, at=(0, 4) if bar == 35 else (0, 4, 8, 12), vel=92 + 4 * (bar - 32), top=False)
    for bar in range(28, 36):
        for st in range(0, 8 if bar == 35 else 16):
            if st % 2 == 0 or bar >= 32:
                S.note(bar * 4 + st * 0.25, 0.1, "kit_hat", 60, S.hum(34 + 6 * (bar - 28) + (10 if st % 4 == 2 else 0), 3))
    # The head of the motif, climbing, over ii-V; a riser; then two beats of silence.
    steps(32, [(0, 3, "Bb4"), (3, 3, "D5"), (6, 2, "G5"), (8, 8, "F5")], "lead_warm", 98)
    steps(33, [(0, 3, "Bb4"), (3, 3, "D5"), (6, 2, "A5"), (8, 8, "G5")], "lead_warm", 102)
    steps(34, [(0, 3, "C5"), (3, 3, "E5"), (6, 2, "G5"), (8, 3, "C5"), (11, 3, "E5"), (14, 2, "A5")], "lead_warm", 106)
    steps(35, [(0, 3, "C5"), (3, 3, "E5"), (6, 2, "Bb5")], "lead_warm", 112)
    S.note(32 * 4, 15.5, "air", 60, 90)
    S.ramp("air.cutoff", 32, 35.5, -1.5, 2.2, "lin")
    S.ramp("air.gain", 32, 35.5, -14, 0, "lin")
    for bar in (32, 34):
        S.note(bar * 4, 8 if bar == 32 else 6, "seq_bass", ch(bar).bass_note() + 12, 80)


# =========================================================== MOVEMENT II
def movement_2():
    pv = Voicer([P("A3"), P("C4"), P("E4"), P("G4")])
    S.ramp("seq_bass.cutoff", 0, 36, -0.6, -0.6, "lin")
    S.ramp("seq_bass.cutoff", 36, 76, -0.6, 0.7)
    S.ramp("pluck.cutoff", 36, 76, -0.6, 0.5)
    S.ramp("pad_warm.cutoff", 36, 80, -0.2, 0.4)
    for bar in range(36, 76):
        pad(bar, pv, vel=70)
        # Drums: restrained, one element at a time.
        kick(bar, vel=104 if bar < 60 else 110, top=bar >= 44)
        if bar < 52:
            hats(bar, vel=66, sixteenths=False, open_off=False)
            for st in (2, 6, 10, 14):
                S.note(bar * 4 + st * 0.25, 0.1, "kit_hat", 60, S.hum(74, 4))
        else:
            hats(bar, vel=72 if bar < 60 else 78, sixteenths=True, open_off=bar >= 60)
        if bar >= 52:
            clap(bar, vel=84 if bar < 60 else 92)
        if bar >= 60:
            shaker(bar, vel=60)
            snare(bar, at=(4, 12), vel=70, body=False)
        if bar >= 68 and bar % 2 == 1:
            snare(bar, at=(15,), vel=62, body=False)
        # The sequenced bass grows from eighths to walking sixteenths.
        seq_bass(bar, SEQ_SPARSE if bar < 44 else (SEQ_FULL if bar < 60 or bar % 4 != 3 else SEQ_BUSY))
    # Electronic percussion, tuned to the chords: a syncopated answer to the kick.
    for bar in range(44, 76):
        t = ch(bar).triad(P("C4"), P("C5"))
        pat = [(3, 1), (6, 0), (11, 2), (14, 1)] if bar % 2 == 0 else [(3, 0), (7, 1), (10, 2), (14, 0), (15, 1)]
        if bar >= 60 and bar % 4 == 3:
            pat = pat + [(12, 2), (13, 1)]
        for st, i in pat:
            S.note(bar * 4 + st * 0.25, 0.25, "kit_tom", t[i % len(t)], S.hum(86, 6))

    # The motif, machined: stuttered sixteenths on the sequencer voice.
    steps(40, stutter(MOTIF_A), "pluck", 92, gate=0.6)
    steps(42, stutter(MOTIF_C), "pluck", 94, gate=0.6)
    # Arpeggios enter; the pattern turns over every four bars.
    for bar in range(44, 76):
        arp(bar, (bar // 4) % 3, lo=60 if bar < 60 else 64, vel=74 if bar < 60 else 80)
    # The lead: the motif as it was, then pushed off the beat.
    for k, m in enumerate(MOTIF_CYCLE):
        steps(44 + 2 * k, m, "lead_warm", 100)
        steps(52 + 2 * k, displaced(m), "lead_warm", 102)
    # A third layer: glass, three against four. The lead rests and listens.
    for bar in range(60, 76, 2):
        cross(bar, vel=74 if bar < 68 else 80)
    # The motif displaced again, now harmonised a third below.
    cyc = [MOTIF_A, MOTIF_B, MOTIF_A, MOTIF_C]
    for k, m in enumerate(cyc):
        steps(68 + 2 * k, displaced(m), "lead_warm", 104)
        steps(68 + 2 * k, [(st, ln, p) for (st, ln), (_, _, p) in zip(DISPLACED, thirds_below(m, KEY_F))], "lead_warm", 84)
    fill(43, "push")
    fill(51, "snare")
    fill(59, "toms")
    fill(67, "snare")
    fill(75, "toms")

    # Build on the dominant: the bass climbs, a snare roll, a riser, a breath.
    for bar in range(76, 80):
        S.note(bar * 4, 4.2 if bar < 79 else 2.0, "pad_warm", P("G3"), 76)
        for p in ("Bb3", "D4", "F4"):
            S.note(bar * 4, 4.2 if bar < 79 else 2.0, "pad_warm", P(p), 76)
        if bar < 79:
            kick(bar, vel=110)
            hats(bar, vel=78)
        else:
            kick(bar, at=(0, 4), vel=112)
        for st in range(0, 8 if bar == 79 else 16):
            oct_ = 12 * ((st + (bar - 76) * 16) // 16 % 2) if st % 2 else 0
            S.note(bar * 4 + st * 0.25, 0.15, "seq_bass", P("C2") + oct_, S.hum(96 + (bar - 76) * 5, 3))
        arp(bar, 0, lo=64 + 3 * (bar - 76), vel=84 + 4 * (bar - 76)) if bar < 79 else None
    S.ramp("seq_bass.cutoff", 76, 79.5, 0.7, 1.8, "lin")
    roll(76, 0, 32, 40, 84)
    roll(78, 0, 16, 84, 104)
    roll(79, 0, 8, 104, 122, div=0.5)
    steps(76, [(0, 3, "G4"), (3, 3, "C5"), (6, 2, "E5"), (8, 8, "D5")], "lead_warm", 102)
    steps(77, [(0, 3, "Bb4"), (3, 3, "D5"), (6, 2, "G5"), (8, 8, "F5")], "lead_warm", 106)
    steps(78, [(0, 3, "C5"), (3, 3, "E5"), (6, 2, "G5"), (8, 3, "D5"), (11, 3, "F5"), (14, 2, "Bb5")], "lead_warm", 110)
    steps(79, [(0, 3, "E5"), (3, 3, "G5"), (6, 2, "C6")], "lead_warm", 116)
    S.note(76 * 4, 14, "air", 60, 96)
    S.ramp("air.cutoff", 76, 79.5, -1.5, 2.4, "lin")
    S.ramp("air.gain", 76, 79.5, -12, 1, "lin")
    toms(79, [(10, "C4"), (11, "C4"), (12, "G3"), (13, "G3"), (14, "E3"), (15, "C3")], 112)
    S.ramp("seq_bass.cutoff", 80, 80, 0.3, 0.3)
    S.ramp("pluck.cutoff", 80, 80, 0.2, 0.2)


# ========================================================== MOVEMENT III
def theme(bar0, inst, vel, tr=0, ending=None, bars=THEME):
    for k, events in enumerate(bars):
        if ending and k >= 8 - len(ending):
            events = ending[k - (8 - len(ending))]
        steps(bar0 + k, events, inst, vel, tr=tr, gate=0.92)


def movement_3():
    pv = Voicer([P("F3"), P("A3"), P("D4"), P("F4")])
    cv = Voicer([P("D4"), P("F4"), P("A4")])
    sv = Voicer([P("F4"), P("A4"), P("D5")])
    kv = Voicer([P("A3"), P("D4"), P("F4"), P("A4")])
    S.ramp("lead_warm.cutoff", 80, 80, 0.5, 0.5)
    crash(80, 104, big=True)
    crash(96, 90)
    crash(112, 104, big=True)
    bass_plan = "aabaacbd"
    clav_plan = "aabaacab"
    for bar in range(80, 126):
        middle = 96 <= bar < 112
        quiet = 96 <= bar < 104
        pad(bar, pv, vel=62 if not quiet else 70)
        groove(bar, snare_on=not quiet, clap_on=True, shake=not quiet, kick_vel=122)
        if quiet:
            disco_bass(bar, "long" if bar % 2 == 0 else "c")
        else:
            disco_bass(bar, bass_plan[bar % 8] if not middle else "bcbd"[bar % 4])
        if not quiet:
            clav(bar, cv, clav_plan[bar % 8], vel=92 if not middle else 88)
        # Piano: the chord on the downbeat, the next one pushed an eighth early.
        k = kv(ch(bar))
        if bar % 2 == 0 or middle:
            keys(bar, 0, 5, k, vel=84 if not quiet else 90, strum=0.012)
        nk = ch(bar + 1).voice([P("A3"), P("D4"), P("F4"), P("A4")])
        keys(bar, 14, 3, nk, vel=88)
        if bar % 8 in (3, 7) and not quiet:
            keys(bar, 6, 2, k, vel=80)
    # The dance theme. Stabs answer in the bars where it starts late.
    theme(80, "lead_warm", 108)
    theme(88, "lead_warm", 110, ending=[THEME[6], THEME_END_DOMINANT])
    for bar in list(range(80, 96)) + list(range(112, 124)):
        s = sv(ch(bar))
        if bar % 8 in (0, 2):
            stab(bar, 0, 2, s, 102)
        if bar % 8 in (1, 3, 5):
            stab(bar, 14, 2, sv(ch(bar + 1)), 98)
        if bar % 8 == 6:
            stab(bar, 6, 2, s, 96)
            stab(bar, 10, 2, s, 100)
        if bar % 8 == 7:
            stab(bar, 3, 1, s, 92)
            stab(bar, 6, 2, s, 100)
    for bar in range(88, 96):
        arp(bar, 1, lo=64, vel=68)

    # Middle eight: the groove thins; lead and glass trade short phrases.
    calls = [
        (96, [(0, 3, "A4"), (3, 3, "D5"), (6, 2, "F5"), (8, 6, "E5")]),
        (98, [(0, 3, "A4"), (3, 3, "D5"), (6, 2, "F5"), (8, 6, "G5")]),
        (100, [(0, 3, "Bb4"), (3, 3, "D5"), (6, 2, "G5"), (8, 6, "F5")]),
        (102, [(0, 3, "G4"), (3, 3, "C5"), (6, 2, "E5"), (8, 3, "D5"), (11, 5, "Bb4")]),
    ]
    for bar, ev in calls:
        steps(bar, ev, "lead_warm", 104)
        t = ch(bar + 1).tones(P("D5"), P("A6"))
        steps(bar + 1, [(2, 2, t[1]), (4, 2, t[2]), (6, 2, t[3]), (9, 3, t[2]), (12, 4, t[4 % len(t)])], "glass", 78)
        s = sv(ch(bar + 1))
        stab(bar + 1, 10, 2, s, 86)
    # Its second half climbs back: a longer line, the snare returns.
    line = [
        [(0, 3, "D5"), (3, 3, "F5"), (6, 2, "A5"), (8, 4, "G5"), (12, 2, "F5"), (14, 2, "E5")],
        [(0, 6, "F5"), (6, 2, "E5"), (8, 8, "D5")],
        [(0, 3, "D5"), (3, 3, "F5"), (6, 2, "Bb5"), (8, 4, "A5"), (12, 2, "G5"), (14, 2, "F5")],
        [(0, 6, "A5"), (6, 2, "G5"), (8, 8, "F5")],
        [(0, 3, "G5"), (3, 3, "Bb5"), (6, 2, "D6"), (8, 8, "Bb5")],
        [(0, 3, "A5"), (3, 3, "C6"), (6, 2, "E6"), (8, 8, "C6")],
        [(0, 3, "Bb5"), (3, 3, "D6"), (6, 2, "F6"), (8, 4, "D6"), (12, 4, "Bb5")],
        [(0, 3, "C6"), (3, 3, "Bb5"), (6, 2, "G5"), (8, 3, "E5"), (11, 3, "G5"), (14, 2, "Bb5")],
    ]
    for k, ev in enumerate(line):
        steps(104 + k, ev, "lead_bright", 100, tr=-12 if k < 4 else 0)
        arp(104 + k, 2, lo=62, vel=70 + 2 * k)

    # The theme again, in thirds, arpeggios underneath.
    theme(112, "lead_warm", 112)
    for k in range(8):
        steps(112 + k, thirds_below(THEME[k], KEY_F) if k != 7 else [(0, 4, "A4"), (4, 4, "C5"), (8, 3, "Eb5"), (11, 5, "F5")], "lead_warm", 86)
        arp(112 + k, 0, lo=67, vel=72)
    theme(120, "lead_warm", 114, bars=THEME[:4])
    theme(120, "lead_bright", 96, bars=THEME[:4], tr=12)
    for k in range(4):
        arp(120 + k, 1, lo=67, vel=76)
    for bar, kind in ((87, "snare"), (95, "big"), (103, "toms"), (111, "big"), (119, "snare"), (123, "push")):
        fill(bar, kind)

    # Break. The groove runs two bars on the dominant, then leaves the floor
    # to a held chord, a timpani roll and a cymbal: the orchestra's entrance.
    steps(124, [(0, 3, "A5"), (3, 3, "G5"), (6, 2, "E5"), (8, 3, "D5"), (11, 3, "E5"), (14, 2, "G5")], "lead_warm", 112)
    steps(125, [(0, 3, "A5"), (3, 3, "G5"), (6, 2, "E5"), (8, 8, "A5")], "lead_warm", 114)
    roll(125, 8, 16, 70, 116)
    for p in ("A3", "D4", "E4", "G4"):
        S.note(126 * 4, 8, "pad_warm", P(p), 80)
    for p in ("A4", "C#5", "E5", "G5"):
        S.note(126 * 4, 1.5, "band_stab", P(p), 108)
    S.note(126 * 4, 3.5, "band_bass", P("A1"), 110)
    kick(126, at=(0,), vel=124)
    crash(126, 96)
    S.note(126 * 4, 3.2, "timpani_roll", P("A2"), 70)
    S.note(127 * 4, 4.2, "timpani_roll", P("A2"), 112)
    timp(128, vel=118, pc=2)
    swell(128, 6, key=53, vel=96)
    S.ramp("pad_warm.cutoff", 126, 128, 0.4, -1.2, "lin")
    S.ramp("pad_warm.cutoff", 128, 128, 0.0, 0.0)
    steps(127, [(8, 2, "A4"), (10, 2, "C#5"), (12, 2, "E5"), (14, 2, "G5")], "glass", 84)


# =========================================================== MOVEMENT IV
def melody(bar0, lines, inst, vel, tr=0, overlap=0.08, hum=4):
    for k, ev in enumerate(lines):
        beats(bar0 + k, ev, inst, vel, tr=tr, overlap=overlap, hum=hum)


def movement_4():
    pv = Voicer([P("F3"), P("A3"), P("D4"), P("F4")])
    hi = Voicer([P("D4"), P("A4"), P("F5")])          # celli / violas / violins
    up = Voicer([P("A3"), P("F4"), P("D5")])
    kv = Voicer([P("D5"), P("F5"), P("A5")])
    S.ramp("pluck.cutoff", 128, 128, -0.5, -0.5)
    S.ramp("pluck.cutoff", 144, 160, -0.5, 0.3)
    S.ramp("seq_bass.cutoff", 128, 128, -0.2, -0.2)
    S.ramp("orchestra.gain", 128, 128, 0, 0)

    # --- 128: the celli sing the theme; the machine keeps time underneath.
    for bar in range(128, 144):
        second = bar >= 136
        kick(bar, vel=106, top=second)
        hats(bar, vel=66, sixteenths=second, open_off=False)
        shaker(bar, vel=56)
        if second:
            clap(bar, at=(12,), vel=78)
        seq_bass(bar, SEQ_SPARSE, level=0.92)
        pad(bar, pv, vel=54)
        if bar % 2 == 0:
            arp(bar, 0, lo=62, vel=58, every=2)
        c = ch(bar)
        sustain(bar, "strings_bass", c.bass_note() + (12 if c.bass_note() < 31 else 0), 72 if not second else 82)
        if not second:
            v = up(c)
            sustain(bar, "strings_mid", v[1], 66)
            sustain(bar, "strings_high", v[2], 62)
    melody(128, ORCH, "strings_low", 96)
    melody(136, ORCH, "strings_high", 100, tr=12)
    melody(136, COUNTER, "strings_mid", 84, tr=-12)
    for bar in range(136, 144):                 # celli: a walking line in eighths, pizzicato
        t = ch(bar).triad(P("A2"), P("A3"))
        for k, st in enumerate(range(0, 16, 2)):
            S.note(bar * 4 + st * 0.25, 0.4, "strings_low_pizz", t[[0, 1, 2, 1, 0, 2, 1, 2][k] % len(t)], S.hum(84, 6))
    keys(128, 0, 8, [P("D4"), P("F4"), P("A4"), P("D5")], vel=80, strum=0.05)
    keys(132, 0, 8, [P("D4"), P("F4"), P("A4"), P("D5")], vel=76, strum=0.05)
    for bar in range(140, 144):                 # horns, from far away
        brass_chord(bar, 58 + 6 * (bar - 140), low=False)
    S.ramp("brass_horns.gain", 140, 144, -6, 0)
    fill(143, "snare")
    timp(136, vel=92)

    # --- 144: spiccato strings, the full groove again, and the horn call.
    crash(144, 96)
    for bar in range(144, 160):
        second = bar >= 152
        groove(bar, level=0.94, kick_vel=118, shake=True)
        disco_bass(bar, "bdbc"[bar % 4], level=0.95)
        pad(bar, pv, vel=56)
        c = ch(bar)
        S.note(bar * 4, 0.3, "strings_bass_spic", c.bass_note() + 12, 96)
        S.note(bar * 4 + 2, 0.3, "strings_bass_spic", c.bass_note() + 12, 86)
        if not second:
            spiccato(bar, "strings_high_spic", P("A4"), [0, 1, 2, 1, 0, 2, 1, 2, 0, 1, 2, 3, 2, 1, 0, 1], vel=86, every=1)
            spiccato(bar, "strings_mid_spic", P("D4"), [0, 2, 1, 2], vel=86)
            sustain(bar, "strings_low", near(c.bass, P("D3")), 82)
        else:
            spiccato(bar, "strings_mid_spic", P("F4"), [0, 1, 2, 1, 0, 2, 1, 2, 0, 1, 2, 3, 2, 1, 0, 1], vel=88, every=1)
            spiccato(bar, "strings_low_spic", P("A2"), [0, 2, 1, 2], vel=92)
        # Piano accents, high, on the pushes.
        k = kv(c)
        keys(bar, 6, 2, k, vel=84)
        if bar % 2:
            keys(bar, 12, 3, k, vel=80)
    melody(144, HORN, "brass_horns", 104, overlap=0.02)
    melody(152, HORN, "brass_horns", 108, overlap=0.02)
    melody(152, HORN, "brass_trumpets", 92, overlap=0.02)
    melody(152, SOAR, "strings_high", 104)
    # The synth answers the horns in the gaps, with the head of the motif.
    for bar, ev in ((145, [(8, 3, "G4"), (11, 3, "C5"), (14, 2, "E5")]), (147, [(8, 3, "A4"), (11, 3, "C5"), (14, 2, "F5")]),
                    (149, [(8, 3, "G4"), (11, 3, "C5"), (14, 2, "E5")]), (151, [(4, 3, "A4"), (7, 3, "C#5"), (10, 2, "E5"), (12, 4, "G5")]),
                    (153, [(8, 3, "C5"), (11, 3, "E5"), (14, 2, "G5")]), (155, [(8, 3, "C5"), (11, 3, "F5"), (14, 2, "A5")]),
                    (157, [(8, 3, "C5"), (11, 3, "E5"), (14, 2, "G5")])):
        steps(bar, ev, "lead_warm", 102)
    for bar in range(152, 160):
        arp(bar, 1, lo=62, vel=68)
    timp(144, vel=100)
    timp(152, vel=104)
    fill(151, "toms")
    fill(159, "big")
    timp(159, st=12, vel=96, pc=9)
    timp(159, st=14, vel=108, pc=9)

    # --- 160: tension. Tremolo above, low strings and low brass driving,
    #     trumpets on the dominants; a synth line sings across all of it.
    crash(160, 100, big=True)
    for bar in range(160, 176):
        second = bar >= 168
        groove(bar, level=0.96 if not second else 1.0, kick_vel=120)
        seq_bass(bar, SEQ_FULL if bar % 4 != 3 else SEQ_BUSY)
        c = ch(bar)
        string_chord(bar, hi, vel=86 if not second else 96, bass=False, low=False, suffix="_trem")
        spiccato(bar, "strings_low_spic", P("D2") + 12, [0, 0, 2, 0, 1, 0, 2, 1], vel=96)
        for st in (0, 6, 12):
            S.note(bar * 4 + st * 0.25, 0.3, "strings_bass_spic", c.bass_note() + 12, 100)
        low_brass_hits(bar, vel=98 if not second else 108)
        if second:
            spiccato(bar, "strings_high_spic", P("D5"), [0, 1, 2, 1, 2, 1, 0, 1], vel=92, every=1)
            brass_chord(bar, 84, low=False)
        if bar % 4 in (2, 3) or (second and bar % 2):
            fanfare(bar, vel=100 if not second else 108, start=8 if bar % 2 else 10)
        if bar % 2 == 0:
            timp(bar, vel=100 if not second else 110)
        k = kv(c)
        keys(bar, 3, 2, k, vel=82)
        keys(bar, 10, 2, k, vel=84)
    melody(160, SYNTH_SONG, "lead_bright", 108, overlap=0.1)
    melody(168, SYNTH_SONG[8:], "lead_warm", 92, tr=-12, overlap=0.0)
    S.ramp("orchestra.gain", 160, 174, -1.5, 1.0)
    fill(167, "toms")
    roll(175, 0, 16, 60, 120)
    timp(175, st=8, vel=110, pc=9)
    timp(175, st=12, vel=118, pc=9)
    for p in ("A4", "C#5", "E5", "G5"):
        S.note(175 * 4 + 2, 1.9, "brass_trumpets", P(p) if p != "G5" else P("G5"), 104)

    # --- 176: subito piano. Strings alone with the kick, then sixteen bars of
    #     crescendo: D minor turns to D major, and D major to the dominant of G.
    S.ramp("orchestra.gain", 176, 176, -5, -5)
    S.ramp("orchestra.gain", 176, 190, -5, 1.5)
    lo4 = Voicer([P("D3"), P("A3"), P("F4")])
    for bar in range(176, 184):
        c = ch(bar)
        kick(bar, at=(0, 8) if bar < 180 else (0, 4, 8, 12), vel=96 + 2 * (bar - 176), top=False)
        if bar >= 180:
            hats(bar, vel=58 + 3 * (bar - 180), sixteenths=False, open_off=False)
        string_chord(bar, lo4, vel=70 + 3 * (bar - 176))
        pad(bar, pv, vel=50)
        for st in range(0, 16, 2):
            S.note(bar * 4 + st * 0.25, 0.14, "pluck", near(c.pcs[2], P("A4")), S.hum(60 + ARP_ACCENT.get(st, 0), 3))
    melody(176, ORCH[4:7], "strings_low", 92)        # the theme's second half, remembered
    beats(179, [(0, 3, "F4"), (3, 1, "E4")], "strings_low", 94)
    beats(180, [(0, 2, "D4"), (2, 1, "F4"), (3, 1, "A4")], "strings_low", 96)
    beats(181, [(0, 3, "G4"), (3, 1, "E4")], "strings_low", 98)
    beats(182, [(0, 4, "G4")], "strings_low", 100)
    beats(183, [(0, 4, "F#4")], "strings_low", 104)   # the major third: daylight
    beats(182, [(0, 4, "D5")], "brass_horns", 80)
    beats(183, [(0, 4, "D5"), (0, 4, "A4")], "brass_horns", 92)
    keys(183, 0, 8, [P("D4"), P("F#4"), P("A4"), P("D5")], vel=88, strum=0.06)

    S.ramp("pluck.cutoff", 184, 191, -0.3, 1.0, "lin")
    S.ramp("seq_bass.cutoff", 184, 191, -0.4, 1.4, "lin")
    tv = Voicer([P("A3"), P("E4"), P("C5")])
    for bar in range(184, 191):
        n = bar - 184
        c = ch(bar)
        kick(bar, vel=104 + 2 * n)
        hats(bar, vel=66 + 3 * n, sixteenths=n >= 2, open_off=n >= 4)
        string_chord(bar, tv, vel=78 + 5 * n, bass=False, suffix="_trem")
        sustain(bar, "strings_bass", P("D2"), 84 + 4 * n)
        for st in range(16):
            S.note(bar * 4 + st * 0.25, 0.15, "seq_bass", P("D2") + (12 if st % 2 and n >= 2 else 0), S.hum(88 + 3 * n, 3))
            S.note(bar * 4 + st * 0.25, 0.14, "pluck", P("D5") if st % 2 == 0 else P("A4"), S.hum(64 + 3 * n + ARP_ACCENT.get(st, 0), 3))
        brass_chord(bar, 70 + 6 * n, trumpets=n >= 4)
        # The head of the motif, already in G major, climbing bar by bar.
        head = [[(0, 3, "A4"), (3, 3, "D5"), (6, 2, "G5")], [(0, 3, "B4"), (3, 3, "D5"), (6, 2, "G5")],
                [(0, 3, "B4"), (3, 3, "E5"), (6, 2, "A5")], [(0, 3, "C5"), (3, 3, "E5"), (6, 2, "A5")],
                [(0, 3, "C5"), (3, 3, "F#5"), (6, 2, "A5")], [(0, 3, "D5"), (3, 3, "F#5"), (6, 2, "C6")],
                [(0, 3, "F#5"), (3, 3, "A5"), (6, 2, "C6"), (8, 3, "F#5"), (11, 3, "A5"), (14, 2, "D6")]][n]
        steps(bar, head + ([(8, 8, head[2][2])] if n < 6 else []), "lead_warm", 98 + 3 * n)
        if n >= 3:
            steps(bar, head, "strings_high_spic", 90 + 4 * n, gate=0.5)
        if n >= 4:
            timp(bar, vel=92 + 6 * n, pc=2)
    roll(187, 0, 48, 44, 100)
    roll(190, 0, 16, 100, 122, div=0.5)
    S.note(187 * 4, 6, "timpani_roll", P("D3"), 80)
    S.note(188.5 * 4, 6, "timpani_roll", P("D3"), 104)
    S.note(190 * 4, 4.2, "timpani_roll", P("D3"), 124)
    swell(191, 2, key=54, vel=112)
    S.note(186 * 4, 19.5, "air", 60, 100)
    S.ramp("air.cutoff", 186, 191, -1.5, 2.5, "lin")
    S.ramp("air.gain", 186, 191, -12, 2, "lin")
    # Bar 191: two tutti chords, then silence. The whole piece holds its breath.
    for st, ln in ((0, 2), (3, 3)):
        b = 191 * 4 + st * 0.25
        for inst, ps, v in (("brass_trumpets_stac", ("D5", "F#5", "C6"), 118), ("brass_horns_stac", ("A3", "C4", "F#4"), 116),
                            ("brass_trombones_stac", ("D3", "A3"), 118), ("brass_low_stac", ("D2",), 118),
                            ("strings_high_spic", ("F#5", "C6"), 120), ("strings_mid_spic", ("A4", "D5"), 118),
                            ("strings_low_spic", ("D3", "A3"), 118), ("strings_bass_spic", ("D2",), 120),
                            ("band_stab", ("D4", "F#4", "A4", "C5"), 112)):
            for p in ps:
                S.note(b, ln * 0.25 * 0.7, inst, P(p), v)
        S.note(b, 0.3, "band_bass", P("D2"), 120)
        kick(191, at=(st,), vel=126)
        snare(191, at=(st,), vel=120)
        timp(191, st=st, vel=122, pc=2)


# ============================================================ MOVEMENT V
def movement_5():
    T = 2                                               # everything a tone up: G major
    pv = Voicer([P("G3"), P("B3"), P("E4"), P("G4")])
    cv = Voicer([P("E4"), P("G4"), P("B4")])
    sv = Voicer([P("G4"), P("B4"), P("E5")])
    kv = Voicer([P("B3"), P("E4"), P("G4"), P("B4")])
    hv = Voicer([P("B3"), P("E4"), P("B4")])
    S.ramp("orchestra.gain", 192, 192, 0.5, 0.5)
    S.ramp("lead_warm.cutoff", 192, 192, 0.7, 0.7)
    S.ramp("pluck.cutoff", 192, 192, 0.3, 0.3)
    S.ramp("seq_bass.cutoff", 192, 192, 0.3, 0.3)
    S.ramp("air.gain", 192, 192, -60, -60)

    # --- 192: the motif, home again and a tone higher, on everything.
    crash(192, 112, big=True)
    crash(200, 100)
    timp(192, vel=120)
    for bar in range(192, 224):
        climax = bar >= 208
        last = bar >= 216
        c = ch(bar)
        groove(bar, kick_vel=124)
        disco_bass(bar, ("aabaacbd" if not climax else "abadacbd")[bar % 8])
        pad(bar, pv, vel=60)
        clav(bar, cv, "aabaacab"[bar % 8], vel=92)
        k = kv(c)
        if bar % 2 == 0:
            keys(bar, 0, 5, k, vel=88, strum=0.012)
        keys(bar, 14, 3, ch(bar + 1).voice([P("B3"), P("E4"), P("G4"), P("B4")]), vel=90)
        # Strings: violas and celli drive in spiccato; basses mark the bar.
        spiccato(bar, "strings_mid_spic", P("G4"), [0, 1, 2, 1, 0, 2, 1, 2, 0, 1, 2, 3, 2, 1, 0, 1], vel=90, every=1)
        spiccato(bar, "strings_low_spic", P("B2"), [0, 2, 1, 2], vel=94)
        S.note(bar * 4, 0.3, "strings_bass_spic", c.bass_note() + 12, 100)
        S.note(bar * 4 + 2, 0.3, "strings_bass_spic", c.bass_note() + 12, 90)
        # Horns hold the harmony together.
        for p in hv(c)[:2]:
            S.note(bar * 4, 3.9, "brass_horns", p, S.hum(84 if not climax else 92, 2))
        if bar >= 200:
            low_brass_hits(bar, at=(0, 6, 12) if climax else (0,), vel=104 if not climax else 110)
        if climax and bar % 4 == 0:
            timp(bar, vel=114)
        if last:
            arp(bar, bar % 3, lo=71, vel=74, inst="glass")
    for k, m in enumerate(MOTIF_CYCLE):
        for rep in (0, 8):
            b = 192 + rep + 2 * k
            steps(b, m, "lead_warm", 112, tr=T)
            steps(b, m, "lead_bright", 92, tr=T + 12)
            steps(b, m, "strings_high", 108, tr=T, gate=1.05)
            if rep:
                steps(b, m, "brass_trumpets", 96, tr=T, gate=0.95)
            fanfare(b + 1, vel=104, start=10, tr=0)
            stab(b, 14, 2, sv(ch(b + 1)), 96)
            stab(b + 1, 10, 2, sv(ch(b + 1)), 92)
    for bar in range(200, 208):
        arp(bar, 1, lo=66, vel=70)
    fill(199, "big", tr=T)
    fill(207, "big", tr=T)
    timp(207, st=12, vel=104, pc=2)
    timp(207, st=14, vel=114, pc=2)

    # --- 208: climax. The dance theme on trumpets and lead; violins above.
    crash(208, 112, big=True)
    crash(216, 112, big=True)
    crash(220, 96)
    theme(208, "brass_trumpets", 108, tr=T)
    theme(208, "lead_warm", 110, tr=T)
    theme(216, "brass_trumpets", 114, tr=T, ending=THEME_END_HIGH)
    theme(216, "lead_warm", 114, tr=T, ending=THEME_END_HIGH)
    theme(216, "lead_bright", 100, tr=T + 12, ending=THEME_END_HIGH)
    violins = [
        [(0, 4, "G5")], [(0, 2, "A5"), (2, 2, "F#5")], [(0, 4, "F#5")], [(0, 2, "G5"), (2, 2, "B5")],
        [(0, 4, "C6")], [(0, 2, "C6"), (2, 2, "A5")], [(0, 3, "B5"), (3, 1, "A5")], [(0, 2, "B5"), (2, 2, "D6")],
        [(0, 2, "E6"), (2, 2, "C6")], [(0, 2, "D6"), (2, 2, "A5")], [(0, 2, "D6"), (2, 2, "B5")], [(0, 2, "B5"), (2, 2, "E6")],
        [(0, 2, "E6"), (2, 2, "C6")], [(0, 2, "D6"), (2, 2, "F#6")], [(0, 2, "E6"), (2, 2, "G6")], [(0, 2, "E6"), (2, 1, "F#6"), (3, 1, "A6")],
    ]
    for k, ev in enumerate(violins):                    # G6 and A6 lie past the violins: down an octave
        ev = [(b, ln, p if P(p) <= 89 else P(p) - 12) for b, ln, p in ev]
        beats(208 + k, ev, "strings_high", 112, overlap=0.08)
    for bar in list(range(208, 224)):
        s = sv(ch(bar))
        if bar % 8 in (0, 2):
            stab(bar, 0, 2, s, 104)
        if bar % 8 in (1, 3, 5):
            stab(bar, 14, 2, sv(ch(bar + 1)), 100)
    fill(215, "big", tr=T)
    fill(219, "snare")
    S.ramp("orchestra.gain", 216, 223, 0.5, 2.0)
    roll(223, 0, 16, 76, 124)
    toms(223, [(8, "G4"), (9, "G4"), (10, "D4"), (11, "D4"), (12, "B3"), (13, "B3"), (14, "G3"), (15, "D3")], 116)
    fanfare(223, vel=118, start=8, tr=0)
    timp(223, st=8, vel=110, pc=2)
    timp(223, st=12, vel=120, pc=2)

    # --- 224: arrival, and the arrangement begins to come apart, layer by layer.
    S.ramp("orchestra.gain", 224, 240, 1.0, -2.0)
    S.ramp("lead_warm.cutoff", 224, 244, 0.7, -0.6)
    S.ramp("pluck.cutoff", 224, 244, 0.0, -1.6)
    crash(224, 116, big=True)
    timp(224, vel=124)
    S.note(224 * 4, 10, "percussion", 55, 84)           # a gong under the arrival
    ov = Voicer([P("D4"), P("B4"), P("G5")])
    for p, inst in ((P("G3"), "brass_trombones"), (P("D4"), "brass_horns"), (P("B4"), "brass_trumpets"), (P("G4"), "brass_horns")):
        S.note(224 * 4, 7.5, inst, p, 104)
    for bar in range(224, 240):
        n = bar - 224
        c = ch(bar)
        pad(bar, pv, vel=64)
        if bar % 2 == 0:
            v = ov(c)
            sustain(bar, "strings_low", near(7, P("G3")), 84 - 2 * n, 8.0)
            sustain(bar, "strings_mid", v[0], 82 - 2 * n, 8.0)
            sustain(bar, "strings_high", v[2], 86 - 2 * n, 8.0)
            sustain(bar, "strings_bass", P("G1") + 12, 84 - 2 * n, 8.0)
        if n < 8:
            kick(bar, vel=116 - n)
            hats(bar, vel=78 - 2 * n, sixteenths=n < 4, open_off=n < 6)
            if n < 4:
                clap(bar, at=(12,), vel=84)
                shaker(bar, vel=58)
            disco_bass(bar, "pedal" if n < 4 else "long", level=0.95)
        else:
            kick(bar, at=(0, 8) if n < 14 else (0,), vel=104 - 3 * (n - 8), top=False)
            S.note(bar * 4, 4.1, "band_bass", P("G1"), 96 - 2 * (n - 8))
        # The pulse the piece began with: one note that fits every chord.
        if n >= 4:
            for st in range(0, 16, 1 if n < 12 else 2):
                hi_ = st % 2 == 1
                S.note(bar * 4 + st * 0.25, 0.14, "pluck", P("D5") if hi_ else P("D4"),
                       S.hum((60 if hi_ else 74) + ARP_ACCENT.get(st, 0) - max(0, n - 10) * 2, 3))
    steps(224, MOTIF_A, "lead_warm", 108, tr=T)
    steps(226, MOTIF_A, "lead_warm", 104, tr=T)
    steps(228, MOTIF_B, "lead_warm", 102, tr=T)
    steps(232, MOTIF_A, "lead_warm", 96, tr=T)
    steps(236, MOTIF_A, "lead_warm", 90, tr=T)
    steps(230, [(8, 2, "D6"), (14, 2, "B5")], "glass", 70)
    steps(231, [(6, 2, "A5"), (12, 4, "E6")], "glass", 64)
    steps(234, [(8, 2, "E6"), (14, 2, "B5")], "glass", 66)
    steps(235, [(6, 2, "G5"), (12, 2, "D6")], "glass", 60)
    steps(238, [(8, 2, "D6"), (14, 2, "B5")], "glass", 62)
    steps(239, [(6, 2, "A5")], "glass", 56)

    # --- 240: coda. The motif once more, and for the first time it closes:
    #     the phrase that always stopped on the ninth walks up to the tonic.
    S.note(240 * 4, 0.4, "kit_kick", KICK_NOTE, 84)
    for bar in (240, 242):
        pad(bar, pv, vel=62, length=8.0)
        v = ov(ch(bar))
        sustain(bar, "strings_mid", v[0], 62, 8.0)
        sustain(bar, "strings_high", v[2], 64, 8.0)
        sustain(bar, "strings_low", P("G3"), 62, 8.0)
        S.note(bar * 4, 8.1, "band_bass", P("G1"), 80)
    steps(240, MOTIF_A, "lead_warm", 92, tr=T)
    steps(242, MOTIF_RESOLVED, "lead_warm", 96, tr=T)
    steps(243, [(8, 8, "G5")], "strings_high_trem", 60, tr=0)
    # The last chord: G with its ninth, the colour the motif carried all along.
    for inst, ps, v in (("strings_bass", ("G2",), 78), ("strings_low", ("G2", "D3"), 76), ("strings_mid", ("B3", "D4"), 74),
                        ("strings_high", ("A4", "D5"), 72), ("brass_horns", ("G3", "D4"), 60), ("pad_warm", ("G3", "B3", "D4", "A4"), 66)):
        for p in ps:
            S.note(244 * 4 - (0.1 if inst.startswith("strings") else 0), 13.5, inst, P(p), v)
    S.note(244 * 4, 0.4, "kit_kick", KICK_NOTE, 80)
    timp(244, vel=84, pc=7)
    S.note(244 * 4, 14, "band_bass", P("G1"), 84)
    keys(244, 0, 16, [P("G3"), P("D4"), P("A4"), P("B4"), P("D5"), P("G5")], vel=80, strum=0.5)
    steps(245, [(8, 3, "B5"), (11, 3, "D6"), (14, 2, "G6")], "glass", 66)   # the head of the motif, as an echo
    steps(246, [(8, 8, "A6")], "glass", 50)
    S.ramp("orchestra.gain", 244, 247.5, -2.0, -9.0)
    S.ramp("pad_warm.gain", 244, 247.5, 0, -12)
    # A last low G, plucked: the full stop.
    b = 247 * 4
    S.note(b, 1.0, "strings_low_pizz", P("G2"), 96)
    S.note(b, 1.0, "strings_low_pizz", P("D3"), 84)
    S.note(b, 1.0, "strings_high_pizz", P("G4"), 80)
    S.note(b, 1.0, "strings_high_pizz", P("B4"), 74)
    S.note(b, 2.0, "band_piano", P("G2"), 84)
    S.note(b, 2.0, "glass", P("G5"), 60)


# ================================================================= output
STEMS = {
    "drums": ["kit_kick", "kit_kick_top", "kit_snare", "kit_snare_wires", "kit_clap", "kit_hat", "kit_hat_open", "kit_shaker", "kit_tom"],
    "bass": ["seq_bass", "band_bass"],
    "keys": ["band_piano", "band_piano_tine", "band_clav", "band_stab"],
    "synths": ["pad_warm", "pluck", "glass", "drone", "air"],
    "leads": ["lead_warm", "lead_bright"],
    "strings": ["strings_"],
    "brass": ["brass_"],
    "orchperc": ["timpani", "timpani_roll", "percussion"],
}

# The coda slows a little: 114 down to 96 over its last five bars.
TEMPO = [(0, BPM), (243 * 4, 110), (244 * 4, 106), (245 * 4, 102), (246 * 4, 98), (247 * 4, 94)]


# The mix engineer's hand on the master fader (dB, ahead of the master
# compressor and limiter): the form's dynamics, section by section.
MASTER_RIDE = [
    (0, 0, -2, -2), (36, 36, -3, -3), (36, 76, -3, -2.5), (76, 80, -2.5, -1),
    (80, 80, -0.5, -0.5), (128, 128, -2, -2), (144, 144, -1, -1), (160, 160, -0.5, -0.5),
    (176, 176, -3, -3), (176, 191, -3, 0), (192, 192, 1, 1), (208, 208, 1.5, 1.5),
    (224, 240, 1, -1),
]


def build():
    for b0, b1, v0, v1 in MASTER_RIDE:
        S.ramp("master.gain", b0, b1, v0, v1)
    movement_1()
    movement_2()
    movement_3()
    movement_4()
    movement_5()


def write(path, solo=None):
    keep = None
    if solo:
        keep = [p for name in solo.split(",") for p in STEMS.get(name, [name])]
    out = [
        "# Generated by compose.py: edit that, not this.",
        "score 1",
        f"title {TITLE}",
        "rate 48000",
        f"length {END * 4}",
        "tail 7",
        f"seed {SEED}",
    ]
    out += [f"tempo {b} {bpm}" for b, bpm in TEMPO]
    out += [
        "include @library/instruments/desk.inc",
        "include @library/instruments/orchestra.inc",
        "include @library/instruments/drumkit.inc",
        "include @library/instruments/band.inc",
        "include palette.inc",
        "# The piece is loud and dense at its climax: the desk's limiter is kept,",
        "# with a little headroom taken back at the master.",
        f"master gain={MASTER_GAIN}",
        "",
        "# ---- automation",
    ]
    for target, b0, b1, v0, v1, shape in sorted(S.ramps, key=lambda r: (r[1], r[0])):
        out.append(f"ramp {target} {num(b0)} {num(b1)} {num(v0)} {num(v1)} {shape}")
    notes = sorted(S.notes, key=lambda n: (n[0], n[2], n[3]))
    bounds = SECTIONS + [(END, None)]
    for (bar, name), (nxt, _) in zip(bounds, bounds[1:]):
        secs = bar * 4 * 60.0 / BPM
        out += ["", f"# ---- bar {bar + 1} ({int(secs // 60)}:{secs % 60:04.1f})  {name}"]
        for beat, dur, inst, pitch, vel in notes:
            if not (bar * 4 <= max(beat, 0) < nxt * 4):
                continue
            if keep and not any(inst.startswith(k) if k.endswith("_") else inst == k for k in keep):
                continue
            out.append(f"note {num(max(beat, 0))} {num(dur)} {inst} {pitch} {vel}")
    with open(path, "w") as f:
        f.write("\n".join(out) + "\n")
    return len(notes), len(S.ramps)


MASTER_GAIN = 3

if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    here = os.path.dirname(os.path.abspath(__file__))
    ap.add_argument("-o", "--output", default=os.path.join(here, "filament.score"))
    ap.add_argument("--solo", help="only these stems or instruments, comma-separated: " + ", ".join(STEMS))
    args = ap.parse_args()
    build()
    n, r = write(args.output, args.solo)
    print(f"{args.output}: {n} notes, {r} ramps, {END} bars at {BPM} BPM")

# MStudio

Compositions written for the [Sonomorph](https://github.com/chussenot/sonomorph)
advanced engine (the studio: a sampled orchestra and an analog-style synth,
through buses, reverbs, delays and a limiter, from `.score` files).

| Piece | Length | Source | Render |
|---|---|---|---|
| **Filament**: progressive electronic / orchestral disco, five movements | 8:50, 114 BPM | [`compositions/filament/`](compositions/filament/) | [`renders/filament.mp3`](renders/filament.mp3), [`renders/filament.qoa`](renders/filament.qoa) |

## Layout

| Path | What |
|---|---|
| `compositions/<piece>/compose.py` | The composition source: harmony, motifs, patterns, arrangement. Writes the score. |
| `compositions/<piece>/palette.inc` | The instruments that are only this piece's, in the studio's `inst` / `bus` syntax. The rest come from Sonomorph's library. |
| `compositions/<piece>/<piece>.score` | The generated native score. Committed, so a render needs no Python. |
| `compositions/<piece>/NOTES.md` | Structure, instrumentation, and what the engine could not do. |
| `renders/` | QOA (the engine's music format) and an MP3 for listening. |
| `tools/analyze.py` | Measures a render against the form: length, loudness, crest and spectrum per section. |
| `control/` | `mstudio-control`, a Rust crate: control-surface logic (device profiles, mappings, feedback) with no device or audio I/O. `cargo test` in that directory. |
| `studio/` | `mstudio`, the binary: plays Sonomorph's live studio from the Reloop Keypad Pro, through `control/`'s profile and mapping. `mise run play` (needs a Sonomorph checkout next to this repository; tried on Linux only). While it plays it serves a debug page on <http://127.0.0.1:7878>: the surface drawn, every message and what the engine got from it, and a guided walk through the controls that checks each against the profile and saves what it found under `captures/`. |
| `docs/hardware/LEARNING.md` | A proposal, not built: a walk that writes the profile of a controller MStudio does not know. |
| `docs/hardware/reloop-keypad-pro/` | The Reloop Keypad Pro: architecture, control modes, protocol notes, the investigation, and the first captures from the device. Written before the device arrived; only its README's opening note and `captures/` are from hardware. |

## The Keypad Pro, as the studio plays it

![The Reloop Keypad Pro's controls: eight strips, sixteen pads, transport buttons, two wheels and twenty-five keys](docs/hardware/reloop-keypad-pro/keypad.svg)

`mise run play` starts `mstudio`. The drawing is the one its debug page
lights up as the controls move.

Over USB the device is found by itself. Over Bluetooth, pair it once and
name the port; the steps, and what to do when nothing arrives, are in
[BLUETOOTH.md](docs/hardware/reloop-keypad-pro/BLUETOOTH.md).

```sh
mise run play                        # the first port named like the Keypad: USB when it is plugged in
mise run play -- --port bluetooth    # the Bluetooth one
```

| Control | Does |
|---|---|
| Keys, the two wheels | Play the chosen instrument (`--instrument`), open its filter, bend its pitch. |
| Pads | Strike the drum machine. Each drum has its colour; a pad brightens while it is held. |
| `scene` | Steps through the device's four strip banks, each a mode: instrument, mixer, design, performance. The bank's LED shows the mode. |
| The eight strips | What the mode says. In the mixer: a bus each, with its fader, sends, solo, and mute on shift + solo. |
| Master fader | The master's gain. |
| Screen | The mode, the instrument, the last parameter moved and its value. |

## Render

```sh
mise run          # fetch and build the engine at its pinned commit, compose, render
mise run check    # per-section measurements (uv brings numpy)
```

Needs `mise` (which installs Rust and uv), `git`, a C compiler, `python3` and, for the MP3, `ffmpeg`.
The engine is pinned in `mise.toml` (`SONOMORPH_REV`). A render is
deterministic on one machine: the same score gives the same bytes.

## Why a generator

A `.score` is a flat list of timed notes and ramps: the format has no
patterns, sections or repeats. `compose.py` is the smallest layer that adds
them, and it emits plain `.score`, so nothing in the engine changed. If
more pieces follow, the reusable half of it (chords, voice leading, the
step and beat writers) is the part to lift into a shared module.

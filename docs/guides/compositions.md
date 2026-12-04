---
title: Compositions
description: How Filament is written as a program, rendered by the engine, and measured.
---

# Compositions

## Filament

An eight-minute piece in five movements, 114 BPM, 248 bars: a synthesizer
motif that becomes a sequence, a groove, a dancefloor arrangement, an
orchestral movement and a tutti. Its structure, instrumentation and what
the engine could not do are in
[`compositions/filament/NOTES.md`](https://github.com/chussenot/MStudio/blob/master/compositions/filament/NOTES.md).

## Why a generator

A `.score` is a flat list of timed notes and parameter ramps: the format
has no patterns, sections or repeats. `compose.py` is the smallest layer
that adds them, and it emits plain `.score`, so the engine did not change.

```mermaid
flowchart LR
    py["compose.py<br/>harmony, motifs, movements"] -- writes --> score["filament.score<br/>(committed)"]
    inc["palette.inc<br/>the piece's own instruments"] -. included by .-> score
    lib["Sonomorph library<br/>desk, orchestra, drum kit, band"] -. included by .-> score
    score --> render["sonomorph-render<br/>(pinned commit)"]
    render --> qoa["renders/filament.qoa"]
    render --> wav["renders/filament.wav"]
    wav -- ffmpeg --> mp3["renders/filament.mp3"]
    wav --> analyze["tools/analyze.py"]
```

| File | Holds |
|---|---|
| `compose.py` | Form and sections, pitches and chords, the harmony, motifs and themes, helpers for drums, bass, keys, arpeggios, strings and brass, then one function a movement. Standard library only. `--solo` writes stems |
| `palette.inc` | The instruments that are this piece's alone (sequence bass, pads, pluck, glass, drone, leads) and their buses. The rest come from Sonomorph's library |
| `filament.score` | The generated score, committed so a render needs no Python |
| `NOTES.md` | Structure, instrumentation, measurements |

## Render

```sh
mise run          # = mise run render
mise run check    # measurements
```

`mise run` fetches Sonomorph into `.cache/sonomorph` at the commit
`SONOMORPH_REV` in `mise.toml`, builds its renderer, composes if the
generator changed, and renders. A render is deterministic on one machine:
the same score gives the same bytes.

`mise run check` runs `tools/analyze.py` on the WAV: for each section of
the form, its loudness, peak, crest factor, stereo correlation and balance
across five bands, then the loudness every eight bars.

!!! note "One engine"
    The renders and the live studio use Sonomorph at the same pinned
    commit: `SONOMORPH_REV` in `mise.toml` and the `rev` in
    `studio/Cargo.toml`, which a test of the studio keeps equal.

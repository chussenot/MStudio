---
title: MStudio
description: A live instrument made of a hardware controller and a synthesis engine, and the music written for it.
---

# MStudio

MStudio stands for Madeleine Studio.

MStudio turns a MIDI controller into an instrument, and writes music for
the same sound.

## Why

[Sonomorph](https://github.com/chussenot/sonomorph) is a synthesis engine:
a sampled orchestra and analog-style synths, through buses, reverbs, delays
and a limiter. It renders scores to audio, and it can be played live, note
by note and knob by knob. What it does not have is hands.

MStudio gives it hands, and something to play.

- **An instrument.** `mstudio` plays the engine live from a Reloop Keypad
  Pro: keys and pads play notes, faders and encoders move the sound, the
  pads and buttons light up, and the device's display says what is going
  on. Every control does what two data files say, so the device and its
  modes are text to edit, not code to change.
- **A piece.** *Filament* is written as a Python program that emits a score
  the engine renders. It is the proof that the instruments the studio plays
  live can carry eight minutes of music.

The engine stays small and general. Everything about a particular device,
and about playing, lives here.

## Try it

```sh
mise run play       # play the engine from the Keypad Pro, over USB
mise run            # compose and render Filament to renders/
mise run docs-serve # this documentation, on http://127.0.0.1:8000
```

`mise` installs Rust and uv. The live studio also needs a C compiler and, on
Linux, the ALSA headers; cargo fetches Sonomorph at the pinned commit.

## Read more

The documentation is in [`docs/`](docs/index.md), as a MkDocs site:

- [Getting started](docs/getting-started.md): install, play, render.
- [Playing the Keypad Pro](docs/guides/playing.md): what every control does.
- [Architecture](docs/internals/architecture.md): how the pieces fit, in the
  C4 model.
- [The device profile](docs/reference/profile.md) and
  [the mapping](docs/reference/mapping.md): the two files that make a device
  an instrument.

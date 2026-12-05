---
title: Getting started
description: Install what MStudio needs, play the engine from the Keypad Pro, and render the music.
---

# Getting started

## What you need

| For | Needs |
|---|---|
| Everything | [mise](https://mise.jdx.dev), which installs Rust and uv from `mise.toml`, and `git` |
| Playing live | A C compiler, and on Linux the ALSA headers (`libasound2-dev`); cargo fetches Sonomorph at the pinned commit. Tried on Linux only |
| Rendering | A C compiler, `python3`, and `ffmpeg` for the MP3 |
| The documentation | Nothing more: uv fetches MkDocs when needed |

Both the renderer and the live engine are Sonomorph 0.4.1: `SONOMORPH_REV`
in `mise.toml` and the `rev` in `studio/Cargo.toml` name the same commit,
and a test of the studio checks that they do.

## Play

Plug the Keypad Pro in over USB, with its power switch on **USB**, then:

```sh
mise run play
```

The first build takes a few minutes (it compiles the engine). Then:

```text
Keypad Pro:Keypad Pro MIDI 1 24:0 plays `synth_sequence` of …/studio/rig.score at 44100 Hz, mode `instrument`; Ctrl-C to stop
debug page: http://127.0.0.1:7878
```

- The pads light up, a colour for each drum, and the display shows
  `instrument` and `synth_sequence`.
- Play the keys and the pads. Press **Scene** to step through the four
  modes. [Playing the Keypad Pro](guides/playing.md) says what every
  control does.
- Open <http://127.0.0.1:7878> to see what the program sees:
  [the debug page](guides/debug-page.md).
- **Ctrl-C** stops it. The pads go dark and the device gets its own display
  back.

To play another instrument, choose it on the device (the navigation knob,
in the instrument mode) or start with it:

```sh
mise run play -- --instrument band_bass
```

!!! note "Bluetooth"
    The device can be played over Bluetooth, but it then takes no lights
    and no display. Pairing and its pitfalls are in
    [Bluetooth](hardware/reloop-keypad-pro/BLUETOOTH.md).

## Render the music

```sh
mise run          # fetch the engine at its pinned commit, compose, render
mise run check    # measure the render, section by section
```

The renders land in `renders/`: `filament.qoa` (the engine's own format),
`filament.wav` and `filament.mp3`. More in
[Compositions](guides/compositions.md).

## Check that everything works

```sh
mise run control  # format, lint and test both Rust crates
mise run docs     # build this site, failing on any broken link
```

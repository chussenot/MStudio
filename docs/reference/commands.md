---
title: Commands and tasks
description: The mstudio command line and every mise task of the repository.
---

# Commands and tasks

## `mstudio`

```text
mstudio [--port <part of a name>] [--instrument <name>] [--tempo <bpm>] [--ui <port>] [rig.score]
```

| Option | Default | Does |
|---|---|---|
| `rig.score` | `studio/rig.score` | The rig: the instruments, buses and effects the engine opens, with nothing to play |
| `--port` | the profile's `inputs` | A part of the name of the MIDI port to listen on, any case: `--port bluetooth` |
| `--instrument` | `synth_sequence` | The instrument the keys play at start. A wrong name lists the rig's instruments |
| `--tempo` | the rig's first `tempo` line | The tempo given to the device's arpeggiator |
| `--ui` | `7878` | The port of the [debug page](../guides/debug-page.md) |

It exits with an error when no port matches, the rig does not open, or the
instrument is not in the rig. Once running, it survives the device going
away. Ctrl-C (or SIGTERM) stops it cleanly: lights out, display blanked
and given back.

It is usually started through mise: `mise run play -- --instrument band_bass`.

## mise tasks

`mise tasks` lists them. All are defined in `mise.toml`.

| Task | Does | Redone when |
|---|---|---|
| `mise run` | Same as `render` | |
| `engine` | Clones Sonomorph into `.cache/sonomorph`, checks out `SONOMORPH_REV`, builds `sonomorph-render` | Every time; git and cargo do nothing when the pin has not moved |
| `compose` | `python3 compositions/filament/compose.py` | `compose.py` or `palette.inc` changed |
| `render` | Renders the score to `renders/filament.qoa` and `.wav`, then an MP3 with ffmpeg | The score or the renderer changed (and any edit of `mise.toml`) |
| `check` | `tools/analyze.py` on the WAV, with numpy brought by uv | |
| `clean` | Removes the WAV | |
| `control` | `cargo fmt --check`, `clippy -D warnings` and `cargo test`, in `control/` then `studio/` | |
| `play` | `cargo run --release` in `studio/`; arguments after `--` go to `mstudio` | |
| `docs` | Builds this site into `site/` with MkDocs Material, failing on any warning | |
| `docs-serve` | Serves this site on <http://127.0.0.1:8000>, rebuilding as files change | |

## Recording what the device sends

```sh
tools/keypad/capture.sh <step> "<what you are about to do>" [port]
```

Records the device's messages with `aseqdump` into
`docs/hardware/reloop-keypad-pro/captures/<step>.txt`, under a header
saying what was done. It only listens. The
[investigation](../hardware/reloop-keypad-pro/INVESTIGATION.md) says what
to record.

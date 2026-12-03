---
title: Development
description: The repository's layout, the tools, the checks, how work is tracked in beads, and the conventions.
---

# Development

## Layout

| Path | Holds |
|---|---|
| `control/` | `mstudio-control`: the device-free logic. `profiles/` and `mappings/` hold the Keypad Pro's files |
| `studio/` | `mstudio`: `main.rs` (the program), `ui.rs` and `ui.html` (the debug page), `rig.score` (the instruments it opens) |
| `compositions/filament/` | The piece: `compose.py`, `palette.inc`, the generated `filament.score`, `NOTES.md` |
| `tools/` | `analyze.py` (measures a render), `keypad/capture.sh` (records the device) |
| `docs/` | This site. `hardware/` holds the notes and captures about the device |
| `mise.toml` | Tools (Rust, uv) and tasks |
| `.beads/` | The issue tracker's configuration |

## Tools

Everything goes through [mise](https://mise.jdx.dev); see
[Commands and tasks](reference/commands.md). The ones used while working:

```sh
mise run control    # before every commit: format, lint, tests
mise run play       # the instrument
mise run docs-serve # this site, live
```

## The backlog

Work is tracked with [beads](https://github.com/gastownhall/beads) (`bd`),
whose database lives in `.beads/`.

```sh
bd ready              # what can be done now, most urgent first
bd show <id>          # an issue: why, what, acceptance, design notes
bd human list         # decisions waiting for a person
bd epic status        # progress by theme
bd memories           # the project's working rules
```

The backlog is organised as **epics** (playing feel, gestures, sound,
pads, display, lights, time, tools) whose children are features, tasks,
spikes (questions to answer on the device first) and decisions.
Dependencies keep `bd ready` to what can really be started. Labels give
the part touched (`area:studio`, `area:control`…), the size, and
`device-check` for what must be seen on the device.

## Conventions

- **Commits** follow Conventional Commits with a scope (`feat(control):`,
  `fix(studio):`), and end with the issue's id.
- **An issue is closed when it is seen to work on the device**, and the
  reason says what was seen.
- **Run `mise run control` before committing.** A broken mapping makes
  `mstudio` refuse to start.
- **Shortcuts are marked** with a `shortcut:` comment saying the limit and
  when to do better.
- **Facts about the device carry their source** in the profile's `source`
  fields: captured, read elsewhere, or still unverified.
- **Docs and code are in English**, Markdown files open with front-matter
  (`title`, `description`).

## Adding a controller

1. Write its profile: the ports, then the controls, from what it sends
   (`tools/keypad/capture.sh`, or the debug page's list of unknown
   messages).
2. Write a mapping for it.
3. Make `mstudio` load them: today the Keypad Pro's files are compiled in
   (`studio/src/main.rs`, `PROFILE` and `MAPPING`).

[Learning a device](hardware/LEARNING.md) proposes a walk that would write
the profile by itself.

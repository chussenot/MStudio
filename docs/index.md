---
title: Overview
description: What MStudio is, why it exists, and where to read next.
---

# MStudio

MStudio is two things built on the
[Sonomorph](https://github.com/chussenot/sonomorph) synthesis engine:

| | What | Where |
|---|---|---|
| **A live instrument** | `mstudio`, a program that plays the engine from a hardware controller, the Reloop Keypad Pro | `studio/`, `control/` |
| **Music** | *Filament*, an eight-minute piece written as a program that emits a score | `compositions/filament/` |

```mermaid
flowchart LR
    player((Player)) -- "keys, pads, faders" --> keypad["Reloop Keypad Pro"]
    keypad -- MIDI --> mstudio["mstudio"]
    mstudio -- "lights, display" --> keypad
    mstudio -- "notes, parameters" --> engine["Sonomorph live engine"]
    engine -- audio --> speakers((Speakers))
    compose["compose.py"] -- ".score" --> render["Sonomorph renderer"]
    render --> files[("renders/ QOA, WAV, MP3")]
```

## Why it is built this way

- **The engine stays general.** Sonomorph knows instruments, buses and
  parameters. It knows nothing of devices, modes, scales or sustain pedals.
  Those belong to playing, and live here.
- **A device is data.** What the Keypad Pro sends, how it lights up and how
  its display is written are in a profile file. What each control does, in
  each mode, is in a mapping file. A second controller is a second pair of
  files, not new code.
- **Logic apart from input and output.** The `mstudio-control` crate turns
  bytes into commands and a wanted surface into bytes, with no device, no
  audio and no threads. It is tested with a mock device. The `mstudio`
  program around it does the input, the output and the timing.
- **Everything is checked on the device.** Each behaviour of the instrument
  was tried on a Keypad Pro before it was called done; the
  [history](internals/history.md) says what was seen.

## Where to go next

| If you want to | Read |
|---|---|
| Install it and make a sound | [Getting started](getting-started.md) |
| Know what each control does | [Playing the Keypad Pro](guides/playing.md) |
| See what the program sees | [The debug page](guides/debug-page.md) |
| Render or change the music | [Compositions](guides/compositions.md) |
| Bring another controller | [The device profile](reference/profile.md), [the mapping](reference/mapping.md), [Learning a device](hardware/LEARNING.md) |
| Understand the code | [Architecture](internals/architecture.md) |
| Work on it | [Development](development.md) |

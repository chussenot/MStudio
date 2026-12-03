---
title: The control crate
description: mstudio-control, the device-free logic of the instrument: its modules, its two flows, and how it is tested.
---

# The control crate

`control/` is the Rust crate `mstudio-control`. It turns a device's bytes
into commands, and a wanted surface into the device's bytes, with no
device, no audio, no threads and no clock of its own. Its only
dependencies read TOML.

## Two flows

```mermaid
flowchart LR
    subgraph in["In: what the player did"]
        b1["bytes"] --> msg["midi::Message"] --> dec["Profile::decode"] --> ev["ControlEvent"] --> map["Mapper::handle"] --> cmd["Command"]
    end
    subgraph out["Out: what the device should show"]
        surf["Surface"] --> diff["Differ::flush"] --> op["FeedbackOp"] --> show["Profile::show"] --> b2["bytes"]
    end
```

The application in between (the studio) decides what a command means, and
what the surface should be.

## Modules

| Module | Types | Does |
|---|---|---|
| `midi` | `Message`, `ParseError` | Reads one whole message, without allocating. Channels count from 1 |
| `event` | `ControlId`, `ControlEvent` | A device-neutral event: `Pressed`, `Pressure`, `Released`, `Absolute`, `Relative`, about one control of a group |
| `profile` | `Profile`, `Group`, `Device`, `Lights`, `Display`, `Tempo`, `Encoding`, `Along` | The [device profile](../reference/profile.md): decodes a message with one table lookup, turns a light or a display row into bytes, builds the tempo message |
| `mapping` | `Mapper`, `Command`, `Bind`, `Action`, `Look`, `Lit`, `Takeover`, `Param` | The [mapping](../reference/mapping.md): modes, bindings, the value of every parameter, held controls, pickup, which controls are lit |
| `feedback` | `Surface`, `Light`, `Meaning`, `Motion`, `Differ`, `FeedbackOp` | What the surface should show, how it looks at a given moment (blinking), and the least to send to get there |
| `transport` | `Inbox`, `MidiOutput` | A bounded queue for a MIDI callback, and an output trait. Written before the device arrived; the studio does not use them |
| `mock` | `MockController` | A device made of a profile, for tests: `press`, `slide`, `turn` give the bytes it would send |

## The mapper's state

The mapper is the only stateful part. It holds:

- the current **mode**;
- every **parameter's value**, so that an encoder steps from where it is
  and a toggle knows its side;
- the controls **held down**, for gestures such as SHIFT + push and a push
  that speeds an encoder up;
- for each fader, its **grip**: the parameter it last moved and whether it
  has hold of it, for pickup.

`Mapper::sync_param` lets the application correct a value it changed
itself (the studio does so for the instrument picked, held to the rig's
range).

## Lights, and why they are a diff

```mermaid
flowchart LR
    m["Mapper::lights<br/>(the mode's bound lights)"] --> paint["the studio paints a Surface"]
    paint --> at["Surface::at(now)<br/>blinking lights in their dark half are absent"]
    at --> d["Differ::flush<br/>only what changed, lights before rows, within a budget"]
    d --> s["Profile::show<br/>colour byte or 127/0, in every bank"]
```

A device takes a limited number of messages; sending the whole surface on
every change would flood it. The differ remembers what the device was
told, and `invalidate()` forgets it when the device comes back, so the
next flush sends everything again.

## Tests

`cargo test` in `control/`, or `mise run control`.

| Where | Proves |
|---|---|
| `src/midi.rs` | Channels from 1, pitch bend signed, SysEx payload, bad bytes are errors |
| `src/profile.rs` | Each relative convention, pads, strips along channels, banks, encode inverts decode, bad profiles refused |
| `src/feedback.rs` | Blink timing, a first flush sends everything and a second nothing, budgets, invalidation |
| `tests/keypad_pro.rs` | The shipped profile and mapping through the mock: modes, faders per mode, encoders at their ends, toggles, the light bytes the device was seen to take, pickup, reversed bindings, fast and reset gestures, the scale on the pads, the tempo bytes, latching VEL, every cutoff in octaves, typos refused |

---
title: Architecture
description: MStudio in the C4 model, from the system in its context down to the components of the live instrument, and one message followed through it.
---

# Architecture

This page follows the [C4 model](https://c4model.com): the system in its
context, the containers it is made of, the components of the one that
matters most, then one message followed end to end.

## 1. System context

```mermaid
C4Context
    title MStudio in its context
    Person(player, "Player", "Plays the instrument with keys, pads, faders and knobs")
    Person(dev, "Developer", "Builds the instrument and checks it on the device")
    System(mstudio, "MStudio", "A live instrument and the music written for it")
    System_Ext(keypad, "Reloop Keypad Pro", "MIDI controller: 25 keys, 16 RGB pads, 8 strips, a 4x16 display")
    System_Ext(sonomorph, "Sonomorph", "Synthesis engine: renders scores, and plays live")
    System_Ext(audio, "Sound card", "Speakers or headphones")
    Rel(player, keypad, "Plays")
    BiRel(keypad, mstudio, "MIDI: notes in; lights, display, tempo out")
    Rel(mstudio, sonomorph, "Notes, parameters; scores to render")
    Rel(sonomorph, audio, "Audio", "cpal")
    Rel(dev, mstudio, "Debug page")
    UpdateLayoutConfig($c4ShapeInRow="3", $c4BoundaryInRow="1")
```

MStudio owns everything about the device and about playing. Sonomorph owns
sound: it has instruments, buses and live parameters, and no idea of a
controller, a mode, a scale or a pedal.

## 2. Containers

```mermaid
C4Container
    title The containers of MStudio
    Person(player, "Player")
    System_Ext(keypad, "Reloop Keypad Pro")
    System_Ext(engine, "Sonomorph live engine", "LiveOutput: a studio opened from a rig, played by events")
    System_Ext(renderer, "sonomorph-render", "Built by mise at a pinned commit")
    Container_Boundary(m, "MStudio") {
        Container(studio, "mstudio", "Rust binary", "Reads the device, plays the engine, lights the device, serves the debug page")
        Container(control, "mstudio-control", "Rust library", "Profile and mapping: bytes to commands, wanted surface to bytes. No I/O")
        ContainerDb(files, "Profile and mapping", "TOML", "The device, and what each control does")
        Container(page, "Debug page", "HTML in a browser", "The surface drawn, every message, the guided walk")
        Container(compose, "compose.py", "Python", "Writes Filament as a score")
    }
    Rel(player, keypad, "Plays")
    BiRel(keypad, studio, "MIDI")
    Rel(studio, control, "Uses")
    Rel(control, files, "Reads")
    Rel(studio, engine, "Events")
    Rel(page, studio, "HTTP, SSE")
    Rel(compose, renderer, ".score")
    UpdateLayoutConfig($c4ShapeInRow="3", $c4BoundaryInRow="1")
```

| Container | Technology | Responsibility |
|---|---|---|
| `mstudio` (`studio/`) | Rust; midir, libc, Sonomorph with `render-advanced` and `output` | Everything with a clock or a socket: MIDI in and out, the engine, the display's pace, blinking, reconnection, the debug server |
| `mstudio-control` (`control/`) | Rust; serde, toml | Pure logic, tested with a mock device |
| Profile and mapping | TOML, compiled into `mstudio` with `include_str!` | What the Keypad Pro is, and what it does |
| Debug page | HTML and JavaScript, served by `mstudio` | Seeing and checking |
| Compose pipeline | Python, standard library; Sonomorph's renderer via mise | The music |

## 3. Components of the live instrument

```mermaid
C4Component
    title Inside mstudio and mstudio-control
    Container_Boundary(ctl, "mstudio-control") {
        Component(midi, "midi", "Message::parse", "Bytes to a typed MIDI message")
        Component(profile, "profile", "Profile", "Message to ControlEvent; FeedbackOp to bytes")
        Component(mapping, "mapping", "Mapper", "ControlEvent to Command, by mode; parameter values; pickup; which lights")
        Component(feedback, "feedback", "Surface, Differ", "What to show, and only what changed")
    }
    Container_Boundary(st, "mstudio") {
        Component(io, "MIDI in and out", "listen, light, Framer", "Ports by name, a queue from the MIDI thread")
        Component(loop, "Run loop", "main", "Reconnection, display pace, blinking, the commands acted on")
        Component(wires, "Wiring", "wire, wiring", "Parameter names to engine targets")
        Component(own, "What the engine lacks", "Sustain, Mix, scales, shapes, tap", "Pedal, mute and solo, scales, velocity, tempo")
        Component(ui, "Debug server", "ui.rs", "HTTP, server-sent events")
    }
    Rel(io, midi, "bytes")
    Rel(midi, profile, "Message")
    Rel(profile, mapping, "ControlEvent")
    Rel(mapping, loop, "Command")
    Rel(loop, wires, "SetParam")
    Rel(loop, own, "notes, switches")
    Rel(loop, feedback, "Surface")
    Rel(feedback, profile, "FeedbackOp")
    Rel(profile, io, "bytes")
    Rel(loop, ui, "trace")
    UpdateLayoutConfig($c4ShapeInRow="2", $c4BoundaryInRow="2")
```

Details: [the control crate](control.md) and [the studio](studio.md).

## 4. One message, end to end

A fader moved in the instrument mode, once it has caught up with its
parameter:

```mermaid
sequenceDiagram
    participant K as Keypad Pro
    participant M as MIDI thread
    participant L as Run loop
    participant C as mstudio-control
    participant E as Sonomorph
    participant P as Debug page
    K->>M: B1 17 50 (controller 23, channel 2, value 80)
    M->>L: queue (bounded, never blocks)
    L->>C: Message::parse, Profile::decode
    C-->>L: Absolute { fader 0, 80 }
    L->>C: Mapper::handle
    C-->>L: SetParam { instrument.gain, -9.54 }
    L->>E: Set { Instrument(15), Gain, -9.54 }
    L->>P: the trace
    Note over L: next turn of the loop, at most 35 ms later
    L->>K: display rows 3 and 4: instrument.gain, -9.54
```

## The decisions behind it

| Decision | Why |
|---|---|
| A device is two data files | A second controller should not be code. The Keypad Pro's whole description, ports and lights included, is data |
| Logic with no I/O | The mapping, pickup, lights and display are tested without a device or a sound card |
| The engine is not changed for the device | Sustain, mute and solo, scales, velocity shapes and tap tempo live in the studio. A feature that needs the engine to change is marked so in the backlog |
| MIDI by port name, through the ALSA sequencer | USB and Bluetooth are then the same path, and a port that comes back is found again |
| The host is the clock | The device does not animate its lights; the studio times blinks, the display's pace and reconnection on its own loop |
| One thread acts | The MIDI callback only queues. The loop owns all state; the engine has its own audio thread |

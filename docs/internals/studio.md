---
title: The studio
description: mstudio, the program around the control crate: how it starts, what each turn of its loop does, how names reach the engine, and what it does that the engine cannot.
---

# The studio

`studio/` is the `mstudio` binary. It owns everything with a clock or a
socket: the MIDI ports, the engine, the device's display and lights, and
the debug page. Its logic comes from the [control crate](control.md).

## Threads

| Thread | Does |
|---|---|
| Main | The run loop: owns all state |
| MIDI input (midir) | Copies each message into a bounded queue (256), and nothing else |
| Engine audio (cpal, inside Sonomorph) | Renders; takes events from its own bounded queue |
| Meter | Every 60 ms, reads the engine's output level for the page |
| Debug server | One thread a connection |

## Starting

```mermaid
flowchart TD
    a["Arguments: --port, --instrument, --tempo, --ui, rig"] --> b["Load the profile and mapping (compiled in)"]
    b --> c["Tempo: --tempo, or the rig's first tempo line"]
    c --> d["Listen: the first input port named like the profile's inputs"]
    d --> e["Open the engine on the rig: LiveOutput"]
    e --> f["Resolve the instrument, the drum kit, buses, aux returns; wire the parameters"]
    f --> g["Warn if the sound goes out over Bluetooth"]
    g --> h["Serve the debug page"]
    h --> i["Open the output port; greet the device: take the display, give the tempo"]
    i --> j["Paint the surface; catch Ctrl-C and SIGTERM"]
    j --> loop(["Run loop"])
```

## Each turn of the loop

```mermaid
flowchart TD
    s{"Stop asked?"} -- yes --> bye["Lights out, rows blanked, display given back, exit"]
    s -- no --> l["Show the lights as they look now<br/>(this is what makes them blink)"]
    l --> p["An instrument was picked? Rewire to it"]
    p --> r["Build the four rows; mirror lights and rows to the page"]
    r --> row["One display row, if 35 ms have passed"]
    row --> w["Once a second (4 a second while away): is the device's port there?<br/>gone: drop it; back: listen, light, greet, resend everything"]
    w --> q["Wait up to 35 ms for a message"]
    q -- none --> s
    q -- message --> d{"A control of the profile?"}
    d -- yes --> m["Mapper::handle, then act on the Command; repaint"]
    d -- no --> k["Keys, sustain, modulation and pitch wheels; or report it unknown"]
    m --> send["Send the engine event; tell the page"]
    k --> send
    send --> s
```

The loop never sleeps for longer than 35 ms, so blinking, the display's
pace and reconnection all run on the same clock, with no timer thread.

## From a name to the engine

The mapping says `instrument.cutoff`; the engine wants
`Set { Instrument(15), Cutoff, value }`. `wire` makes that link once for
every parameter of the mapping, and again when the played instrument
changes.

| Name | Becomes |
|---|---|
| `instrument.*`, `patch.*` | `Set` on the instrument the keys play |
| `bus.<n>.*` | `Set` on the rig's n-th bus |
| `master.*` | `Set` on the master |
| `*.send.<aux>` | `SetSend` to that aux return |
| `bus.<n>.mute`, `bus.<n>.solo` | The studio's own mixer |
| `scale.type`, `scale.root`, `keys.instrument` | The studio's own state |
| anything else | Nothing yet: said once on the terminal, grey on the page |

A test fails if the mapping names a parameter the studio neither wires nor
lists as not wired yet.

## What the studio does that the engine cannot

| Feature | How |
|---|---|
| Mute and solo | Bus gains of −200 dB, keeping what each fader asked for |
| Sustain | Note-offs held back while the pedal is down, sent together when it comes up; left to the device while its arpeggiator runs |
| Scales on the pads | Nine scales, a step a pad from C3, an octave higher each time round; a note ends at the pitch it started with |
| Velocity shapes | A lookup on every note: linear, soft, hard, fixed |
| Choosing the instrument | Rewiring every `instrument.*` name; held notes end where they started |
| Tap tempo | The mean of the last four gaps, a new count after two seconds; sent to the device's arpeggiator |
| Following the device's arpeggiator | The ARP button's state: while it runs, SUS and the navigation knob are the device's |
| Blinking | `Surface::at` on every turn |

## Stopping

Ctrl-C or SIGTERM sets a flag the loop reads within 35 ms. It then puts
every light out, blanks the display row by row at its pace, sends the
message that gives the display back, and exits.

## Known limits

Each is marked `shortcut:` in the code, with when to do better.

- The debug server is hand-written HTTP, for one person on one machine.
- Bluetooth audio is detected through PipeWire's `wpctl` only.
- The tempo is read from the rig's own file, not from files it includes.
- Sonomorph comes from the directory beside the repository, not from the
  pinned commit the renders use.
- Pad pressure is read and dropped; nothing uses it yet.
- If the device is absent at start, `mstudio` exits; it reconnects only
  once it has started.

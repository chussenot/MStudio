---
title: "Architecture plan, before the device"
description: "Design notes written before the Keypad Pro arrived: the plan for the control layer. Kept for its reasoning; the current design is in Internals."
---

# Architecture

!!! note "Written before the device arrived"
    This plan predates the Keypad Pro on the desk. Much of it was built differently; see [Architecture](../../internals/architecture.md) for what exists.

## 1. Assessment of what exists

### MStudio [F]

| Asked for | Found |
|---|---|
| Language, build | Python 3 (one generator, one analysis script), GNU Make. No Rust before this change. |
| MIDI, device discovery, event dispatch | None. |
| Real-time audio, threads | None. `make` renders a file offline and exits. |
| Instruments, tracks, patterns, effects, automation, transport | As *score concepts* only: `compose.py` writes notes and ramps; `palette.inc` declares instruments and buses. Nothing is an object at run time. |
| Configuration, persistence, UI | Files in git. No UI. |
| How it talks to Sonomorph | It shells out to `sonomorph-render` on a `.score` and reads back a WAV or QOA. |

**Reusable:** the score vocabulary (instrument and bus names are the natural
parameter names), `compose.py --solo` (renders stems), `tools/analyze.py`.
**Missing:** everything a control surface connects to.

### Sonomorph [F] (at `4406271`)

| Part | What it is | Real time? |
|---|---|---|
| `advanced::render_score` | The studio: parses a whole `.score`, renders it to float stereo, returns. C, behind FFI. | No. About 9× faster than real time on one core (Filament: 530 s of audio in 60 s). |
| `advanced::Mixer` / `chip8::Mixer` | Plays embedded clips: one music loop with crossfade, effect voices with gain, pan and playback rate. | Yes: runs in the audio callback, no allocation (`tests/no_alloc.rs`). |
| `advanced::Output` / `device.rs` | A cpal stream; commands arrive over `std::sync::mpsc::channel` and are drained with `try_recv` in the callback. | Yes. Note the channel is **unbounded**: sending allocates on the sender's side, never in the callback. |
| Synth voices, filters, reverbs, buses | Exist only inside a render. | No run-time handle on any of them. |

**Consequence.** "Direct control of the Sonomorph audio engine" has, today,
exactly five verbs (`Play`, `Music`, `MusicLevel`, `Enable`, `CutHeld`).
The request's own rule applies: *do not expose parameters that the engine
does not support*.

### Constraints carried forward

- The audio callback may not allocate, lock or block. Anything from the
  surface reaches it as a `Copy` value over a queue.
- MIDI arrives on a library's thread (ALSA sequencer, via midir). That
  callback should do no more than push bytes into a bounded queue.
- A render is seconds of CPU. It belongs on a worker thread, never on the
  control or audio thread.

## 2. Layers [P]

```text
 Reloop Keypad Pro
      │  USB MIDI
 ┌────▼─────────────┐
 │ transport        │  MidiOutput trait, bounded Inbox      (backend: not written)
 └────┬─────────────┘
      │ bytes
 ┌────▼─────────────┐
 │ midi             │  Message::parse: bytes → typed message, no allocation
 └────┬─────────────┘
 ┌────▼─────────────┐
 │ profile          │  device as data: message → ControlEvent
 └────┬─────────────┘   profiles/reloop-keypad-pro.toml (unverified)
      │ ControlEvent { control, … }       no channel, no CC number
 ┌────▼─────────────┐
 │ mapping          │  modes, bindings, parameter values → Command
 └────┬─────────────┘   mappings/reloop-keypad-pro.default.toml
      │ Command (Copy)
 ┌────▼─────────────┐
 │ application      │  DOES NOT EXIST YET. Owns transport state, clips,
 │                  │  renders; talks to Sonomorph.
 └────┬─────────────┘
      │ Surface (what should be shown)
 ┌────▼─────────────┐
 │ feedback         │  Differ: only changes, a bounded number per flush
 └────┬─────────────┘
      │ FeedbackOp { Light | Line }
 ┌────▼─────────────┐
 │ device encoder   │  NOT WRITTEN: op → bytes for this device (PROTOCOL.md §3)
 └──────────────────┘
```

Mapping to the modules the brief names: `midi_transport` → `transport`;
`reloop_keypad_pro` → a profile file plus (later) one encoder module, not a
crate of code; `control_mapping` → `mapping`; `hardware_feedback` →
`feedback`.

**Why the device is data, not a driver module.** Everything known about its
input fits five encodings (note, button, absolute, two kinds of relative).
A second controller is then a second TOML file. Only output needs code per
device, and that is one function from `FeedbackOp` to bytes.

**What each layer may know:**

| Layer | Knows MIDI | Knows the device | Knows modes | Knows audio |
|---|---|---|---|---|
| transport, midi | yes | no | no | no |
| profile | yes | yes (data) | no | no |
| mapping | no | names only | yes | no |
| feedback | no | no | no | no |
| device encoder | yes | yes | no | no |
| application | no | no | reads | yes |

## 3. Threads and queues [P]

```text
 MIDI thread (midir/ALSA)        control thread                 audio thread (cpal)
 ────────────────────────        ──────────────                 ───────────────────
 callback: InboxSender::push ──► Inbox::pop                      Mixer::render
   never blocks, never allocs    parse → decode → map              drains a bounded
   full queue: drop + count      → Command                          SPSC queue with
                                 apply to app state ──────────────► try-pop only
                                 every ~35 ms: Differ::flush
                                 → encoder → MidiOutput::send     worker thread
                                 render requests ────────────────► render_score
                                                                   (seconds; result
                                                                    swapped in whole)
```

- **Inbox** (written): bounded, fixed-size messages, drops and counts when
  full. A fader sweep is about 127 messages; 1024 slots is ample.
- **Control → audio** (not written): must be bounded and wait-free on the
  audio side. `Command` is `Copy` with no heap for this reason. Sonomorph's
  own `Output` uses an unbounded std channel; for a surface that can emit a
  thousand events a second, use a bounded SPSC ring (`rtrb`, see
  REFERENCES.md) or bound the std channel with `sync_channel` and coalesce
  on the control thread.
- **Coalescing** belongs on the control thread: of ten fader values in one
  tick, send the last.
- **Disconnection** is a state, not an error: `MidiOutput::send` returns
  `Disconnected`, the application carries on, and on reconnect
  `Differ::invalidate()` makes the next flush resend everything.

## 4. Reaching the engine

The open decision. Three routes, in the order I recommend them.

| | A. Clip and stem player | B. Render on change | C. Live studio |
|---|---|---|---|
| Idea | Pre-render one-shots, loops and per-bus stems; play and mix them at run time. | A control edits a score parameter; a worker re-renders a short audition and swaps it in. | A new Sonomorph API that runs the studio block by block with live notes and parameters. |
| Sonomorph change | None. Uses `Mixer`, `advanced::qoa`, `render_score`. | None. | Large: a public streaming API over the C studio, real-time safe voice allocation, parameter smoothing. |
| Latency | Audio buffer (ms). | A render: ~0.1 s per second of audio, plus sample loading. Fine on release, not while turning. | Audio buffer. |
| Serves | Instrument (triggering), mixer (stem gains, mute, solo), sequencer, performance. | Sound design, generative, anything that changes the score. | Everything. |
| Honest limits | Filter, envelope, send per note: not live. Stems carry their bus processing; the master compressor and limiter are not reproduced, so the sum is not the master render. Pitch is playback rate. | Not playable. Each change costs CPU. | Months, and it changes the engine "merely to accommodate the controller", which the brief rules out. |

**Recommendation:** A, then B. Together they make five of the six modes
real with no engine change. Treat C as a separate Sonomorph proposal, to be
argued on its own merits (a playable engine), not as part of this
integration. The studio already renders in 32-frame blocks internally, so C
is plausible; it is not small.

Route A needs one thing Sonomorph's mixer does not have: several clips
started together and kept in sync (stems). That is an MStudio-side player
over `advanced::qoa`, not an engine change.

## 5. Dependencies

Chosen now: `serde` (derive) and `toml`, for the two data files. Nothing
else. The rationale for each crate considered is in
[REFERENCES.md](REFERENCES.md#rust-crates).

## 6. Implementation sequence [P]

| Step | What | Needs hardware |
|---|---|---|
| 0 | This change: crate, profile, mapping, mock, docs. | No |
| 1 | Run INVESTIGATION.md phases A–D; correct the profile; set it `verified`. | **Yes** |
| 2 | `transport` backend on midir behind a feature; a `keypad-monitor` binary that prints decoded events. | Yes, to test |
| 3 | Phases E–F; write the device encoder (lights, display, handshake) with captured bytes as test vectors. | **Yes** |
| 4 | Decide the engine route (§4). | No |
| 5 | The application core: transport state, clip and stem player (route A), wired to `Command`. | No |
| 6 | Instrument and mixer modes end to end; then sequencer and performance. | For feel |
| 7 | Render-on-change (route B); sound design and generative modes. | No |

Steps 4 and 5 do not wait for the device and are the larger part of the work.

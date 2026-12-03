---
title: "The Reloop Keypad Pro"
description: "The controller MStudio plays: what it is, what is known about it, and where each fact came from."
---

# Reloop Keypad Pro in MStudio

Preparation for making the Keypad Pro a native control surface for MStudio
and Sonomorph. **No device has been connected yet.** Nothing in this
directory was observed on hardware; every statement carries one of four
labels:

| Label | Meaning |
|---|---|
| **[F]** fact | Read directly in source code or a mapping file, cited by file. A fact about *that code*, not yet about the device. |
| **[A]** assumption | Inferred from those sources or from retailer listings. |
| **[H]** hardware | Needs the device to settle. Each has an id in [PROTOCOL.md](PROTOCOL.md) and a step in [INVESTIGATION.md](INVESTIGATION.md). |
| **[P]** proposal | An MStudio design decision. Ours to change. |

> **Since this was written (2026-12-02).** The device is here and two
> things below are no longer true. Its input was captured
> ([captures/](captures/README.md)) and matches the profile wherever it was
> exercised; the profile stays `unverified` until the rest of
> INVESTIGATION.md is run. And Sonomorph can now be played in real time
> (`advanced::LiveOutput`: live notes, parameters and sends), which is
> route C of ARCHITECTURE.md §4. `studio/` is the application built on it:
> `mise run play`. It reaches the device through midir, over USB or
> Bluetooth ([BLUETOOTH.md](BLUETOOTH.md)), and lights it. The rest of
> these documents has not been revised.

## Read this first: three findings that shape everything

1. **MStudio has no application to integrate into [F].** The repository is
   one composition: a Python generator, an instrument file, a Makefile and
   an analysis script. There is no Rust code, no MIDI, no event system, no
   UI, no persistence, no real-time thread. "Integration" therefore starts
   by creating the control layer, and it has nothing to plug into yet.
2. **Sonomorph cannot be played in real time [F].** Its studio
   (`engine/advanced/`) renders a whole `.score` file offline. Its run-time
   half is a mixer that plays pre-rendered clips, with five commands
   (`Play`, `Music`, `MusicLevel`, `Enable`, `CutHeld`). No filter cutoff,
   envelope, bus gain or send exists at run time. Four of the six requested
   modes ask for live parameters the engine does not have.
3. **The two references agree, and neither is a specification [F].** Bitwig's
   script and Remotify's template give the same numbers wherever both speak
   (pads, strips, faders, encoders, transport). They disagree on one
   encoder's direction, and only Bitwig covers lights, display and the mode
   handshake.

What follows from them: the surface can be designed and tested now, against
a mock; the hardware profile stays marked unverified; and the engine
question (how a fader reaches a sound) is the real open design decision,
laid out in [ARCHITECTURE.md](ARCHITECTURE.md), "Reaching the engine".

## The device, as far as anyone has told us

| Feature | Value | Label and source |
|---|---|---|
| Pads | 16, on notes 32–47, channel 10 | [F] Bitwig `RgbButton.java`, Remotify `reloop_keypad_pro.json` |
| Pad layout | 2 rows of 8 | [A] Remotify's `control_pads_rows: 2, columns: 8` |
| Pad velocity, polyphonic aftertouch | Expected | [A] Bitwig forwards `A9` (poly pressure, channel 10); retailers list aftertouch. [H] U3 |
| Pad banks | Bitwig declares 64 pad notes (32–95) | [F]; four banks of 16 is [A]. [H] U4 |
| Pad RGB | One byte: 2 bits each of red, green, blue, plus a "bright" bit | [F] Bitwig `ReloopRgb.java`. [H] U8 |
| Channel strips | 8: fader, endless encoder with push, three buttons, three shifted buttons | [F] both |
| Extra knobs per strip | Two absolute controllers ("send 1", "send 2") | [F] both. Physical knobs or a layer of the encoder: [H] U5 |
| Master fader | Controller 7, channel 1 | [F] both |
| Navigation encoder | With push, and a shifted layer | [F] both. Direction disputed: [H] U6 |
| Transport and function buttons | About 25 | [F] Bitwig `Assignment.java` |
| Display | 4 rows of 16 characters, by SysEx | [F] Bitwig `ScreenBuffer.java`. [H] U9 |
| Keys | 25 mini keys | [A] retailers. Channel and aftertouch: [H] U7 |
| Pitch and modulation, sustain input | Present | [A] retailers |
| Connections | USB; Bluetooth MIDI; 3.5 mm MIDI out | [A] retailers |
| Linux port name | `Keypad Pro MIDI 1` | [F] Bitwig `KeypadProExtensionDefinition.java`. [H] U2 |

Retailers disagree on the rotary count (8, 24 or 25). The manual
(RDJKEYPADPRO User Guide, Rev. 2) was located but not read: it is the first
thing to check against this table.

## What is in the repository

| Path | What |
|---|---|
| [ARCHITECTURE.md](ARCHITECTURE.md) | Assessment of MStudio and Sonomorph, the layers, threads, and how a control reaches a sound. |
| [CONTROL_MODES.md](CONTROL_MODES.md) | The six modes, each control's job, and what the engine can honour today. |
| [PROTOCOL.md](PROTOCOL.md) | Every message known, by source, and the numbered unknowns. |
| [INVESTIGATION.md](INVESTIGATION.md) | What to run the day the device arrives. |
| [REFERENCES.md](REFERENCES.md) | Sources, commits, licences, and the dependency decisions. |
| [BLUETOOTH.md](BLUETOOTH.md) | The device over Bluetooth, from the hardware: pairing, how Linux shows it, playing, what fails and why. |
| `captures/` | Empty. Where the investigation's traces go. |
| `control/` | The Rust crate `mstudio-control`: MIDI parsing, device profiles, mapping, feedback diff, a bounded inbox, a mock controller. 26 tests. |
| `control/profiles/reloop-keypad-pro.toml` | The device's input, as data, every line sourced. `status = "unverified"`. |
| `control/mappings/reloop-keypad-pro.default.toml` | The default mapping: six modes. |
| `tools/keypad/capture.sh` | Wraps `aseqdump` / `amidi` to record a labelled capture. |

## Not done, on purpose

- No MIDI transport backend (`midir`): it needs ALSA and a device to mean anything.
- No light, display or handshake encoder: the bytes are known only from Bitwig's source.
- No SysEx has been sent to anything.
- No change to Sonomorph.
- No UI, no mapping editor.

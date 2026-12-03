---
title: "Protocol"
description: "Every message the Keypad Pro sends and takes, by source, and the questions still open."
---

# Protocol: what is known, by source

**Validation status: nothing below has been seen on a wire.**

Sources: **B** = Bitwig's script (`bitwig-extensions` @ `35a3bc3`,
`controllers/reloop/`); **R** = Remotify's template (`controller-templates`
@ `ab48e6b`, `reloop_keypad_pro.json`). Channels are 1–16 (B's source
counts from 0; one has been added). Numbers are decimal unless written
`0x`.

All of this describes the device after B's handshake ("DAW mode", §3.1).
Whether the device sends the same messages without it is unknown (U1). R
was presumably made without any handshake, and gives the same numbers,
which suggests it does; that is an inference.

## 1. Input

### 1.1 Pads

| Control | Message | Source |
|---|---|---|
| Pad press | Note On, channel 10, notes 32–47, velocity | B `RgbButton.java` (`createNoteOnActionMatcher(9, index + 0x20)`), R |
| Pad release | Note Off, same note | B |
| Pad pressure | Polyphonic pressure, channel 10 | B `DrumPadLayer.java`: note input mask `A9????`. Expected, not handled by B itself. |

B creates 64 pad buttons (notes 32–95) and maps them onto 16 drum pads with
`MAPPING[i % 16]`; R lists 16 in a 2×8 grid. See U4.

B's pad order for drums, `{4,5,6,7,12,13,14,15,0,1,2,3,8,9,10,11}`, implies
the 16 notes are not laid out in simple reading order. See U4.

### 1.2 Channel strips

Strip *n* (1–8) is channel *n*+1.

| Control | Controller | Values | Source |
|---|---|---|---|
| Encoder turn | 16 | relative, two's complement: 1… clockwise, 127… counter-clockwise | B `ChannelControls.java` (`createRelative2sComplementCCValueMatcher`), R (`left 127, right 1`) |
| Knob A ("send 1") | 17 | absolute 0–127 | B, R |
| Knob B ("send 2") | 18 | absolute 0–127 | B, R |
| Button 1 (select; R: "Group") | 19 | 127 down, 0 up | B, R |
| Button 2 (solo) | 20 | 127 / 0 | B, R |
| Button 3 (arm) | 21 | 127 / 0 | B, R |
| Encoder push | 22 | 127 / 0 | B |
| Fader | 23 | absolute 0–127 | B, R |
| Shifted button 1 | 48 | 127 / 0 | B |
| Shifted button 2 (mute) | 49 | 127 / 0 | B, R |
| Shifted button 3 (stop) | 50 | 127 / 0 | B, R |

B declares 32 strips: bank *b* (0–3) uses controllers 16+8*b* … 23+8*b* and
shifted buttons 48+3*b* … 50+3*b*. See U5.

### 1.3 Global controls (channel 2 unless noted)

| Control | Controller | Source |
|---|---|---|
| Master fader | 7 on **channel 1**, absolute | B, R |
| Navigation encoder | 100: one value per step, 1 or 127 | B `StepEncoder.java`, R. Direction disputed: **U6** |
| Navigation encoder, shifted | 121: as above | B, R |
| Navigation push | 126 | B, R |
| Shift | 120 | B, R |
| "CC" state | 103: nonzero while the pads are in a CC mode | B `MidiProcessor.java` (matches on any channel) |
| Play / scene launch | 80 / 81 | B `Assignment.java`, R |
| Stop / stop all | 82 / 83 | B, R |
| Record / overdub | 84 / 85 | B, R |
| Loop / undo | 86 / 87 | B, R |
| Zoom in / grid back | 88 / 89 | B |
| Zoom out / grid forward | 90 / 91 | B |
| Automation / previous marker | 92 / 93 | B |
| Metronome / next marker | 94 / 95 | B, R (94) |
| Tap / marker | 98 / 99 | B, R (98) |
| View | 97 | B |
| Back (R: "Perform") | 101 | B, R |
| Custom (R: "Clip Launcher") / custom shifted | 105 / 106 | B, R |
| Scene down / scene up | 113 / 115 | B |
| Shift + reset | 116 | B |

The odd-numbered neighbours look like the shifted function of the button
before them; that pairing is [A].

R also lists controller 1 on channel 10 (a slider) and controller 64 on
channel 1 (a button): probably the modulation wheel and sustain pedal as
R's author found them. Unconfirmed.

### 1.4 Keyboard, wheels

Not described by either source. B forwards notes, pressure, pitch bend,
controller 1 and controller 64 on every channel except 10 to the DAW. See U7.

## 2. Discrepancies between the sources

| # | Subject | B | R | Held in the profile |
|---|---|---|---|---|
| D1 | Navigation encoder direction | value 127 → `+1` | 127 = left, 1 = right | R's (1 is clockwise), flagged |
| D2 | Pad count | 64 notes | 16 notes | 16 |
| D3 | Strip button 1 | "track select" | "Group" | neutral name `strip_select` |
| D4 | Pad colours | bit fields (§3.2) | a list of named velocities (1, 4, 5, … 42, 112, 127) | neither: output is not implemented |
| D5 | Button lights | every strip button and transport button has one | only some carry LED fields | not implemented |
| D6 | Controllers 88 and 90 | named zoom **in** and zoom **out**, then bound the other way round in the script | zoom **out** and zoom **in** | not in the profile |

D4 in detail: R's names fit B's bit layout at the extremes (112 = bright
red, 127 = bright white, 1 = dark blue) but not everywhere ("white: 22",
"yellow: 21" would be greys in B's layout). Either R's names are loose, or
the palette differs outside DAW mode. See U8.

## 3. Output (from B only; **not implemented, not sent**)

### 3.1 Handshake and mode

| Step | Bytes | Direction | Source |
|---|---|---|---|
| Host announces itself | `F0 00 20 7F 00 F7` | host → device | B `MidiProcessor.init` |
| Device is ready | `B1 7A 7F` (controller 122 = 127, channel 2) | device → host | B `onMidi0` |
| Enter DAW mode, 200 ms later | `F0 26 4A 16 01 01 F7` | host → device | B `ENTER_DAW_MODE` |
| Leave DAW mode | `F0 26 4A 16 01 00 F7` | host → device | B `EXIT_DAW_MODE` (declared, never sent: commented out) |
| Tempo | `F0 26 4A 16 03 <bpm >> 7> <bpm & 0x7F> 00 F7`, 20–480 | host → device | B `updateTempo` |

`26 4A 16` is presumably a vendor and model prefix. Not a registered
three-byte manufacturer id form (`00 xx xx`); what it means is unknown.

### 3.2 Pad lights

`99 <note> <colour>`: a Note On on channel 10 to the pad's own note, the
velocity being the colour (B `RgbButton.updateStateNote`).

| Bits | 6 | 5–4 | 3–2 | 1–0 |
|---|---|---|---|---|
| Meaning | bright | red | green | blue |

B's named colours: off `0x00`; red `0x30` / `0x70`; orange `0x34` / `0x74`;
yellow `0x3C` / `0x7C`; green `0x0C` / `0x4C`; blue `0x0F` / `0x4F`; white
`0x3F` / `0x7F` (dim / bright).

B blinks and pulses **from the host**, on a 35 ms timer, by alternating two
colours. Nothing in B suggests the device animates by itself.

B resends a pad's colour when the pad is released (`restoreLastColor`),
which suggests the device changes the light itself while a pad is held.

### 3.3 Button lights

The button's own controller on its own channel, 127 on, 0 off
(B `LedButton.java`, `ChannelControls.handleLightChange`).

### 3.4 Display

`F0 26 4A 16 04 <row 0–3> <16 bytes> F7` (B `ScreenBuffer.sendLine`).

- 16 bytes always: ASCII below 128, space-padded.
- B replaces accented letters with plain ones and anything else with a space.
- B sends **one changed row per 35 ms tick**, never more.

## 4. Unknowns

| Id | Question | Investigation step |
|---|---|---|
| U1 | Does the device send §1's messages without the handshake? What does it send in its other modes? | B3, D2 |
| U2 | USB ids, interfaces, how many MIDI ports, their names on Linux | A, B |
| U3 | Pad velocity range and curve; is pressure polyphonic, channel, or absent; its rate | C1 |
| U4 | The physical position of each pad note; what the 64 notes are (banks?) and how a bank is chosen. Position settled: reading order, top row first, in every bank (`captures/guided-1796243917.json`). How a pad bank is chosen: open | C1 |
| U5 | Are knobs A and B physical? What selects strip banks 1–3? | C2 |
| U6 | Which navigation-encoder value is clockwise; do the strip encoders accelerate (send 2, 3, … on a fast turn) | C4 |
| U7 | Keyboard channel, velocity, aftertouch; pitch and modulation; sustain; octave buttons | C5 |
| U8 | Does the colour byte behave as §3.2 says; how many distinct colours; does it work outside DAW mode; latency and maximum rate. Partly settled: it does behave so over USB, and pads lit on a device just switched on with nothing sent before: DAW mode is not needed for the lights | E |
| U9 | Display: is the frame as §3.4; character set above ASCII; is a faster rate than one row per 35 ms safe; does it persist. Settled in part on 2026-12-02: the frame is right, the display takes rows only after "enter DAW mode" (which needs no hello before it) and stops after "leave DAW mode". Character set, safe rate and persistence: open | F |
| U10 | Does the device answer a Universal Device Inquiry, and with what | D1 |
| U11 | Does anything acknowledge a host message; what happens on exit or unplug; does state survive a power cycle | D |
| U12 | Fader resolution (are all 128 values reached), jitter at rest, behaviour at the ends | C3 |
| U13 | Bluetooth MIDI: same messages, same port model, added latency. Partly settled: it is a sequencer port, and keys arrive; see [BLUETOOTH.md](BLUETOOTH.md) | optional |
| U14 | Does sending feedback at full rate drop input events | E8 |

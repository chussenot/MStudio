---
title: "Investigation"
description: "The steps to check every fact about the device on the device itself."
---

# Hardware investigation

To run when the Keypad Pro is connected to the Linux machine. **None of it
has been run.** Each step names the unknown (PROTOCOL.md §4) it settles.

Before starting: read the manual (REFERENCES.md). Have `alsa-utils` and
`usbutils` installed. Close every other MIDI program.

Save everything under `docs/hardware/reloop-keypad-pro/captures/`, one file
per step, named by the step (`C1-pads.txt`). Captures are evidence: commit
them.

`tools/keypad/capture.sh <step> "<what you are about to do>"` wraps
`aseqdump` and writes such a file with a header. Stop it with Ctrl-C.

## A. USB identification (U2)

```sh
sudo dmesg --follow            # in one terminal; then plug the device in
lsusb
lsusb -v -d <vendor>:<product>
```

Record: vendor and product id, manufacturer and product strings, the
interfaces (class 1 subclass 3 is MIDI streaming), endpoint count, whether
it enumerates more than one MIDI function, and what `dmesg` says on plug
and unplug.

## B. MIDI ports (U2, U1)

```sh
aconnect -l        # sequencer clients and ports
amidi -l           # raw MIDI devices (hw:X,Y,Z)
aseqdump -l
```

1. Record every port name and number, in both listings.
2. Check Bitwig's claim: a port named `Keypad Pro MIDI 1`.
3. **B3.** If there are several ports, capture each while touching one pad,
   one fader and one key, to learn what each carries.

## C. Every control, with no handshake sent (U1, U3–U7, U12)

```sh
tools/keypad/capture.sh C1-pads "each pad once, left to right, top row first"
```

Compare each capture with `control/profiles/reloop-keypad-pro.toml`.

**C1. Pads (U3, U4).** One capture each:
- every pad once, in reading order: gives the note of each position;
- one pad struck as softly as possible, ten times, then medium, then hard:
  velocity range;
- one pad held, pressure increased slowly then released: is there
  pressure, is it `A9` (polyphonic) or `D9` (channel), how often, what range;
- two pads held with different pressure: polyphonic or not;
- every pad-mode or bank button on the device, then the pads again (the 64
  notes).

**C2. Strips (U5).** For strip 1 and strip 8: every knob, button and
shifted button once. Then look for anything that changes the strip bank and
repeat.

**C3. Faders (U12).** Fader 1 from bottom to top as slowly as possible:
count the distinct values (128 expected). Then fast. Then leave it alone
for ten seconds: any jitter? Master fader the same.

**C4. Encoders (U6).** Navigation encoder: five clicks clockwise, pause,
five counter-clockwise. **This settles D1.** Strip encoder 1: slow
clockwise, slow counter-clockwise, then a fast spin each way: are the
values always 1 and 127, or larger?

**C5. Keyboard and the rest (U7).** Lowest and highest key; a key soft and
hard; pressure on a held key; pitch and modulation full travel; sustain
pedal if there is one; octave and transpose buttons; every button not yet
pressed, with and without Shift.

Outcome of C: a corrected profile. Fix it, run `cargo test` in `control/`,
commit.

## D. Device identity and the handshake (U10, U11, U1)

The only messages to send in this phase, in this order. Send nothing else.

```sh
amidi -l                                   # find hw:X,Y,Z
amidi -p hw:X,Y,Z -d > captures/D-raw.txt  # raw dump, in one terminal
```

**D1. Universal Device Inquiry** (standard MIDI, harmless by definition):

```sh
amidi -p hw:X,Y,Z -S 'F0 7E 7F 06 01 F7'
```

Record the reply, if any: manufacturer id, family, model, firmware.
Compare the manufacturer bytes with the `26 4A 16` of Bitwig's messages.

**D2. Bitwig's handshake**, exactly as its MIT-licensed script sends it to
this device, one message at a time, watching the dump and the device after
each:

```sh
amidi -p hw:X,Y,Z -S 'F0 00 20 7F 00 F7'      # expect B1 7A 7F back
amidi -p hw:X,Y,Z -S 'F0 26 4A 16 01 01 F7'   # enter DAW mode
```

Then repeat step C's spot checks (one pad, one fader, one encoder, one
button): does anything differ from before the handshake? That answers U1.

**D3.** Unplug and replug: is DAW mode remembered? Bitwig's script never
sends the exit message (`F0 26 4A 16 01 00 F7`); send it once and record
what changes.

Do not send any other SysEx. In particular nothing beginning `F0 26 4A 16`
with a command byte other than `01`, `03`, `04`: the other commands are
unknown and could be firmware or settings writes.

## E. Lights (U8, U14), after D

**E1.** One pad, bright red by Bitwig's table:
`amidi -p hw:X,Y,Z -S '99 20 70'`. Then off: `'99 20 00'`.
**E2.** Walk one colour field at a time: `10 20 30` (red), `04 08 0C`
(green), `01 02 03` (blue), each with and without `40` (bright). Photograph
or note each.
**E3.** All 128 values on one pad, a second apart: how many are distinct?
Compare with Remotify's named list (D4).
**E4.** Hold a pad and send it a colour; release it: does the device
override the light while held?
**E5.** A button light: `'B1 50 7F'` then `'B1 50 00'` (play). Then one
strip button.
**E6.** Without DAW mode (after the exit message, or a replug): do the same
light messages work?
**E7.** Sixteen pads at once, then at 35 ms intervals for ten seconds: any
visible lag or missed update?
**E8.** While E7 runs, sweep a fader and count the values received against
C3. Any loss answers U14.
**E9.** Latency: film a pad press with its light echo if a high-speed
camera is to hand; otherwise note "not perceptible" or "perceptible".

## F. Display (U9), after D

**F1.** One row: `'F0 26 4A 16 04 00 4D 53 74 75 64 69 6F 20 20 20 20 20 20 20 20 20 F7'`
("MStudio" + 9 spaces on row 0).
**F2.** Rows 1, 2, 3. Then row 4: is it ignored?
**F3.** Fewer than 16 bytes; more than 16: what happens?
**F4.** Bytes 0x00–0x1F and 0x7F: any glyphs? (Stay below 0x80: higher is
not valid SysEx data.)
**F5.** Four rows back to back with no delay, then at 35 ms: is anything
dropped?
**F6.** Does the text stay until overwritten, or does the device take the
display back when a control is touched?

## G. Turn the captures into tests

1. Profile corrected and `status = "verified"`.
2. Each capture's distinctive lines become a test vector in
   `control/tests/`: the bytes captured, the event expected.
3. The encoder for lights and display is written **from the captures**,
   with E and F's bytes as its test vectors.
4. PROTOCOL.md: move each settled unknown into the tables, with its
   capture file as the source.

## Checklist

- [ ] Manual read
- [ ] A: USB ids recorded
- [ ] B: ports recorded
- [ ] C1 pads · C2 strips · C3 faders · C4 encoders (D1 settled) · C5 keys
- [ ] Profile corrected, tests pass
- [ ] D1 identity · D2 handshake · D3 persistence
- [ ] E lights · E8 no input loss under feedback
- [ ] F display
- [ ] G: captures committed, profile verified, PROTOCOL.md updated

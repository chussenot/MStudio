---
title: "Captures"
description: "What the Keypad Pro was recorded sending, file by file."
---

# Captures

Raw bytes from the device (`amidi -d`, hex), each file headed by what was
done. Taken with no handshake sent, so they describe the device as it
powers up.

| File | What | Settles |
|---|---|---|
| `C-twelve-controls.txt` | Twelve controls, one at a time, in a known order | Strip *n* is channel *n*+1; the big knob is the endless encoder (CC 16, values 1 and 127 only, no acceleration seen); knobs A and B are physical (CC 17, 18); faders are CC 23; pads are notes 32 (pad 1) to 47 (pad 16) on channel 10 with polyphonic pressure; keys are on channel 1 from note 48; modulation is CC 1 on channel 1; the navigation encoder is CC 100 on channel 2 |
| `C-free-play.txt` | Keys, buttons, knobs and faders, unlabelled | Strip and transport buttons send 127 then 0 |

Still open after these: which navigation-encoder value is clockwise (the
turn's direction was not noted), the pitch wheel (it sent nothing), why
knob B and fader 8 stopped short of 127, pad banks, and everything about
output (lights, display, handshake).

`guided-<time>.json` files come from the debug page of `mstudio`
(`mise run play`, then <http://127.0.0.1:7878>): its guided walk asks for one
control at a time and records what arrived against what the profile expects.

Later steps of [INVESTIGATION.md](../INVESTIGATION.md) can use
`tools/keypad/capture.sh`.

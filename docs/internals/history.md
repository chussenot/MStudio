---
title: How it was built
description: The order in which MStudio grew, what was found on the device at each step, and the decisions that came out of it.
---

# How it was built

MStudio grew in small steps, each tried on a Keypad Pro before the next.
This page keeps the reasons, which the code alone does not show. The
backlog's closed issues (`bd list --status=closed`) hold the detail.

```mermaid
timeline
    title MStudio, by stage
    2026-11-28 : Filament, a piece written as a program
               : A control crate prepared for a device not yet arrived
    2026-12-02 : The device arrives - mstudio plays the engine from it
               : A debug page and a guided walk check every control
               : Modes on the strip banks, lights, the display
               : Bluetooth, and a device wholly described as data
    2026-12-03 : Faster encoders, blinking, a scale on the pads, tempo
               : Pickup, sustain, velocity shapes, choosing the instrument
```

## 1. Music first

*Filament* came first: a five-movement piece, written as a Python
generator because a `.score` has no patterns or sections. Then a control
crate was written for a controller that had not arrived, from other
people's code for it, with every line marked as unverified.

## 2. The device on the desk

When the Keypad Pro arrived, the first program played the engine from it
and printed whatever it did not understand. That is how the device's
layout was learned: one MIDI channel a strip, an endless knob with two
knobs and a fader below it, sixteen pads on two rows.

The **debug page** followed, with a **guided walk** that asks for each
control and saves what it sent: most of the profile's corrections come
from one walk on 2026-12-02.

What the device taught, and what was decided:

| Found on the device | Decided |
|---|---|
| The Scene button steps through four strip banks and announces the new one | Each bank is a mode, so the device's own LED shows the mode |
| The device has four banks for its strips and pads, on other numbers | Every bank decodes to the same control; lights are sent to all four |
| Pads take a colour as a Note On's velocity, and need no handshake | Lights are sent from the start, with no mode change |
| The display shows rows only after an "enter DAW mode" message, and stops after "leave" | The studio takes the display at start and gives it back at stop |
| Over Bluetooth the device is heard, but obeys nothing: four ways in were tried | Bluetooth is for playing, USB for the lit surface ([Bluetooth](../hardware/reloop-keypad-pro/BLUETOOTH.md)) |
| A button keeps the light the host gave it through a press | No light is sent again on release |

The device was then described **wholly as data**: ports, lights, display
and tempo moved from code into the profile, and lights into the mapping.

## 3. Playing better

With the device understood, the work turned to how it plays. Each line
below was an issue, closed only once it was seen to work on the device.

| Feature | Seen on the device |
|---|---|
| An encoder pushed down turns four times faster; SHIFT + push resets it | Steps of 10, 40 pushed, back to 0 |
| Lights blink, slowly or fast, timed by the studio | A soloed bus's button pulses in the mixer |
| The pads play a scale in the design mode | Pads rising from pad 1, roots lit, nine scales named |
| The device's arpeggiator gets the rig's tempo, and TAP sets it | Held keys run slowly at 60; tapping changes the speed |
| A fader takes hold only when it reaches its parameter | No jump; `0.00 go up` while it is far |
| The debug page shows what the device shows | The page's pads and display match the device |
| SUS holds notes | A chord held with the hands off |
| Velocity shapes | Soft and hard hits sound accordingly |
| The navigation knob chooses the instrument | The keys and strips follow it |

Two things were learned the hard way:

- **VEL belongs to the device.** VEL alone switches the device's own
  velocity sensitivity and sends nothing, so the shapes went to SHIFT +
  VEL, which the device latches (127, then 0).
- **The arpeggiator takes over controls.** While it runs, the device
  latches notes on SUS by itself and turns the navigation knob into its
  own velocity, sending what SHIFT + VEL sends. The studio follows the ARP
  button and leaves both to the device.

One bug came from a unit: the design mode's cutoff ran from 20 to 18000 as
if in hertz, where the engine takes octaves, so the filter was wide open
from the first click. Every cutoff of the mapping is now tested to be in
octaves.

## How the work is run

- **One issue at a time**, in [beads](../development.md#the-backlog): code
  and tests, `mise run control`, a commit naming the issue, then a check on
  the device. An issue is closed with what was seen.
- **The device decides.** Notes written before the device arrived are kept
  apart, as design notes, and the profile says where each number came
  from.

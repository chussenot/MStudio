---
title: Playing the Keypad Pro
description: What every control of the Reloop Keypad Pro does in each of MStudio's four modes, as checked on the device.
---

# Playing the Keypad Pro

![The Reloop Keypad Pro's controls](../hardware/reloop-keypad-pro/keypad.svg)

Everything here was tried on a Keypad Pro over USB. It is what the shipped
[mapping](../reference/mapping.md) says; change the mapping and the
controls change.

## The display

The device's display belongs to MStudio while it runs, and is given back
when it stops.

| Row | Shows |
|---|---|
| 1 | The mode: `instrument`, `mixer`, `design` or `performance` |
| 2 | The instrument the keys play |
| 3 | The last thing moved: a parameter, `sustain`, `velocity`, `tempo`, `arp`, `scale` |
| 4 | Its value |

A fader that has not caught up with its parameter shows the parameter's
value and the way to go: `0.00 go up` (see [Faders do not jump](#faders-do-not-jump)).

## In every mode

| Control | Does |
|---|---|
| **Scene** | Steps through the four modes. The device lights the mode's LED, 1 to 4, beside it |
| **SHIFT + Scene held** | The first four pads light, one a mode: instrument, mixer, design, performance. A pad chooses, and the mode stays when Scene is let go; let go with no choice, back to where it was. Scene alone cannot do this: the device steps its bank on every press |
| **Clip Launcher held** | The pads are sixteen slots of sound: the instrument the keys play, and its `instrument.*` and `patch.*` values. An orange pad is empty and keeps the sound as it is; a green one brings its sound back, and the faders then catch up with it. SHIFT + a green pad keeps over it. SHIFT + Stop, lit red, empties every slot. The slots are kept beside the rig, in `rig.snapshots` |
| **Keys** | Play the chosen instrument |
| **Modulation wheel** | Opens the instrument's filter, up to three octaves |
| **Pitch wheel** | Bends a tone each way. *The unit here sends nothing from it: open question* |
| **Master fader** | The master volume, −60 to 0 dB |
| **SUS** | Holds notes: play, let go, they sound until SUS is pressed again. The display says `sustain on`, `off` |
| **SHIFT + VEL** | Steps the velocity shape: `soft` (soft hits louder), `hard` (it takes a hard hit), `fixed` (all at 100), `linear` |
| **VEL** | The device's own switch: everything at full velocity, or as played |
| **TAP** | Tap a few times in time: the tempo shows on the display and the device's arpeggiator follows it |
| **PERFORM** | Tapped: back to the instrument mode. Held: the mixer, until it is let go, then back to the mode before |
| **ARP** | The device's own arpeggiator. While it runs, MStudio leaves SUS and the navigation knob to the device |

## Instrument mode (LED 1)

| Control | Does |
|---|---|
| Navigation knob | Chooses the instrument the keys play, among the rig's 23. Row 2 names it; the strips follow it |
| Pads | Strike the drum machine: kick, snare, snare wires, clap, hat, open hat, shaker, tom. Each pad has the colour of its drum and brightens while held. The bottom row repeats the top one |
| Faders 1 to 5 | The instrument's volume, filter cutoff, filter envelope, hall send, echo send |
| Big knobs 1 to 6 | Pitch, resonance, attack, decay, sustain, release |

## Mixer mode (LED 2)

Strips 1 to 6 are the rig's six buses: orchestra, electronic, percussion,
drums, bass, keys. Strips 7 and 8 have no bus.

| Control | Does |
|---|---|
| Fader | The bus's volume |
| Big knob | The bus's pan |
| Small knobs | The bus's hall and echo sends |
| **SOLO** | Hears this bus alone; its button pulses while it is on |
| **SHIFT + SOLO** | Mutes the bus |
| Pads | Dark: this mode gives them nothing to do |

## Design mode (LED 3)

| Control | Does |
|---|---|
| Pads | Play the instrument in a scale, rising from pad 1. Pads are violet, the root notes blue |
| Navigation knob | Chooses the scale: chromatic, major, minor, pentatonic, minor pentatonic, dorian, mixolydian, major blues, minor blues |
| SHIFT + navigation knob | Chooses the root note, C to B |
| White buttons 1 to 3 | Choose the page of the big knobs: tone, envelopes, LFOs. The current page's button is white, the others blue; the display's first row names it (`design`, `design.env`, `design.lfo`) |
| Big knobs 1 to 8 | The page's eight parameters (below) |
| Faders | *Macros: not wired to the engine yet* |

| Page | Big knobs 1 to 8 |
|---|---|
| 1, tone | Filter cutoff (−4 to +4 octaves), resonance, filter envelope, drive, sub oscillator, noise, pulse width, glide |
| 2, envelopes | Attack, decay, sustain, release; then the filter envelope's attack, decay, sustain, release |
| 3, LFOs | LFO 1 rate, to pitch, to cutoff, to level; the same for LFO 2 |

Every value is an offset from what the rig's instrument was written with.
A sampled instrument takes envelope changes from its next note; a synth
hears them at once. Coming back to the design mode starts on page 1.

## Performance mode (LED 4)

| Control | Does |
|---|---|
| Pads | Strike the drums, as in the instrument mode |
| Faders | The buses' volumes |
| SHIFT + SOLO | Mutes a bus |
| Big knobs | *Macros: not wired yet* |

## Gestures that work everywhere

### Faders do not jump

A fader or a small knob takes hold of its parameter only when it reaches
the parameter's value. Until then it moves nothing, and the display shows
the value and the way to go. After a change of mode, every fader has to
catch up again, since it now moves something else.

### Faster, finer, back to the start

- **Turn a big knob while pushing it down:** four times faster.
- **Turn a big knob with SHIFT held:** four times finer.
- **Move a fader or a small knob with SHIFT held:** it moves its parameter
  from where it is, a quarter as far as the control moves: no jump, no
  catching up. Let go of SHIFT and it has to catch up again.
- **SHIFT + push a big knob:** its parameter goes back to where it started.

### Lights you can trust

- A lit button is one that does something; buttons with no job stay dark.
- A strip button's light belongs to the device's bank, so MStudio sends it
  to all four; it shows whatever the bank.

## When the device goes away

Pull the cable, or lose the Bluetooth link: MStudio says the device is
gone and waits. Plug it back: it reconnects, relights the pads and retakes
the display by itself, within a second.

## What is not there yet

The [backlog](../development.md#the-backlog) holds the rest: choosing the
mode on the pads, pages of parameters on the strips, saving a sound, an
arpeggiator and a step sequencer of MStudio's own.

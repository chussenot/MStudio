---
title: "Learning a device"
description: "A proposal, not built: a walk that writes the profile of a controller MStudio does not know."
---

# Learning a device: a proposal

**Not built.** This describes a way for MStudio to write the profile of a
controller it does not know, by having someone move its controls. It is
kept so the idea and what was learned on the way are not lost.

## Why

A device is a data file: `control/profiles/<device>.toml` says what each
control sends, where the device is found, and how it takes its lights. The
Keypad Pro's was written by hand, from two other people's code, then
checked against the device. A second controller should not need that.

## What exists

| | Does | Lacks |
|---|---|---|
| The guided walk of the debug page (`studio/src/ui.html`) | Asks for one control at a time, records what arrives, compares it with the profile, saves the findings as JSON | It draws the Keypad Pro and walks that drawing. It checks a profile; it does not write one |
| `captures/guided-*.json` | What each control sent, with counts and the range of values | Nothing reads it back |

## The idea

A walk that needs no drawing and no profile, and ends in a profile.

1. **Say what the device has.** Counts: pads (rows × columns), faders, knobs, endless knobs, buttons. Nothing
   else is needed to ask the questions.
2. **Wait on one control at a time**, in a stated order: "pad, row 1,
   column 3", "fader 5". Take what arrives next.
3. **Tell the kind from the values**, not from what the person said:

   | Seen | It is |
   |---|---|
   | Note On, then Note Off or velocity 0 | a note (a pad, a key) |
   | A controller at 127 then 0 | a button |
   | A controller sweeping many values | absolute (a fader, a knob with ends) |
   | A controller sending only 1 and 127, or small values either side of 64 | relative (an endless knob), and which convention |

   The Keypad Pro's big knobs were first taken for absolute knobs here;
   only their values (1 and 127, nothing else) showed what they were.
4. **Find the rule, not the list.** Eight faders on controller 23 of
   channels 2 to 9 are one group that steps along the channel; sixteen
   pads on notes 32 to 47 are one that steps along the number. A walk that
   has the whole row can say which, and fall back to one group a control
   when there is no rule.
5. **Write the profile**, every group with a `source` that says "learned
   on \<date\>, from \<capture file\>", and `status = "unverified"`.

## Rules for the walk

- **The first control moved fixes the port.** Messages from another port
  are then ignored. The profile's `inputs` comes from it.
- **A message already taken is ignored**, so a bouncing pad or a hand
  resting on a fader does not fill the next place.
- **The person can go back.** MStudio's walk already has "redo this one".
- **Banks are walked last**, and a bank is recognised as the same controls
  on other numbers: the Keypad's are 8 controllers, or 16 notes, further.

## What it cannot learn

| | Why | Then |
|---|---|---|
| Lights and the display | Nothing the device sends says how to light it | From the maker, another program's definition, or trial: `[lights]` and `[display]` stay hand-written |
| Which port takes lights | The same | `outputs` is left empty until someone has seen a light |
| Shifted layers and modes | The walk only hears what is pressed | Ask for them by name ("hold SHIFT and…"), as the Keypad's walk does |
| A control that sends nothing | The Keypad's pitch wheel, on the unit here | Skipped, and said so in the file |

## Before starting

- The drawing in the page is the Keypad Pro's, in JavaScript. A learned
  device needs either no drawing (a list of what to move next) or a
  drawing made from the profile; the second is the larger piece of work.
- A second controller to try it on. Without one, the only test is
  relearning the Keypad Pro and comparing with the profile that exists,
  which is a fair test of steps 3 and 4.

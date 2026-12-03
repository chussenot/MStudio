---
title: The device profile
description: The file that says what a controller sends, where it is found, and how it is lit and written to.
---

# The device profile

A profile describes one controller as data: which message each physical
control sends, the names of its MIDI ports, how its lights are set, how
its display is written. The Keypad Pro's is
`control/profiles/reloop-keypad-pro.toml`. No code names the device: a
second controller is a second profile.

It is read by `Profile::from_toml` (`control/src/profile.rs`), which refuses
a file that is malformed, ambiguous or out of MIDI's range, so that a typo
fails at start and never as a dead control on stage.

## `[device]`

| Key | Meaning |
|---|---|
| `name` | The device's name. A mapping names it too, and must match |
| `status` | `unverified` or `verified`: whether every line has been checked on a device |
| `inputs` | Parts of the names of the MIDI ports to listen on, any case. The first port that holds one is taken |
| `outputs` | The same, for the port that takes lights and the display. Leave out a transport the device ignores the host on |

```toml
[device]
name = "Reloop Keypad Pro"
status = "unverified"
inputs = ["Keypad Pro", "KEYPAD MIDI Bluetooth"]  # heard over USB and Bluetooth
outputs = ["Keypad Pro"]                          # lit over USB only
```

## `[[control]]`: a group of like controls

| Key | Default | Meaning |
|---|---|---|
| `name` | | The group's name, used by mappings: `pad`, `fader`, `shift` |
| `encoding` | | How a value travels (below) |
| `channel` | | 1 to 16 |
| `number` | | The first control's note or controller number |
| `count` | 1 | How many controls |
| `along` | `number` | What steps from one control to the next: `number`, or `channel` (one mixer strip a channel) |
| `banks`, `bank_step` | 1 | How many banks the device has for the group, and how far apart their numbers are. Every bank decodes to the same control |
| `up`, `down` | | `relative_step` only: the value of a step each way |
| `latching` | `false` | The device latches the button itself: 127 on one press, 0 on the next. Both are a press |
| `source` | | Where the numbers came from and what is in doubt. Never read by code |

| `encoding` | The value is |
|---|---|
| `note` | A note: Note On is a press with its velocity, Note Off a release, polyphonic pressure a squeeze |
| `button` | A controller: 127 while held, 0 when let go |
| `absolute` | A controller that is the position, 0 to 127: a fader, a knob with ends |
| `relative_twos_complement` | Steps: 1 to 63 one way, 127 down to 65 the other |
| `relative_signed_bit` | Steps: bit 6 is the direction, the rest the count |
| `relative_binary_offset` | Steps around 64: above is one way, below the other |
| `relative_step` | One value a step each way, given by `up` and `down` |

```toml
[[control]]
name = "fader"
encoding = "absolute"
channel = 2          # strip 1 on channel 2, strip 8 on channel 9
number = 23
count = 8
along = "channel"
banks = 4            # the device's four strip banks
bank_step = 8        # controllers 23, 31, 39, 47
```

A profile is refused when two controls would share a message, a group
runs past channel 16 or number 127, `up` and `down` are missing, equal or
given to another encoding, or `banks` is above 1 with no `bank_step`.

## `[lights]`

How a control's light is set. A control that is a note takes a Note On to
its own note, the velocity being a colour; a button takes its own
controller at 127 or 0. Banked controls are lit in every bank.

| Key | Meaning |
|---|---|
| `playing`, `selected`, `pending`, `muted`, `design`, `focus` | The colour byte of each meaning a mapping can ask for |
| `tints` | Colours with no meaning, to tell like things apart: the drums of a kit. Gone round in order |
| `bright` | Added to a colour to make it bright |

On the Keypad Pro a colour byte is two bits each of red, green and blue,
and bit 6 makes it bright.

## `[display]`

| Key | Meaning |
|---|---|
| `rows`, `columns` | Its size |
| `frame` | The SysEx a row starts with, up to the row's number: a row is `frame`, the row, `columns` ASCII characters, `F7` |
| `interval_ms` | The least time between two rows: the pace the device takes them at |
| `enter`, `leave` | The messages that hand the display to the host and give it back. The Keypad Pro shows rows only after `enter` |

## `[tempo]`

For a device that keeps time itself (an arpeggiator): the message is
`frame`, the tempo on two seven-bit bytes, high first, `00`, `F7`, held to
`min`..`max`.

## What a profile does not hold

What a control *does*: that is the [mapping](mapping.md). The keys and the
wheels are not in the Keypad Pro's profile; the studio plays them as they
come.

---
title: The mapping
description: The file that says what each control does in each mode, how it lights up, and how faders take hold.
---

# The mapping

A mapping binds a profile's controls to things to do, mode by mode. The
Keypad Pro's is `control/mappings/reloop-keypad-pro.default.toml`. It is
read by `Mapper::from_toml` (`control/src/mapping.rs`) against its profile;
every name is resolved there, so a typo is an error at start.

## The top of the file

| Key | Meaning |
|---|---|
| `device` | The profile's `name` |
| `start_mode` | The mode at start |
| `shift` | The control group held to reach a second job (its first control). Held, it also makes a `nudge` step four times finer, and a `set` control move its parameter by a quarter of its own move, from where it is |
| `takeover` | `pickup`: a fader takes hold only when it reaches its parameter. `jump` (default): it sets it at once |
| `hold_ms` | A press shorter than this, in milliseconds, is a tap; longer, a hold (400) |
| `[[global]]` | Bindings that hold in every mode, unless a mode binds the same control |
| `[[mode]]` | A mode: a `name`, an optional `base`, and its `[[mode.bind]]` bindings. 1 to 255 modes |

A mode with `base = "<mode>"` starts from that mode's bindings and replaces
the ones it binds itself: this is how the design mode's three pages share
the pads, the knobs and the faders, and bind only their own encoders and
page buttons. A base cannot have a base of its own.

## A binding

```toml
[[mode.bind]]
control = "encoder"         # a group of the profile
index = 0                   # one control of it; without it, the whole group
action = "nudge"
target = "instrument.pitch" # a parameter, an action or a mode
min = -1200.0
max = 1200.0
step = 10.0
default = 0.0
fast_while = "encoder_push" # held: steps four times larger
reset_on = "encoder_push"   # pressed with shift: back to default
```

| Key | Meaning |
|---|---|
| `control`, `index` | Which control. Without `index` every control of the group is bound, and `{n}` in `target` becomes its place from 1: `bus.{n}.gain` |
| `action` | What it does (below) |
| `target` | The parameter, action or mode |
| `slot` | `trigger`: the first slot; `play`: the first step. The control's place is added |
| `min`, `max`, `default` | The parameter's range and start. A name bound twice must have one range |
| `step` | `nudge`: the value of one step; `(max - min) / 127` without it |
| `reversed` | `set` and `nudge` work the other way round |
| `fast_while`, `fast` | `nudge`: a control at the same place in its group that, held, makes steps `fast` times larger (4) |
| `reset_on` | `nudge`: a control at the same place that, pressed with `shift`, puts the parameter back to its default |
| `light` | The control's light in this mode: `playing`, `selected`, `pending`, `muted`, `design`, `focus`, or `tint` (a colour of its own a control). No light, no light: a lit button is one that does something |
| `pressed` | The light while the control is held; the same, brighter, without it |
| `motion` | `steady`, `pulse` (a slow blink) or `blink` (a fast one) |
| `on` | `press` (default), `tap` or `hold`. A button may have a tap and a hold side by side; only `toggle`, `invoke` and `mode` can be on either. A tap fires on release; a held `mode` opens on press and closes on release, back to the mode before; any other hold fires on release |

| `action` | For | Makes |
|---|---|---|
| `trigger` | notes, buttons | `Trigger`, `Pressure`, `Release` of a slot: the application decides what a slot is (the studio: a drum) |
| `play` | notes, buttons | `Play`, `Stop` of a step: the studio plays steps as notes of a scale |
| `set` | absolute controls | `SetParam` with the position mapped onto the range, or `Approach` while picking up |
| `nudge` | relative controls | `SetParam`, a step a click, held at the ends |
| `toggle` | notes, buttons | `SetParam` flipping between `min` and `max`; its light is on while it is at `max` |
| `invoke` | notes, buttons | `Invoke` of a named action |
| `mode` | notes, buttons | `Mode`: the mapping switches to another mode |

## Picking up

With `takeover = "pickup"`, a fader or knob with ends takes hold of its
parameter when it comes within two steps of the value, or crosses it, and
keeps hold while nothing else moves the parameter. Until then the mapper
says which side it stands on (`Approach`), and the studio shows the value
and the way to go. A mode change, which gives the fader another
parameter, ends its hold.

## The shipped mapping

`start_mode = "instrument"`, `shift = "shift"`, `takeover = "pickup"`.
The device's Scene button steps through its strip banks, and each bank is
bound to a mode: instrument, mixer, design, performance.
[Playing the Keypad Pro](../guides/playing.md) describes them as a player
sees them.

Two more modes, `sequencer` and `generative`, are written but on no bank:
nothing in the studio answers them yet.

## Names the studio understands

The mapping only names things; the studio gives them a meaning. Names it
has nothing for are listed once on the terminal and shown grey on the
debug page.

| Name | Reaches |
|---|---|
| `instrument.<p>`, `patch.<p>` | The instrument the keys play. `<p>`: `gain`, `cutoff` (octaves), `pitch` (cents), `pan`, `res`, `attack`, `decay`, `sustain`, `release`, `fenv`, `fattack`, `fdecay`, `fsustain`, `frelease`, `drive`, `sub`, `noise`, `pw`, `glide`, `lfo1.rate`, `lfo1.pitch`, `lfo1.cutoff`, `lfo1.amp`, the same for `lfo2`, or `send.<aux>` |
| `bus.<n>.<p>` | The rig's n-th bus: `gain`, `pan`, `send.<aux>`, and `mute`, `solo` |
| `master.gain` | The master |
| `keys.instrument` | Which instrument the keys play |
| `scale.type`, `scale.root` | The scale the `play` pads use |
| `velocity.shape` (action) | Steps the velocity shape |
| `transport.tap` (action) | Tap tempo |

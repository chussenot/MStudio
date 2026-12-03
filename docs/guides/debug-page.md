---
title: The debug page
description: The web page mstudio serves while it plays, what it shows, and the guided walk that checks a device against its profile.
---

# The debug page

While `mstudio` runs it serves a page on <http://127.0.0.1:7878> (another
port with `--ui <port>`). It is for whoever builds or checks the
instrument: it shows what the program receives, decides and sends.

## What it shows

| Part | Shows |
|---|---|
| Header | The device, its port, the instrument, the sample rate, the mode, the strip bank, a warning if the sound goes out over Bluetooth, and a meter of the engine's output |
| The device's display | The four rows MStudio wrote to the device |
| The drawing | Every control of the Keypad Pro. A control lights up as it moves, faders and knobs follow their position, pads take the colour the device was sent, lit buttons are lit, a pulsing solo pulses |
| Live | Each message: its bytes, the control it is, the command the mapping made of it, and what the engine got |
| Parameters | Every parameter of the mapping with its value; grey when the engine has nothing for it yet |
| Sent by the device, not in the profile | Messages no control of the profile explains: where new controls are found |
| Findings of the walk | One row a control, after a guided walk |

The page is told about lights and display rows as they change, and gets
the current state when it opens: reload it at any time.

## The guided walk

Two buttons start a walk through the controls:

- **one strip, pads, the rest**: strip 1, the pads, and everything outside
  the strips;
- **everything**: all of it, a kind of control at a time across the
  strips.

The page asks for one control (it pulses red on the drawing, with what to
do: press it, turn it fully, slide it), listens, and moves on after a
second and a half of silence. Each step gets a verdict:

| Verdict | Means |
|---|---|
| `as profile` | The control sent what the profile says |
| `differs` | It sent something else |
| `new` | The profile does not know this control; what it sent is recorded |
| `nothing` | Nothing arrived |

At the end the findings are saved to
`docs/hardware/reloop-keypad-pro/captures/guided-<time>.json`.

## For scripts

| Route | Gives |
|---|---|
| `GET /state` | What was loaded: device, ports, rig, instruments, buses, modes, parameters, control groups (JSON) |
| `GET /events` | Everything as it happens (server-sent events) |
| `GET /log` | The last 2000 events, one JSON object a line |
| `POST /guide` | Body `"<control id>\n<text>"`: points at a control on the page with a message |
| `POST /result` | A walk's findings, saved as above |

A request from another site's page (an `Origin` header other than the
page's own) is refused, as is a body over 1 MiB.

!!! warning "One person, one machine"
    The server is a few lines of standard-library HTTP with a thread per
    connection, listening on 127.0.0.1 only. It is a debugging tool.

---
title: "Bluetooth"
description: "The Keypad Pro over Bluetooth on Linux: pairing, playing, and why it takes no lights there."
---

# The Keypad Pro over Bluetooth

How the device behaves as a Bluetooth MIDI controller on Linux, how to
connect it, and how `mstudio` plays from it. Everything here was done on
one machine on 2026-12-02 (BlueZ 5.85, PipeWire, kernel 7.0); what was
only tried once, or not at all, is said so.

## Summary

| Question | Answer | How it is known |
|---|---|---|
| Does the device speak Bluetooth MIDI? | Yes: Bluetooth LE, advertising the standard MIDI service (`03b80e5a-ede8-4b33-a751-6ce34ec4c700`). | Seen in a scan |
| Its name | `KEYPAD MIDI` | Seen |
| Does it need pairing? | It connects without, but it was paired before any data was seen: treat pairing as needed. | See [Open questions](#open-questions) |
| How does Linux show it? | As an ALSA sequencer port, `KEYPAD MIDI Bluetooth`, made by `bluetoothd`. PipeWire shows the same device as `bluez_midi.<address>`. | Seen (`aconnect -l`, `pw-link -io`) |
| Is there a raw MIDI device node? | No. `/dev/snd/midiC*` exists for USB only. | Seen |
| Do its messages reach `mstudio`? | Yes: keys played over Bluetooth arrived (note on and off, channel 7). | Seen once |
| Same messages as over USB? | For the keys, yes. Pads, strips, buttons: not compared. | Partly |
| Lights and display over Bluetooth | **Do not work.** Pad colours and a button light sent to the Bluetooth port changed nothing, and the host's hello got no answer (over USB it gets a state dump). | Seen; see [Host to device](#host-to-device) |
| Latency | Not measured. | Open |

## Why the studio changed

`mstudio` first read ALSA's raw MIDI device node. That node is created by
the USB audio driver and does not exist for a Bluetooth device, which
BlueZ exposes to the ALSA **sequencer** only.

The studio now reads and writes through `midir`, whose Linux backend is
the sequencer. USB and Bluetooth are then two ports of the same kind, and
the rest of the path (profile, mapping, engine, feedback) is unchanged:

```text
 USB        ──► snd-usb-audio ──► sequencer port "Keypad Pro MIDI 1"      ─┐
                                                                           ├─► midir ─► mstudio
 Bluetooth  ──► bluetoothd    ──► sequencer port "KEYPAD MIDI Bluetooth"  ─┘
```

`mstudio` appears in the sequencer as two clients of its own, `mstudio in`
and `mstudio out`, subscribed to the device's port.

## Connecting the device

Once per machine. Put the Keypad in Bluetooth pairing (its Bluetooth
button; the label under it reads BLUETOOTH PAIRING), then:

```sh
bluetoothctl
```

```text
agent NoInputNoOutput
default-agent
scan on
```

Wait for a line naming `KEYPAD MIDI`, and use the address it gives:

```text
scan off
pair <address>
trust <address>
connect <address>
```

`Pairing successful` and `Connection successful` are the two lines to
look for. `trust` lets the device reconnect by itself later.

Check that the port is there:

```sh
aconnect -l | grep -A1 'KEYPAD MIDI'
```

```text
client 128: 'KEYPAD MIDI' [type=user,pid=…]
    0 'KEYPAD MIDI Bluetooth'
```

On later days, switching the Keypad to Bluetooth should be enough; if the
port is missing, `bluetoothctl connect <address>`.

## Playing

```sh
mise run play                        # the first port named like the Keypad: USB when it is plugged in
mise run play -- --port bluetooth    # the Bluetooth one
```

`--port` takes any part of a port's name, in any case. A name that
matches nothing prints the ports there are:

```text
no MIDI port named like `nope`: … There is: Midi Through:Midi Through Port-0 14:0,
Keypad Pro:Keypad Pro MIDI 1 24:0, KEYPAD MIDI:KEYPAD MIDI Bluetooth 128:0
```

When the Keypad is on USB and Bluetooth at once, both ports exist and the
default is USB, because it is listed first.

## When it does not work

| What you see | Why | What to do |
|---|---|---|
| `pair` fails; the journal says `No agent available for request type 2` | The device asks for a confirmation and no pairing agent is registered. | `agent NoInputNoOutput` and `default-agent` before `pair`, in the same `bluetoothctl` session. |
| `Connected: yes` but nothing arrives | The device was connected without being paired, or the link dropped and came back. | Pair it. Then restart `mstudio`. |
| `mstudio` runs, the page says live, no control lights up | The Bluetooth link dropped (`Connection timeout` was seen once). `bluetoothd` makes a new sequencer port when it returns, and `mstudio` is still subscribed to the old one. | `bluetoothctl connect <address>`, then restart `mstudio`. |
| `no MIDI port named like …` | The device is not connected, or its name differs. | Read the list the message prints; pass a part of the right name to `--port`. |

`journalctl -u bluetooth --since "-5 min"` shows what `bluetoothd` made of
a pairing or a connection.

## Host to device

Over USB the device obeys the host: it answers the hello
(`F0 00 20 7F 00 F7`) with its state, and takes pad colours and button
lights. Over Bluetooth, on 2026-12-02, none of that was seen:

| Sent to `KEYPAD MIDI Bluetooth` | Result |
|---|---|
| The hello | No answer in four seconds |
| Enter DAW mode, then pad 1 red, pad 2 green, Play lit | No light changed |
| The same lights from `mstudio` at start | Pads stayed as they were |

A light sent to the USB port while the device was in Bluetooth mode
changed nothing either, and nothing arrived from the USB port in that
mode: the device seems to use one transport at a time.

What is not known is where the messages stop. The device's MIDI
characteristic (`7772e5db-3868-4112-a1a9-f2669d106bf3`) is flagged
`write-without-response`, so it can be written to; `bluetoothd` reports no
error when the sequencer port is written; and the device may simply not
act on what it receives over Bluetooth. Writing to the characteristic
directly, around `bluetoothd`'s MIDI plugin, is refused (`Operation Not
Authorized`) while the plugin holds it.

### Through a second Bluetooth MIDI stack

To tell `bluetoothd` from the device, `bluetoothd` was restarted without
its MIDI plugin (`bluetoothd -P midi`), which leaves the device to
PipeWire's own Bluetooth MIDI node (`bluez_midi.<address>`). PipeWire then
held the characteristic for writing and for notifications
(`WriteAcquired` and `NotifyAcquired` true), and a message from the device
reached the studio that way. The same hello, DAW mode and lights, sent
three times through that node: no answer, no light.

Two unrelated host implementations, the same result. The likeliest
reading is that **the device does not act on MIDI it receives over
Bluetooth**; this is not proved. The manual describes Bluetooth for a
tablet's DAW and the lit, Bitwig-driven surface for USB, which fits.

One observation points the other way and is unexplained: while the node's
output and input were both linked to `Midi Through` (a loop, by mistake),
the notes and the controller sent came back 12 to 16 times. Something
returned them: the device, or PipeWire.

### Written straight to the device

With the plugin off and nothing else holding the service, BlueZ accepts
writes over D-Bus (`GattCharacteristic1.WriteValue`). With the plugin on
it refuses them all (`Operation Not Authorized`): the plugin claims the
whole service.

| Written | To | Result |
|---|---|---|
| Pad 3 blue, in Bluetooth MIDI framing (`80 80 99 22 4F`) | The MIDI characteristic, as a command | Accepted by BlueZ; no light |
| The hello, framed (`80 80 F0 00 20 7F 00 80 F7`) | The MIDI characteristic | No notification in six seconds |
| Pad 1 red, raw (`99 20 70`) | The serial-style characteristic `49535343-4c8a-…` | Acknowledged by the device; no light |
| Pad 2 green, framed; Play lit, raw; the hello, raw | The same | Acknowledged; no light, no notification |

Its companion `49535343-8841-…` reads `00 0A` before and after.

That is every way in from Linux: `bluetoothd`'s plugin, PipeWire's node,
a direct write to the MIDI characteristic, and the serial-style
characteristic. None lights anything.

The device was on three AA batteries with its switch on Battery, as the
manual prescribes for Bluetooth, throughout.

**Bluetooth is for playing, USB for the lit surface.**

## Known limits

- **No lights and no display over Bluetooth** (above).

- **Reconnection is by polling.** `mstudio` reads the port list once a
  second (four times a second while the device is away), and subscribes
  again when the device's port returns. A link that drops and returns
  within a second under the same port number would not be noticed.
- **Not through PipeWire's bridge.** With the device routed to `mstudio`
  over PipeWire's `Midi-Bridge` (the setup above), midir's ALSA input
  thread panics on the first message (`get_time().unwrap()` in midir
  0.11.2: the bridge's events carry no real-time stamp) and the studio
  exits. With `bluetoothd`'s own MIDI plugin, the default, this does not
  happen.
- **A long message is dropped.** Messages reach the studio through a
  queue of 64-byte chunks; the device's SysEx (none is used yet) would not
  fit.
- **Linux only so far.** midir also runs on macOS and Windows; neither was
  tried.

## Open questions

| | Question |
|---|---|
| B1 | Is pairing required for data, or only a connection? The first, unpaired connection carried nothing in two 15-second listens, but nobody is known to have been playing then. |
| B2 | Does the device act on anything it receives over Bluetooth? Two Linux stacks say no. A phone's Bluetooth MIDI app sending a note on channel 10 would confirm it from outside Linux. |
| B8 | What are the two extra characteristics for (`49535343-8841-43f4-a8d4-ecbe34729bb3`, read and notify; `49535343-4c8a-39b3-2f49-511cff073b7e`, write)? They look like Microchip/ISSC's transparent UART. MIDI written to the second is acknowledged and does nothing. |
| B7 | Do the pads, strips and buttons send over Bluetooth, or only the keys? Only a key has been seen arriving. |
| B3 | Does the device send over USB and Bluetooth at once when both are connected? During the Bluetooth test nothing arrived over USB, in a single 15-second listen. |
| B4 | Latency and jitter against USB. Bluetooth LE MIDI batches messages by connection interval, so a difference is expected. |
| B5 | Does the link hold over a session? One `Connection timeout` was seen within minutes of pairing. |
| B6 | Is the device powered over Bluetooth by a battery, or does it need USB power? It stayed plugged in throughout. |

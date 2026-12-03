---
title: "References"
description: "The sources the device notes rest on, and the dependency decisions."
---

# References

## Controller implementations

| Source | Commit | Licence | What it gave | Limits |
|---|---|---|---|---|
| [bitwig/bitwig-extensions](https://github.com/bitwig/bitwig-extensions), `src/main/java/com/bitwig/extensions/controllers/reloop/` | `35a3bc3` | MIT | The only source for the handshake, pad colours, button lights and display. Input numbers for every control. | Written against Bitwig's hardware API; its `Keypad Pro.pdf` help file is not in the repository. Author is "Bitwig", presumably with Reloop's documentation, which would make it close to authoritative. That is an assumption. |
| [remotifyio/controller-templates](https://github.com/remotifyio/controller-templates), `reloop_keypad_pro.json` (and `… (All Scenes).json`) | `ab48e6b` | None stated in the repository | An independent reading of the input side; the 2×8 pad layout; a list of colour velocities. | No licence: read for facts, nothing copied. A hand-made template for an Ableton script generator; unnamed buttons ("Button 111"); LED fields on some controls only. |

Files read in full from Bitwig: `MidiProcessor`, `HwElements`,
`ChannelControls`, `RgbButton`, `ReloopRgb`, `StepEncoder`, `Assignment`,
`KeypadProExtensionDefinition`, `display/ScreenBuffer`, `display/StringUtil`,
`display/ScreenMode`. Read in part: `DrumPadLayer`,
`KeypadProControllerExtension`, `SessionLayer`, `DeviceSelectionLayer`,
`LedButton`, `display/Screen`, `display/ScreenManager`. Not read:
`KeypadScale`, `BitwigControl`, `GlobalStates` beyond its two flags,
`display/ScreenParameterBinding`.

## Product information

Retailer and press listings, used only for the capability table in
README.md and marked [A] there. They conflict on the number of rotary
controls.

- [Thomann](https://thomannmusic.com/reloop_keypad_pro.htm), [Sweetwater](https://www.sweetwater.com/store/detail/KeypadPro), [Gear4music](https://gear4music.com/Recording-and-Computers/Reloop-Keypad-Pro/6YY1), [Sonovente](https://www.sonovente.com/en-gb/reloop-keypad-pro-p103041.html), [Bax](https://www.bax-shop.co.uk/midi-keyboards/reloop-keypad-pro-usb-midi-keyboard), [Digitec](https://www.digitec.ch/en/s1/product/reloop-keypad-pro-controller-midi-controllers-54008175), [Equipboard](https://equipboard.com/items/reloop-keypad-pro-25-key-midi-controller)
- [MusicRadar, NAMM 2025](https://www.musicradar.com/music-tech/namm-2025-reloops-keypad-pro-is-a-portable-wireless-midi-controller-thatll-play-nice-with-bitwig-studio), [DJ Mag](https://djmag.com/tech/reloop-announces-new-affordable-midi-controller-keypad-pro), [KVR](https://www.kvraudio.com/product/keypad-pro-by-reloop)
- [RDJKEYPADPRO User Guide (PDF, Henley Audio)](https://henleyaudio.co.uk/wwwroot/Media/downloads/products/RDJKEYPADPRO/RDJKEYPADPRO_User%20Guide.pdf): **found, not read.** Read it before the investigation: it may settle U4, U5 and U7 outright, and may document a MIDI implementation chart.

## Sonomorph

`chussenot/sonomorph` @ `4406271`: `src/advanced/{render,mixer,stream,qoa}.rs`,
`src/chip8/mixer.rs`, `src/device.rs`, `engine/advanced/studio.c`,
`docs/advanced.md`, `tests/no_alloc.rs`.

## Rust crates

Versions and dates from crates.io on 2026-11-28.

| Crate | Latest | Licence | Verdict | Why |
|---|---|---|---|---|
| [`midir`](https://github.com/Boddlnagg/midir) | 0.11.2 (2026-11-25), actively released | MIT | **Adopted in `studio/`** (2026-12-02), not behind a feature: it is how the device is reached over USB and Bluetooth ([BLUETOOTH.md](BLUETOOTH.md)). What follows was written before. | The standard choice: ALSA sequencer on Linux, port enumeration, SysEx in and out, virtual ports on Linux. Not added now because it links ALSA (`libasound2-dev`), which CI and this environment lack, and with no device there is nothing to test it against. To verify when adopting, from its source rather than from memory: that the ALSA callback runs on midir's own thread; whether large SysEx arrives whole or in chunks; that it has no hot-plug notification (the application polls the port list); `ignore` flags for SysEx and timing; the optional JACK backend. |
| [`wmidi`](https://github.com/RustAudio/wmidi) | 4.0.11 (2026-04-19) | MIT | **Not needed.** | Typed, `no_std`, zero-allocation parsing, including polyphonic pressure and borrowed SysEx: a good crate. But the surface needs eight message kinds, which is 60 lines in `control/src/midi.rs` with channels counted the way the documents count them. Revisit if MStudio starts *producing* MIDI for other gear. |
| [`midly`](https://github.com/negamartin/midly) | 0.5.3 (2023-01-01), stable, quiet | Unlicense | **Not now.** | Standard MIDI Files. No use in a control surface. It is the right crate the day MStudio imports or exports a `.mid` (Sonomorph's chip8 engine already exports one). |
| [`midi-msg`](https://github.com/AlexCharlton/midi-msg) | 0.9.0 | MIT | Not needed. | Broader than wmidi (typed universal SysEx). Same argument. |
| `rtrb` | — | MIT / Apache-2.0 | **Candidate at step 5.** | A wait-free bounded SPSC ring for the control → audio queue. Not evaluated in depth; `std::sync::mpsc::sync_channel` serves the MIDI → control side today. |
| `serde` + `toml` | 1.x, 0.8 | MIT / Apache-2.0 | **Adopted.** | The profile and the mapping are data; these read them. |

Selection principles applied: nothing is added before something uses it;
a dependency that needs a system library waits until its absence blocks
work; licences are permissive throughout.

## Patterns worth copying

- **Bitwig's script**: the host drives all animation; one display row per
  tick; a light is resent after its pad is released. Reflected in
  `feedback::Differ` (bounded flush) and in PROTOCOL.md.
- **Sonomorph's `Output`**: commands over a channel, drained with
  `try_recv` in the callback; an allocation-counting test. The model for
  the control → audio hand-off.
- **Data-driven device descriptions** (Remotify's templates, Mixxx's
  controller mappings, Ardour's generic MIDI maps): the device as a file.
  Only Remotify's was read here; the others are named as prior art, not as
  sources.

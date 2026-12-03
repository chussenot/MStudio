//! A device, as data: which message each physical control sends.
//!
//! A profile is a TOML file (`profiles/*.toml`). It lists groups of
//! controls; the profile turns a [`Message`] into a [`ControlEvent`] with
//! one table lookup, and can do the reverse for the mock.
//!
//! A profile also says where the device is found (the names of its MIDI
//! ports, to listen and to write), and how it takes its lights and its
//! display, so that a second device is a second file and no new code.

use std::collections::HashMap;

use serde::Deserialize;

use crate::event::{ControlEvent, ControlId};
use crate::feedback::{FeedbackOp, Meaning};
use crate::midi::Message;

/// How far a profile's facts have been checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Read from other people's code or mappings; never seen on a wire.
    Unverified,
    /// Captured from the device itself.
    Verified,
}

/// How a control's value travels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Encoding {
    /// A note: Note On is a press (with velocity), Note Off or Note On at
    /// velocity 0 a release, polyphonic pressure a squeeze.
    Note,
    /// A controller that is 127 while held and 0 when let go.
    Button,
    /// A controller that is the position, 0 to 127.
    Absolute,
    /// A controller that is a signed step count: 1 to 63 clockwise, 127
    /// down to 65 counter-clockwise (two's complement in seven bits).
    RelativeTwosComplement,
    /// A controller that is a step count with its direction in bit 6: 1 to
    /// 63 clockwise, 65 to 127 counter-clockwise by 1 to 63.
    RelativeSignedBit,
    /// A controller that is a step count around 64: 65 and up clockwise,
    /// 63 and down counter-clockwise.
    RelativeBinaryOffset,
    /// A controller that is one of two values, one per direction: `up` is
    /// a clockwise step, `down` a counter-clockwise one.
    RelativeStep,
}

/// What steps from one control of a group to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Along {
    /// The note or controller number goes up by one.
    #[default]
    Number,
    /// The channel goes up by one: a mixer strip per channel.
    Channel,
}

/// One group of like controls, as the file writes it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub name: String,
    pub encoding: Encoding,
    /// 1 to 16.
    pub channel: u8,
    /// The first control's note or controller number.
    pub number: u8,
    #[serde(default = "one")]
    pub count: u8,
    #[serde(default)]
    pub along: Along,
    /// How many banks the device has for this group: the same physical
    /// controls, sending other numbers after a bank button. Every bank
    /// decodes to the same control, so a mapping holds in all of them.
    #[serde(default = "one")]
    pub banks: u8,
    /// What a bank adds to the number; needed when `banks` is above 1.
    #[serde(default)]
    pub bank_step: u8,
    /// `relative_step` only: the two values.
    pub up: Option<u8>,
    pub down: Option<u8>,
    /// A button the device latches itself: it sends 127 on one press and 0
    /// on the next. Both are then a press, and there is no release.
    #[serde(default)]
    pub latching: bool,
    /// Where this came from, and what is still in doubt. Not read by code.
    #[serde(default)]
    pub source: String,
}

fn one() -> u8 {
    1
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Device {
    pub name: String,
    pub status: Status,
    /// Parts of the names of the MIDI ports to listen on, in any case: the
    /// first port that holds one is the device.
    #[serde(default)]
    pub inputs: Vec<String>,
    /// As `inputs`, for the port that takes lights and the display. A
    /// transport the device ignores the host on is left out.
    #[serde(default)]
    pub outputs: Vec<String>,
}

/// How the device shows a light. A control that is a note takes a Note On
/// to its own note, the velocity being a colour of this table; a button
/// takes its own controller, at 127 or 0.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lights {
    /// Added to a colour to make it bright.
    pub bright: u8,
    pub playing: u8,
    pub selected: u8,
    pub pending: u8,
    pub muted: u8,
    pub design: u8,
    pub focus: u8,
    /// What [`Meaning::Tint`] goes round.
    pub tints: Vec<u8>,
}

/// The device's text display: a row is one SysEx, `frame`, the row's
/// number, `columns` characters, and the closing `F7`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Display {
    pub rows: u8,
    pub columns: u8,
    /// From the opening `F0` to the byte before the row's number.
    pub frame: Vec<u8>,
    /// The least time between two rows, in milliseconds: the pace the
    /// device takes them at.
    pub interval_ms: u16,
    /// The message that hands the display to the host, for a device that
    /// keeps it otherwise; empty for one that needs none.
    #[serde(default)]
    pub enter: Vec<u8>,
    /// The message that gives the display back, sent when the host stops.
    #[serde(default)]
    pub leave: Vec<u8>,
}

/// How the device is told the host's tempo, for one that has a clock of
/// its own to set (an arpeggiator): one SysEx, `frame`, the tempo in beats
/// a minute on two seven-bit bytes (the high one first), a zero and the
/// closing `F7`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tempo {
    /// From the opening `F0` to the byte before the tempo.
    pub frame: Vec<u8>,
    /// The least and the most the device takes, in beats a minute.
    pub min: u16,
    pub max: u16,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    device: Device,
    lights: Option<Lights>,
    display: Option<Display>,
    tempo: Option<Tempo>,
    #[serde(rename = "control")]
    groups: Vec<Group>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Note,
    Controller,
}

/// A device's input, ready to decode.
#[derive(Debug, Clone)]
pub struct Profile {
    pub device: Device,
    /// `None` for a device with no lights the host can set.
    pub lights: Option<Lights>,
    pub display: Option<Display>,
    pub tempo: Option<Tempo>,
    groups: Vec<Group>,
    table: HashMap<(Kind, u8, u8), ControlId>,
}

/// Why a profile was refused.
#[derive(Debug)]
pub enum ProfileError {
    Toml(toml::de::Error),
    /// A group that cannot be: the message says which and why.
    Group(String),
}

impl std::fmt::Display for ProfileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProfileError::Toml(e) => write!(f, "{e}"),
            ProfileError::Group(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for ProfileError {}

impl Profile {
    /// Reads a profile, and refuses one whose controls overlap or fall off
    /// the ends of MIDI: two controls on one message would make every
    /// capture ambiguous.
    pub fn from_toml(text: &str) -> Result<Self, ProfileError> {
        let file: File = toml::from_str(text).map_err(ProfileError::Toml)?;
        let mut table = HashMap::new();
        let bad =
            |g: &Group, why: &str| ProfileError::Group(format!("control `{}`: {why}", g.name));
        if file.groups.len() > 255 {
            return Err(ProfileError::Group("more than 255 control groups".into()));
        }
        for (gi, g) in file.groups.iter().enumerate() {
            if file.groups[..gi].iter().any(|other| other.name == g.name) {
                return Err(bad(g, "named twice"));
            }
            if g.count == 0 {
                return Err(bad(g, "count is 0"));
            }
            if (g.encoding == Encoding::RelativeStep) != (g.up.is_some() && g.down.is_some()) {
                return Err(bad(
                    g,
                    "`up` and `down` go with relative_step, and only with it",
                ));
            }
            if g.up.is_some() && g.up == g.down {
                return Err(bad(g, "`up` and `down` are the same value"));
            }
            let kind = if g.encoding == Encoding::Note {
                Kind::Note
            } else {
                Kind::Controller
            };
            if g.banks == 0 || (g.banks > 1 && g.bank_step == 0) {
                return Err(bad(g, "`banks` above 1 needs a `bank_step`, and 0 is none"));
            }
            for (bank, index) in (0..g.banks).flat_map(|bank| (0..g.count).map(move |i| (bank, i)))
            {
                let first = u16::from(g.number) + u16::from(bank) * u16::from(g.bank_step);
                let (channel, number) = match g.along {
                    Along::Number => (u16::from(g.channel), first + u16::from(index)),
                    Along::Channel => (u16::from(g.channel) + u16::from(index), first),
                };
                if !(1..=16).contains(&channel) || number > 127 {
                    return Err(bad(g, "runs past channel 16 or number 127"));
                }
                let key = (kind, channel as u8, number as u8);
                let id = ControlId {
                    group: gi as u8,
                    index,
                };
                if let Some(taken) = table.insert(key, id) {
                    return Err(bad(
                        g,
                        &format!(
                            "shares a message with `{}`",
                            file.groups[usize::from(taken.group)].name
                        ),
                    ));
                }
            }
        }
        let seven_bits = |bytes: &[u8]| bytes.iter().all(|&b| b < 0x80);
        if let Some(l) = &file.lights {
            let colours = [l.playing, l.selected, l.pending, l.muted, l.design, l.focus];
            if l.tints.is_empty() || !seven_bits(&colours) || !seven_bits(&l.tints) {
                return Err(ProfileError::Group(
                    "lights: `tints` is empty, or a colour is above 127".into(),
                ));
            }
        }
        if let Some(d) = &file.display {
            if d.frame.first() != Some(&0xF0) || !seven_bits(&d.frame[1..]) || d.rows > 0x7F {
                return Err(ProfileError::Group(
                    "display: `frame` is a SysEx start, F0 then data bytes".into(),
                ));
            }
        }
        if let Some(t) = &file.tempo {
            let framed = t.frame.first() == Some(&0xF0) && seven_bits(&t.frame[1..]);
            if !framed || t.min > t.max || t.max >= 1 << 14 {
                return Err(ProfileError::Group(
                    "tempo: `frame` is a SysEx start, and `min` to `max` fits fourteen bits".into(),
                ));
            }
        }
        Ok(Profile {
            tempo: file.tempo,
            device: file.device,
            lights: file.lights,
            display: file.display,
            groups: file.groups,
            table,
        })
    }

    /// Hands `send` each message that shows `op`: a colour for a control
    /// that is a note, on or off for a button, a row of the display for a
    /// line; nothing for what the device cannot show. A control with banks
    /// is lit in all of them, since the host is not told which one the
    /// device is on.
    ///
    /// A line is cut or padded to the display's columns, and anything but
    /// printable ASCII becomes a space. A device has a rate it takes lines
    /// at (Bitwig's script sends the Keypad Pro one row every 35 ms): pace
    /// them.
    ///
    /// shortcut: lights are steady (a pulse or a blink is the host's to
    /// time, on a tick this crate does not have yet).
    pub fn show(&self, op: &FeedbackOp, mut send: impl FnMut(&[u8])) {
        let (control, light) = match op {
            FeedbackOp::Light { control, light } => (control, light),
            FeedbackOp::Line { row, text } => {
                let Some(d) = self.display.as_ref().filter(|d| *row < d.rows) else {
                    return;
                };
                let mut frame = d.frame.clone();
                frame.push(*row);
                let mut cells = text.chars();
                frame.extend((0..d.columns).map(|_| match cells.next() {
                    Some(c) if c.is_ascii_graphic() => c as u8,
                    _ => b' ',
                }));
                frame.push(0xF7);
                return send(&frame);
            }
        };
        let g = self.group_of(*control);
        let lit = light.meaning != Meaning::Off;
        let (status, value) = match (g.encoding, &self.lights) {
            (Encoding::Note, Some(l)) => {
                let colour = match light.meaning {
                    Meaning::Off => 0,
                    Meaning::Playing => l.playing,
                    Meaning::Selected => l.selected,
                    Meaning::Pending => l.pending,
                    Meaning::Muted => l.muted,
                    Meaning::Design => l.design,
                    Meaning::Focus => l.focus,
                    Meaning::Tint(n) => l.tints[usize::from(n) % l.tints.len()],
                };
                (
                    0x90,
                    colour | if lit && light.bright { l.bright } else { 0 },
                )
            }
            (Encoding::Button, Some(_)) => (0xB0, if lit { 127 } else { 0 }),
            _ => return,
        };
        let (channel, number) = match g.along {
            Along::Channel => (g.channel + control.index, g.number),
            Along::Number => (g.channel, g.number + control.index),
        };
        for bank in 0..g.banks {
            send(&[status | (channel - 1), number + bank * g.bank_step, value]);
        }
    }

    /// The message that tells the device a tempo, held to what it takes;
    /// `None` for a device that is not told.
    pub fn tempo_message(&self, beats_a_minute: f32) -> Option<Vec<u8>> {
        let t = self.tempo.as_ref()?;
        let bpm = beats_a_minute
            .round()
            .clamp(f32::from(t.min), f32::from(t.max)) as u16;
        let mut message = t.frame.clone();
        message.extend([(bpm >> 7) as u8, (bpm & 0x7F) as u8, 0, 0xF7]);
        Some(message)
    }

    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    /// A control by its group's name and its place in the group.
    pub fn control(&self, group: &str, index: u8) -> Option<ControlId> {
        let gi = self.groups.iter().position(|g| g.name == group)?;
        (index < self.groups[gi].count).then_some(ControlId {
            group: gi as u8,
            index,
        })
    }

    pub fn group_of(&self, control: ControlId) -> &Group {
        &self.groups[usize::from(control.group)]
    }

    /// The event a message is, or `None` for a message no control of this
    /// profile sends (a keyboard key, a clock tick, an unknown controller).
    /// No allocation.
    pub fn decode(&self, message: &Message<'_>) -> Option<ControlEvent> {
        match *message {
            Message::NoteOn {
                channel,
                note,
                velocity,
            } => {
                let control = *self.table.get(&(Kind::Note, channel, note))?;
                Some(if velocity == 0 {
                    ControlEvent::Released { control }
                } else {
                    ControlEvent::Pressed { control, velocity }
                })
            }
            Message::NoteOff { channel, note, .. } => {
                let control = *self.table.get(&(Kind::Note, channel, note))?;
                Some(ControlEvent::Released { control })
            }
            Message::PolyPressure {
                channel,
                note,
                pressure,
            } => {
                let control = *self.table.get(&(Kind::Note, channel, note))?;
                Some(ControlEvent::Pressure {
                    control,
                    value: pressure,
                })
            }
            Message::ControlChange {
                channel,
                controller,
                value,
            } => {
                let control = *self.table.get(&(Kind::Controller, channel, controller))?;
                let group = self.group_of(control);
                match group.encoding {
                    Encoding::Button if value == 0 && !group.latching => {
                        Some(ControlEvent::Released { control })
                    }
                    Encoding::Button => Some(ControlEvent::Pressed {
                        control,
                        velocity: 127,
                    }),
                    Encoding::Absolute => Some(ControlEvent::Absolute { control, value }),
                    Encoding::RelativeTwosComplement => {
                        // 64 is the one value with no direction; ignore it.
                        let delta = if value < 64 {
                            value as i8
                        } else {
                            (i16::from(value) - 128) as i8
                        };
                        (value != 0 && value != 64)
                            .then_some(ControlEvent::Relative { control, delta })
                    }
                    Encoding::RelativeSignedBit => {
                        let steps = (value & 0x3F) as i8;
                        let delta = if value & 0x40 == 0 { steps } else { -steps };
                        (steps != 0).then_some(ControlEvent::Relative { control, delta })
                    }
                    Encoding::RelativeBinaryOffset => {
                        let delta = (i16::from(value.min(127)) - 64) as i8;
                        (delta != 0).then_some(ControlEvent::Relative { control, delta })
                    }
                    Encoding::RelativeStep if Some(value) == group.up => {
                        Some(ControlEvent::Relative { control, delta: 1 })
                    }
                    Encoding::RelativeStep if Some(value) == group.down => {
                        Some(ControlEvent::Relative { control, delta: -1 })
                    }
                    Encoding::RelativeStep | Encoding::Note => None,
                }
            }
            _ => None,
        }
    }

    /// The bytes a device following this profile would send for an event:
    /// `decode`'s inverse, for the mock. `None` for an event the control's
    /// encoding cannot carry.
    pub fn encode(&self, event: &ControlEvent) -> Option<[u8; 3]> {
        let control = event.control();
        let g = self.groups.get(usize::from(control.group))?;
        if control.index >= g.count {
            return None;
        }
        let (channel, number) = match g.along {
            Along::Number => (g.channel, g.number + control.index),
            Along::Channel => (g.channel + control.index, g.number),
        };
        let ch = channel - 1;
        Some(match (g.encoding, *event) {
            (Encoding::Note, ControlEvent::Pressed { velocity, .. }) => {
                [0x90 | ch, number, velocity.clamp(1, 127)]
            }
            (Encoding::Note, ControlEvent::Released { .. }) => [0x80 | ch, number, 0],
            (Encoding::Note, ControlEvent::Pressure { value, .. }) => {
                [0xA0 | ch, number, value.min(127)]
            }
            (Encoding::Button, ControlEvent::Pressed { .. }) => [0xB0 | ch, number, 127],
            (Encoding::Button, ControlEvent::Released { .. }) => [0xB0 | ch, number, 0],
            (Encoding::Absolute, ControlEvent::Absolute { value, .. }) => {
                [0xB0 | ch, number, value.min(127)]
            }
            (Encoding::RelativeTwosComplement, ControlEvent::Relative { delta, .. })
                if delta != 0 =>
            {
                [0xB0 | ch, number, (delta.clamp(-63, 63) as u8) & 0x7F]
            }
            (Encoding::RelativeSignedBit, ControlEvent::Relative { delta, .. }) if delta != 0 => {
                let steps = delta.unsigned_abs().min(63);
                [0xB0 | ch, number, steps | if delta < 0 { 0x40 } else { 0 }]
            }
            (Encoding::RelativeBinaryOffset, ControlEvent::Relative { delta, .. })
                if delta != 0 =>
            {
                [
                    0xB0 | ch,
                    number,
                    (64 + i16::from(delta.clamp(-63, 63))) as u8,
                ]
            }
            (Encoding::RelativeStep, ControlEvent::Relative { delta, .. }) if delta != 0 => {
                [0xB0 | ch, number, if delta > 0 { g.up? } else { g.down? }]
            }
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOY: &str = r#"
        [device]
        name = "Toy"
        status = "unverified"

        [[control]]
        name = "pad"
        encoding = "note"
        channel = 10
        number = 32
        count = 4

        [[control]]
        name = "fader"
        encoding = "absolute"
        channel = 2
        number = 23
        count = 3
        along = "channel"

        [[control]]
        name = "turn"
        encoding = "relative_twos_complement"
        channel = 2
        number = 16

        [[control]]
        name = "signed"
        encoding = "relative_signed_bit"
        channel = 3
        number = 16

        [[control]]
        name = "offset"
        encoding = "relative_binary_offset"
        channel = 3
        number = 17

        [[control]]
        name = "nav"
        encoding = "relative_step"
        channel = 2
        number = 100
        up = 1
        down = 127

        [[control]]
        name = "shift"
        encoding = "button"
        channel = 2
        number = 120
    "#;

    fn toy() -> Profile {
        Profile::from_toml(TOY).unwrap()
    }

    fn decode(p: &Profile, bytes: &[u8]) -> Option<ControlEvent> {
        p.decode(&Message::parse(bytes).unwrap())
    }

    /// The two conventions the Keypad Pro does not use; no device here
    /// has confirmed them.
    #[test]
    fn the_other_relative_conventions_count_steps_each_way() {
        let p = toy();
        let step = |group: &str, value| match decode(
            &p,
            &[0xB2, p.group_of(p.control(group, 0).unwrap()).number, value],
        ) {
            Some(ControlEvent::Relative { delta, .. }) => Some(delta),
            None => None,
            other => panic!("not a turn: {other:?}"),
        };
        // Signed bit: bit 6 says counter-clockwise, the rest counts.
        assert_eq!(
            [
                step("signed", 1),
                step("signed", 3),
                step("signed", 0x41),
                step("signed", 0x45)
            ],
            [Some(1), Some(3), Some(-1), Some(-5)]
        );
        assert_eq!([step("signed", 0), step("signed", 0x40)], [None, None]);
        // Binary offset: 64 is rest.
        assert_eq!(
            [
                step("offset", 65),
                step("offset", 70),
                step("offset", 63),
                step("offset", 60)
            ],
            [Some(1), Some(6), Some(-1), Some(-4)]
        );
        assert_eq!(step("offset", 64), None);
        // And back, for the mock.
        for group in ["signed", "offset"] {
            for delta in [-63_i8, -2, 1, 63] {
                let control = p.control(group, 0).unwrap();
                let bytes = p
                    .encode(&ControlEvent::Relative { control, delta })
                    .unwrap();
                assert_eq!(
                    decode(&p, &bytes),
                    Some(ControlEvent::Relative { control, delta })
                );
            }
        }
    }

    #[test]
    fn pads_press_squeeze_and_release() {
        let p = toy();
        let pad2 = p.control("pad", 2).unwrap();
        assert_eq!(
            decode(&p, &[0x99, 34, 90]),
            Some(ControlEvent::Pressed {
                control: pad2,
                velocity: 90
            })
        );
        assert_eq!(
            decode(&p, &[0xA9, 34, 50]),
            Some(ControlEvent::Pressure {
                control: pad2,
                value: 50
            })
        );
        assert_eq!(
            decode(&p, &[0x89, 34, 0]),
            Some(ControlEvent::Released { control: pad2 })
        );
        // Note On at velocity 0 is a release too.
        assert_eq!(
            decode(&p, &[0x99, 34, 0]),
            Some(ControlEvent::Released { control: pad2 })
        );
        // The same note on another channel is not a pad.
        assert_eq!(decode(&p, &[0x90, 34, 90]), None);
        assert_eq!(decode(&p, &[0x99, 36, 90]), None);
    }

    #[test]
    fn a_group_can_run_along_channels() {
        let p = toy();
        assert_eq!(
            decode(&p, &[0xB1, 23, 0]),
            Some(ControlEvent::Absolute {
                control: p.control("fader", 0).unwrap(),
                value: 0
            })
        );
        assert_eq!(
            decode(&p, &[0xB3, 23, 127]),
            Some(ControlEvent::Absolute {
                control: p.control("fader", 2).unwrap(),
                value: 127
            })
        );
        assert_eq!(decode(&p, &[0xB4, 23, 127]), None);
    }

    #[test]
    fn relative_encoders_have_a_direction_and_a_size() {
        let p = toy();
        let turn = p.control("turn", 0).unwrap();
        for (value, delta) in [(1, 1), (5, 5), (63, 63), (127, -1), (123, -5), (65, -63)] {
            assert_eq!(
                decode(&p, &[0xB1, 16, value]),
                Some(ControlEvent::Relative {
                    control: turn,
                    delta
                }),
                "value {value}"
            );
        }
        assert_eq!(decode(&p, &[0xB1, 16, 0]), None);
        assert_eq!(decode(&p, &[0xB1, 16, 64]), None);
        let nav = p.control("nav", 0).unwrap();
        assert_eq!(
            decode(&p, &[0xB1, 100, 1]),
            Some(ControlEvent::Relative {
                control: nav,
                delta: 1
            })
        );
        assert_eq!(
            decode(&p, &[0xB1, 100, 127]),
            Some(ControlEvent::Relative {
                control: nav,
                delta: -1
            })
        );
        assert_eq!(decode(&p, &[0xB1, 100, 50]), None);
    }

    #[test]
    fn buttons_are_held_or_not() {
        let p = toy();
        let shift = p.control("shift", 0).unwrap();
        assert_eq!(
            decode(&p, &[0xB1, 120, 127]),
            Some(ControlEvent::Pressed {
                control: shift,
                velocity: 127
            })
        );
        assert_eq!(
            decode(&p, &[0xB1, 120, 0]),
            Some(ControlEvent::Released { control: shift })
        );
    }

    #[test]
    fn encode_is_the_inverse_of_decode() {
        let p = toy();
        let events = [
            ControlEvent::Pressed {
                control: p.control("pad", 3).unwrap(),
                velocity: 77,
            },
            ControlEvent::Pressure {
                control: p.control("pad", 3).unwrap(),
                value: 12,
            },
            ControlEvent::Released {
                control: p.control("pad", 3).unwrap(),
            },
            ControlEvent::Absolute {
                control: p.control("fader", 1).unwrap(),
                value: 99,
            },
            ControlEvent::Relative {
                control: p.control("turn", 0).unwrap(),
                delta: -7,
            },
            ControlEvent::Relative {
                control: p.control("nav", 0).unwrap(),
                delta: 1,
            },
            ControlEvent::Released {
                control: p.control("shift", 0).unwrap(),
            },
        ];
        for event in events {
            let bytes = p.encode(&event).unwrap();
            assert_eq!(decode(&p, &bytes), Some(event));
        }
        // A fader cannot be "pressed".
        assert_eq!(
            p.encode(&ControlEvent::Pressed {
                control: p.control("fader", 0).unwrap(),
                velocity: 1
            }),
            None
        );
    }

    #[test]
    fn a_profile_that_cannot_be_is_refused() {
        let with = |extra: &str| {
            Profile::from_toml(&format!("{TOY}\n{extra}"))
                .unwrap_err()
                .to_string()
        };
        let group = |body: &str| format!("[[control]]\nname = \"x\"\n{body}");
        assert!(
            with(&group("encoding = \"note\"\nchannel = 10\nnumber = 35"))
                .contains("shares a message with `pad`")
        );
        assert!(with(&group(
            "encoding = \"absolute\"\nchannel = 15\nnumber = 1\ncount = 3\nalong = \"channel\""
        ))
        .contains("past channel 16"));
        assert!(with(&group(
            "encoding = \"absolute\"\nchannel = 1\nnumber = 1\nup = 1\ndown = 2"
        ))
        .contains("relative_step"));
        assert!(with(&group(
            "encoding = \"relative_step\"\nchannel = 1\nnumber = 1"
        ))
        .contains("relative_step"));
        assert!(with(&group(
            "encoding = \"button\"\nchannel = 1\nnumber = 1\ncolour = 3"
        ))
        .contains("unknown field"));
        assert!(with(
            "[[control]]\nname = \"pad\"\nencoding = \"button\"\nchannel = 1\nnumber = 1"
        )
        .contains("named twice"));
    }
}

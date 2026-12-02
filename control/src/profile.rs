//! A device, as data: which message each physical control sends.
//!
//! A profile is a TOML file (`profiles/*.toml`). It lists groups of
//! controls; the profile turns a [`Message`] into a [`ControlEvent`] with
//! one table lookup, and can do the reverse for the mock.
//!
//! A profile describes input only. What a device accepts (lights, a
//! display, a mode handshake) is not data yet: see `feedback`.

use std::collections::HashMap;

use serde::Deserialize;

use crate::event::{ControlEvent, ControlId};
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
    /// A substring of the MIDI port's name, to find the device by.
    #[serde(default)]
    pub port_hint: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    device: Device,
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
        Ok(Profile {
            device: file.device,
            groups: file.groups,
            table,
        })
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
                    Encoding::Button if value == 0 => Some(ControlEvent::Released { control }),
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

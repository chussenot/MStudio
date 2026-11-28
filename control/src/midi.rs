//! The few MIDI messages a control surface sends, read from bytes without
//! allocating. Channels are 1 to 16, as a musician and `aseqdump` count
//! them; the wire's 0 to 15 stops here.

/// One message, borrowed from the bytes it was read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message<'a> {
    NoteOn {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    NoteOff {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    /// Polyphonic aftertouch: pressure on one held note.
    PolyPressure {
        channel: u8,
        note: u8,
        pressure: u8,
    },
    ControlChange {
        channel: u8,
        controller: u8,
        value: u8,
    },
    /// Aftertouch for the whole channel.
    ChannelPressure {
        channel: u8,
        pressure: u8,
    },
    /// -8192 to 8191, 0 at rest.
    PitchBend {
        channel: u8,
        value: i16,
    },
    ProgramChange {
        channel: u8,
        program: u8,
    },
    /// The payload between `F0` and `F7`, both excluded.
    SysEx(&'a [u8]),
    /// Real-time and common messages (clock, start, stop, ...): the status.
    System(u8),
}

/// Why bytes were not a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseError {
    Empty,
    /// The first byte is data: running status is not supported, because
    /// ALSA's sequencer and midir both deliver whole messages.
    NoStatus(u8),
    Truncated,
    /// A data byte with its top bit set.
    BadData(u8),
    /// `F0` without a closing `F7`.
    UnterminatedSysEx,
}

impl<'a> Message<'a> {
    /// Reads one whole message. A Note On with velocity 0 is returned as
    /// such: whether it means "off" is the profile's business.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, ParseError> {
        let (&status, data) = bytes.split_first().ok_or(ParseError::Empty)?;
        if status < 0x80 {
            return Err(ParseError::NoStatus(status));
        }
        if status == 0xF0 {
            let end = data
                .iter()
                .position(|&b| b == 0xF7)
                .ok_or(ParseError::UnterminatedSysEx)?;
            let payload = &data[..end];
            if let Some(&bad) = payload.iter().find(|&&b| b >= 0x80) {
                return Err(ParseError::BadData(bad));
            }
            return Ok(Message::SysEx(payload));
        }
        if status > 0xF0 {
            return Ok(Message::System(status));
        }
        let channel = (status & 0x0F) + 1;
        let need = if matches!(status & 0xF0, 0xC0 | 0xD0) {
            1
        } else {
            2
        };
        if data.len() < need {
            return Err(ParseError::Truncated);
        }
        if let Some(&bad) = data[..need].iter().find(|&&b| b >= 0x80) {
            return Err(ParseError::BadData(bad));
        }
        let a = data[0];
        let b = if need == 2 { data[1] } else { 0 };
        Ok(match status & 0xF0 {
            0x80 => Message::NoteOff {
                channel,
                note: a,
                velocity: b,
            },
            0x90 => Message::NoteOn {
                channel,
                note: a,
                velocity: b,
            },
            0xA0 => Message::PolyPressure {
                channel,
                note: a,
                pressure: b,
            },
            0xB0 => Message::ControlChange {
                channel,
                controller: a,
                value: b,
            },
            0xC0 => Message::ProgramChange {
                channel,
                program: a,
            },
            0xD0 => Message::ChannelPressure {
                channel,
                pressure: a,
            },
            _ => Message::PitchBend {
                channel,
                value: ((i16::from(b) << 7) | i16::from(a)) - 8192,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_messages_count_channels_from_one() {
        assert_eq!(
            Message::parse(&[0x99, 32, 100]),
            Ok(Message::NoteOn {
                channel: 10,
                note: 32,
                velocity: 100
            })
        );
        assert_eq!(
            Message::parse(&[0x89, 32, 0]),
            Ok(Message::NoteOff {
                channel: 10,
                note: 32,
                velocity: 0
            })
        );
        assert_eq!(
            Message::parse(&[0xA9, 32, 64]),
            Ok(Message::PolyPressure {
                channel: 10,
                note: 32,
                pressure: 64
            })
        );
        assert_eq!(
            Message::parse(&[0xB1, 23, 127]),
            Ok(Message::ControlChange {
                channel: 2,
                controller: 23,
                value: 127
            })
        );
        assert_eq!(
            Message::parse(&[0xD0, 9]),
            Ok(Message::ChannelPressure {
                channel: 1,
                pressure: 9
            })
        );
    }

    #[test]
    fn pitch_bend_is_signed_around_rest() {
        assert_eq!(
            Message::parse(&[0xE0, 0, 64]),
            Ok(Message::PitchBend {
                channel: 1,
                value: 0
            })
        );
        assert_eq!(
            Message::parse(&[0xE0, 0, 0]),
            Ok(Message::PitchBend {
                channel: 1,
                value: -8192
            })
        );
        assert_eq!(
            Message::parse(&[0xE0, 127, 127]),
            Ok(Message::PitchBend {
                channel: 1,
                value: 8191
            })
        );
    }

    #[test]
    fn sysex_is_its_payload() {
        assert_eq!(
            Message::parse(&[0xF0, 0x7E, 0x7F, 0x06, 0x01, 0xF7]),
            Ok(Message::SysEx(&[0x7E, 0x7F, 0x06, 0x01]))
        );
        assert_eq!(
            Message::parse(&[0xF0, 0x7E]),
            Err(ParseError::UnterminatedSysEx)
        );
        assert_eq!(
            Message::parse(&[0xF0, 0x90, 0xF7]),
            Err(ParseError::BadData(0x90))
        );
    }

    #[test]
    fn bad_bytes_are_errors_not_panics() {
        assert_eq!(Message::parse(&[]), Err(ParseError::Empty));
        assert_eq!(Message::parse(&[0x40, 1]), Err(ParseError::NoStatus(0x40)));
        assert_eq!(Message::parse(&[0x90, 60]), Err(ParseError::Truncated));
        assert_eq!(
            Message::parse(&[0x90, 60, 200]),
            Err(ParseError::BadData(200))
        );
        assert_eq!(Message::parse(&[0xF8]), Ok(Message::System(0xF8)));
    }
}

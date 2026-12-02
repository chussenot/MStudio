//! The Reloop Keypad Pro's output: feedback ops as the bytes the device
//! takes. The one part of a device that is code and not a data file.
//!
//! The messages are Bitwig's (`docs/hardware/reloop-keypad-pro/PROTOCOL.md`
//! §3). Pad colours and a button light were sent to the device on
//! 2026-12-02 and seen to work: red, green and white bright, the blue of
//! `Selected` dim and bright. The other colours are untried.

use crate::feedback::{FeedbackOp, Light, Meaning};
use crate::profile::{Along, Encoding, Profile};

/// Puts the device in what Bitwig's script calls DAW mode. Sent before the
/// lights; whether they work without it is not known.
pub const ENTER_DAW_MODE: [u8; 7] = [0xF0, 0x26, 0x4A, 0x16, 0x01, 0x01, 0xF7];

/// What [`Meaning::Tint`] goes round: red, orange, yellow, green, the
/// blue of `Selected`, deep blue, purple, white.
const TINTS: [u8; 8] = [0x30, 0x34, 0x3C, 0x0C, 0x0F, 0x03, 0x33, 0x3F];

/// A pad's colour byte: bit 6 is bright, then two bits each of red, green
/// and blue.
fn colour(light: Light) -> u8 {
    let rgb = match light.meaning {
        Meaning::Off => return 0,
        Meaning::Playing => 0x0C,
        Meaning::Selected => 0x0F,
        Meaning::Pending => 0x34,
        Meaning::Muted => 0x30,
        Meaning::Design => 0x33,
        Meaning::Focus => 0x3F,
        Meaning::Tint(n) => TINTS[usize::from(n) % TINTS.len()],
    };
    rgb | if light.bright { 0x40 } else { 0 }
}

/// The display's rows and columns.
pub const ROWS: u8 = 4;
pub const COLUMNS: usize = 16;

/// Hands `send` each message that shows `op`: a colour for a pad, on or off
/// for a button, nothing for a control with no light, a row of the display
/// for a line. A control with banks is lit in all of them, since the host
/// is not told which one the pads are on.
///
/// A line is cut or padded to [`COLUMNS`] and anything but printable ASCII
/// becomes a space. Bitwig's script sends the device one row every 35 ms
/// and no faster: pace the lines the same way.
///
/// shortcut: lights are steady (a pulse or a blink is the host's to time,
/// on a tick this crate does not have yet).
pub fn encode(profile: &Profile, op: &FeedbackOp, mut send: impl FnMut(&[u8])) {
    let (control, light) = match op {
        FeedbackOp::Light { control, light } => (control, light),
        FeedbackOp::Line { row, text } => {
            let mut frame = [b' '; 6 + COLUMNS + 1];
            frame[..6].copy_from_slice(&[0xF0, 0x26, 0x4A, 0x16, 0x04, *row]);
            for (cell, c) in frame[6..6 + COLUMNS].iter_mut().zip(text.chars()) {
                if c.is_ascii_graphic() {
                    *cell = c as u8;
                }
            }
            frame[6 + COLUMNS] = 0xF7;
            if *row < ROWS {
                send(&frame);
            }
            return;
        }
    };
    let g = profile.group_of(*control);
    let (status, value) = match g.encoding {
        Encoding::Note => (0x90, colour(*light)),
        Encoding::Button if light.meaning == Meaning::Off => (0xB0, 0),
        Encoding::Button => (0xB0, 127),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn sent(profile: &Profile, group: &str, index: u8, light: Light) -> Vec<Vec<u8>> {
        let control = profile.control(group, index).unwrap();
        let mut out = Vec::new();
        encode(profile, &FeedbackOp::Light { control, light }, |bytes| {
            out.push(bytes.to_vec())
        });
        out
    }

    /// The bytes here are the ones the device was seen to obey.
    #[test]
    fn lights_are_the_messages_the_device_took() {
        let text = include_str!("../profiles/reloop-keypad-pro.toml");
        let profile = Profile::from_toml(text).unwrap();
        let muted = Light {
            meaning: Meaning::Muted,
            bright: true,
            ..Light::default()
        };
        // Pad 1, bright red, in each of the four pad banks.
        assert_eq!(
            sent(&profile, "pad", 0, muted),
            [
                [0x99, 32, 0x70],
                [0x99, 48, 0x70],
                [0x99, 64, 0x70],
                [0x99, 80, 0x70]
            ]
        );
        assert_eq!(sent(&profile, "pad", 3, Light::default())[0], [0x99, 35, 0]);
        // Tints go round the palette, dim unless asked bright.
        let tint = |n| Light {
            meaning: Meaning::Tint(n),
            ..Light::default()
        };
        assert_eq!(sent(&profile, "pad", 0, tint(1))[0], [0x99, 32, 0x34]);
        assert_eq!(sent(&profile, "pad", 0, tint(9))[0], [0x99, 32, 0x34]);
        // Play: its own controller, on channel 2.
        assert_eq!(sent(&profile, "play", 0, muted), [[0xB1, 80, 127]]);
        assert_eq!(sent(&profile, "play", 0, Light::default()), [[0xB1, 80, 0]]);
        // Strip 3's solo button, in the first of its banks; a fader has no light.
        assert_eq!(sent(&profile, "strip_solo", 2, muted)[0], [0xB3, 20, 127]);
        assert!(sent(&profile, "fader", 0, muted).is_empty());

        // A row of the display: Bitwig's frame, sixteen cells whatever the text.
        let line = |row, text: &str| {
            let mut out = Vec::new();
            let op = FeedbackOp::Line {
                row,
                text: text.into(),
            };
            encode(&profile, &op, |bytes| out.push(bytes.to_vec()));
            out
        };
        let mut frame = vec![0xF0, 0x26, 0x4A, 0x16, 0x04, 1];
        frame.extend(b"caf  au lait, tr");
        frame.push(0xF7);
        assert_eq!(line(1, "caf\u{e9} au lait, tr\u{e8}s long"), [frame]);
        assert!(line(4, "no such row").is_empty());
    }
}

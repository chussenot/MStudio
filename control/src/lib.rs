//! Hardware control surfaces for MStudio.
//!
//! ```text
//! bytes -> midi::Message -> profile::Profile::decode -> event::ControlEvent
//!       -> mapping::Mapper::handle -> mapping::Command -> (the application)
//! (the application) -> feedback::Surface -> feedback::Differ -> FeedbackOp
//!       -> (a device's encoder, not written yet) -> bytes
//! ```
//!
//! Everything here is pure logic: no device I/O, no audio, no threads. A
//! device is described by a data file ([`profile`]), what its controls do by
//! another ([`mapping`]). The Reloop Keypad Pro's files are in `profiles/`
//! and `mappings/`; nothing about that device is compiled in.
//!
//! What is deliberately missing: a MIDI transport backend, and any encoding
//! of feedback into a device's bytes. Both wait for the hardware
//! (`docs/hardware/reloop-keypad-pro/`).

pub mod event;
pub mod feedback;
pub mod mapping;
pub mod midi;
pub mod mock;
pub mod profile;
pub mod transport;

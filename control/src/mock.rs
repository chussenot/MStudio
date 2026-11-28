//! A controller that is not there: plays a profile's controls as the bytes
//! the profile says they send, and records what it is sent. For developing
//! and testing everything above the wire without the hardware.
//!
//! It proves the code agrees with the profile. It cannot prove the profile
//! agrees with the device.

use crate::event::ControlEvent;
use crate::profile::Profile;
use crate::transport::{MidiOutput, TransportError};

#[derive(Debug, Clone)]
pub struct MockController {
    profile: Profile,
    /// Every message sent to the "device", oldest first.
    pub received: Vec<Vec<u8>>,
    /// False: sends fail as an unplugged device's would.
    pub connected: bool,
}

impl MockController {
    pub fn new(profile: Profile) -> Self {
        MockController {
            profile,
            received: Vec::new(),
            connected: true,
        }
    }

    pub fn profile(&self) -> &Profile {
        &self.profile
    }

    fn bytes(
        &self,
        group: &str,
        index: u8,
        event: impl Fn(crate::event::ControlId) -> ControlEvent,
    ) -> [u8; 3] {
        let control = self
            .profile
            .control(group, index)
            .unwrap_or_else(|| panic!("no control `{group}` {index}"));
        self.profile
            .encode(&event(control))
            .unwrap_or_else(|| panic!("`{group}` cannot do that"))
    }

    pub fn press(&self, group: &str, index: u8, velocity: u8) -> [u8; 3] {
        self.bytes(group, index, |control| ControlEvent::Pressed {
            control,
            velocity,
        })
    }

    pub fn squeeze(&self, group: &str, index: u8, value: u8) -> [u8; 3] {
        self.bytes(group, index, |control| ControlEvent::Pressure {
            control,
            value,
        })
    }

    pub fn release(&self, group: &str, index: u8) -> [u8; 3] {
        self.bytes(group, index, |control| ControlEvent::Released { control })
    }

    /// A fader or a knob with ends, moved to `value`.
    pub fn slide(&self, group: &str, index: u8, value: u8) -> [u8; 3] {
        self.bytes(group, index, |control| ControlEvent::Absolute {
            control,
            value,
        })
    }

    /// An endless encoder, turned `delta` steps (clockwise positive).
    pub fn turn(&self, group: &str, index: u8, delta: i8) -> [u8; 3] {
        self.bytes(group, index, |control| ControlEvent::Relative {
            control,
            delta,
        })
    }
}

impl MidiOutput for MockController {
    fn send(&mut self, bytes: &[u8]) -> Result<(), TransportError> {
        if !self.connected {
            return Err(TransportError::Disconnected);
        }
        self.received.push(bytes.to_vec());
        Ok(())
    }
}

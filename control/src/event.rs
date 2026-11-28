//! What a control surface says, once a device's bytes are behind it.

/// One physical control: a group a profile names (`pad`, `fader`, ...) and
/// its place in the group, from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ControlId {
    /// The group's index in its [`Profile`](crate::profile::Profile).
    pub group: u8,
    pub index: u8,
}

/// A normalized hardware event: no channel, no controller number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlEvent {
    /// A pad or key struck, or a button pushed (velocity 127).
    Pressed {
        control: ControlId,
        velocity: u8,
    },
    /// Pressure on a control already held.
    Pressure {
        control: ControlId,
        value: u8,
    },
    Released {
        control: ControlId,
    },
    /// A fader or a knob with ends: where it is, 0 to 127.
    Absolute {
        control: ControlId,
        value: u8,
    },
    /// An endless encoder: how many steps, clockwise positive.
    Relative {
        control: ControlId,
        delta: i8,
    },
}

impl ControlEvent {
    pub fn control(&self) -> ControlId {
        match *self {
            ControlEvent::Pressed { control, .. }
            | ControlEvent::Pressure { control, .. }
            | ControlEvent::Released { control }
            | ControlEvent::Absolute { control, .. }
            | ControlEvent::Relative { control, .. } => control,
        }
    }
}

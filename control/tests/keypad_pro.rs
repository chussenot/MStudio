//! The shipped Reloop Keypad Pro files, end to end through the mock: the
//! profile and the default mapping load, agree with each other, and carry
//! an event from bytes to a command.
//!
//! These tests hold the code to the files. They say nothing about the
//! device: the profile is unverified until a capture replaces it.

use mstudio_control::event::ControlEvent;
use mstudio_control::mapping::{Command, Mapper};
use mstudio_control::midi::Message;
use mstudio_control::mock::MockController;
use mstudio_control::profile::{Profile, Status};

const PROFILE: &str = include_str!("../profiles/reloop-keypad-pro.toml");
const MAPPING: &str = include_str!("../mappings/reloop-keypad-pro.default.toml");

fn setup() -> (MockController, Mapper) {
    let profile = Profile::from_toml(PROFILE).expect("the profile loads");
    let mapper = Mapper::from_toml(MAPPING, &profile).expect("the mapping fits the profile");
    (MockController::new(profile), mapper)
}

/// Bytes in, command out: the whole input path.
fn play(mock: &MockController, mapper: &mut Mapper, bytes: [u8; 3]) -> Option<Command> {
    let message = Message::parse(&bytes).expect("the mock sends MIDI");
    let event = mock.profile().decode(&message)?;
    mapper.handle(&event)
}

#[test]
fn the_profile_says_it_is_unverified() {
    let (mock, _) = setup();
    assert_eq!(mock.profile().device.status, Status::Unverified);
}

#[test]
fn the_profile_is_what_both_references_give() {
    let (mock, _) = setup();
    let p = mock.profile();
    let decode = |bytes: [u8; 3]| p.decode(&Message::parse(&bytes).unwrap());
    // Pads: notes 32-47 on channel 10.
    assert_eq!(
        decode([0x99, 32, 1]),
        Some(ControlEvent::Pressed {
            control: p.control("pad", 0).unwrap(),
            velocity: 1
        })
    );
    assert_eq!(
        decode([0x99, 47, 127]),
        Some(ControlEvent::Pressed {
            control: p.control("pad", 15).unwrap(),
            velocity: 127
        })
    );
    // Banks: the same controls on other numbers. The device was seen on
    // pad notes 48 and 64-73, and reporting its faders on controller 39.
    let pressed = |bytes| decode(bytes).map(|event| event.control());
    assert_eq!(pressed([0x99, 48, 127]), p.control("pad", 0));
    assert_eq!(pressed([0x99, 95, 127]), p.control("pad", 15));
    assert_eq!(decode([0x99, 96, 127]), None);
    assert_eq!(pressed([0xB1, 39, 64]), p.control("fader", 0));
    assert_eq!(pressed([0xB8, 34, 64]), p.control("knob_b", 7));
    assert_eq!(pressed([0xB1, 59, 127]), p.control("strip_shift_c", 0));
    // Strips: channel 2 is strip 1, channel 9 strip 8; fader is controller 23.
    assert_eq!(
        decode([0xB1, 23, 64]),
        Some(ControlEvent::Absolute {
            control: p.control("fader", 0).unwrap(),
            value: 64
        })
    );
    assert_eq!(
        decode([0xB8, 23, 64]),
        Some(ControlEvent::Absolute {
            control: p.control("fader", 7).unwrap(),
            value: 64
        })
    );
    assert_eq!(
        decode([0xB8, 16, 127]),
        Some(ControlEvent::Relative {
            control: p.control("encoder", 7).unwrap(),
            delta: -1
        })
    );
    // Master: controller 7 on channel 1.
    assert_eq!(
        decode([0xB0, 7, 100]),
        Some(ControlEvent::Absolute {
            control: p.control("master_fader", 0).unwrap(),
            value: 100
        })
    );
    // A keyboard key is not a control of the surface.
    assert_eq!(decode([0x90, 60, 100]), None);
}

#[test]
fn pads_play_slots_with_velocity_and_pressure() {
    let (mock, mut mapper) = setup();
    assert_eq!(
        play(&mock, &mut mapper, mock.press("pad", 5, 96)),
        Some(Command::Trigger {
            slot: 5,
            velocity: 96
        })
    );
    assert_eq!(
        play(&mock, &mut mapper, mock.squeeze("pad", 5, 40)),
        Some(Command::Pressure { slot: 5, value: 40 })
    );
    assert_eq!(
        play(&mock, &mut mapper, mock.release("pad", 5)),
        Some(Command::Release { slot: 5 })
    );
}

#[test]
fn the_same_fader_means_something_else_in_each_mode() {
    let (mock, mut mapper) = setup();
    let gain = mapper.param("instrument.gain").unwrap();
    assert_eq!(
        play(&mock, &mut mapper, mock.slide("fader", 0, 127)),
        Some(Command::SetParam {
            param: gain,
            value: 6.0
        })
    );

    let to_mixer = play(&mock, &mut mapper, mock.press("strip_select", 1, 127));
    assert_eq!(to_mixer, Some(Command::Mode { mode: 1 }));
    assert_eq!(mapper.modes()[1], "mixer");
    let bus1 = mapper.param("bus.1.gain").unwrap();
    assert_eq!(
        play(&mock, &mut mapper, mock.slide("fader", 0, 0)),
        Some(Command::SetParam {
            param: bus1,
            value: -60.0
        })
    );
    // In the mixer the select buttons select; `custom` is the way out.
    assert!(matches!(
        play(&mock, &mut mapper, mock.press("strip_select", 0, 127)),
        Some(Command::Invoke { .. })
    ));
    assert_eq!(
        play(&mock, &mut mapper, mock.press("custom", 0, 127)),
        Some(Command::Mode { mode: 0 })
    );
}

#[test]
fn an_encoder_walks_its_parameter_and_stops_at_the_ends() {
    let (mock, mut mapper) = setup();
    play(&mock, &mut mapper, mock.press("strip_select", 1, 127));
    let pan = mapper.param("bus.3.pan").unwrap();
    let step = |m: &mut Mapper, delta| play(&mock, m, mock.turn("encoder", 2, delta));
    match step(&mut mapper, 5) {
        Some(Command::SetParam { param, value }) => {
            assert_eq!(param, pan);
            assert!((value - 0.1).abs() < 1e-6, "five steps of 0.02: {value}");
        }
        other => panic!("{other:?}"),
    }
    // Sixty-three more steps would pass the end: it stops there, once.
    assert_eq!(
        step(&mut mapper, 63),
        Some(Command::SetParam {
            param: pan,
            value: 1.0
        })
    );
    assert_eq!(step(&mut mapper, 1), None);
    // The application can correct the mapper (a preset loaded).
    mapper.sync_param(pan, 0.0);
    assert!(
        matches!(step(&mut mapper, -1), Some(Command::SetParam { value, .. }) if (value + 0.02).abs() < 1e-6)
    );
}

#[test]
fn buttons_toggle_and_invoke() {
    let (mock, mut mapper) = setup();
    let looping = mapper.param("transport.loop").unwrap();
    assert_eq!(
        play(&mock, &mut mapper, mock.press("loop", 0, 127)),
        Some(Command::SetParam {
            param: looping,
            value: 1.0
        })
    );
    assert_eq!(play(&mock, &mut mapper, mock.release("loop", 0)), None);
    assert_eq!(
        play(&mock, &mut mapper, mock.press("loop", 0, 127)),
        Some(Command::SetParam {
            param: looping,
            value: 0.0
        })
    );
    match play(&mock, &mut mapper, mock.press("play", 0, 127)) {
        Some(Command::Invoke { action }) => {
            assert_eq!(mapper.actions()[usize::from(action.0)], "transport.play")
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn every_mode_of_the_design_is_in_the_mapping() {
    let (_, mapper) = setup();
    assert_eq!(
        mapper.modes(),
        [
            "instrument",
            "mixer",
            "sequencer",
            "design",
            "performance",
            "generative"
        ]
    );
}

#[test]
fn a_mapping_with_a_typo_does_not_load() {
    let profile = Profile::from_toml(PROFILE).unwrap();
    let broken = |from: &str, to: &str| {
        Mapper::from_toml(&MAPPING.replacen(from, to, 1), &profile)
            .unwrap_err()
            .to_string()
    };
    assert!(broken("control = \"play\"", "control = \"pley\"").contains("`pley` is not a control"));
    assert!(broken("target = \"mixer\"", "target = \"mixr\"").contains("`mixr` is not a mode"));
    assert!(broken("start_mode = \"instrument\"", "start_mode = \"nope\"").contains("start_mode"));
    // A fader cannot be nudged, nor an encoder set.
    assert!(broken(
        "control = \"master_fader\"\naction = \"set\"",
        "control = \"master_fader\"\naction = \"nudge\""
    )
    .contains("cannot"));
    assert!(
        broken("device = \"Reloop Keypad Pro\"", "device = \"Other\"")
            .contains("this mapping is for")
    );
}

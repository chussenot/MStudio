//! The shipped Reloop Keypad Pro files, end to end through the mock: the
//! profile and the default mapping load, agree with each other, and carry
//! an event from bytes to a command.
//!
//! These tests hold the code to the files. They say nothing about the
//! device: the profile is unverified until a capture replaces it.

use mstudio_control::event::ControlEvent;
use mstudio_control::feedback::{FeedbackOp, Light, Meaning};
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

/// Scene pressed: the device announces bank `bank`, and the mode follows.
fn scene(mock: &MockController, mapper: &mut Mapper, bank: u8) -> Option<Command> {
    let command = play(mock, mapper, mock.press("strip_bank", bank, 127));
    assert_eq!(play(mock, mapper, mock.release("strip_bank", bank)), None);
    command
}

/// `play`, at a moment in milliseconds.
fn play_at(mock: &MockController, mapper: &mut Mapper, bytes: [u8; 3], ms: u64) -> Option<Command> {
    let message = Message::parse(&bytes).expect("the mock sends MIDI");
    let event = mock.profile().decode(&message)?;
    mapper.handle_at(&event, ms)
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
    // The fader takes hold where the gain stands (0 dB), then moves it.
    play(&mock, &mut mapper, mock.slide("fader", 0, 109));
    assert_eq!(
        play(&mock, &mut mapper, mock.slide("fader", 0, 127)),
        Some(Command::SetParam {
            param: gain,
            value: 6.0
        })
    );

    let to_mixer = scene(&mock, &mut mapper, 1);
    assert_eq!(to_mixer, Some(Command::Mode { mode: 1 }));
    assert_eq!(mapper.modes()[1], "mixer");
    let bus1 = mapper.param("bus.1.gain").unwrap();
    play(&mock, &mut mapper, mock.slide("fader", 0, 115));
    assert_eq!(
        play(&mock, &mut mapper, mock.slide("fader", 0, 0)),
        Some(Command::SetParam {
            param: bus1,
            value: -60.0
        })
    );
    // In the mixer the select buttons select; bank 1 is the way out.
    assert!(matches!(
        play(&mock, &mut mapper, mock.press("strip_select", 0, 127)),
        Some(Command::Invoke { .. })
    ));
    assert_eq!(
        scene(&mock, &mut mapper, 0),
        Some(Command::Mode { mode: 0 })
    );
}

#[test]
fn an_encoder_walks_its_parameter_and_stops_at_the_ends() {
    let (mock, mut mapper) = setup();
    scene(&mock, &mut mapper, 1);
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
            "design.env",
            "design.lfo",
            "performance",
            "generative",
            "scenes",
            "snapshots"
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

/// The bytes here are the ones the device was seen to obey.
#[test]
fn lights_are_the_messages_the_device_took() {
    let (mock, _) = setup();
    let p = mock.profile();
    let show = |op: FeedbackOp| {
        let mut out = Vec::new();
        p.show(&op, |bytes| out.push(bytes.to_vec()));
        out
    };
    let sent = |group: &str, index, light| {
        let control = p.control(group, index).unwrap();
        show(FeedbackOp::Light { control, light })
    };
    let muted = Light {
        meaning: Meaning::Muted,
        bright: true,
        ..Light::default()
    };
    // Pad 1, bright red, in each of the four pad banks.
    assert_eq!(
        sent("pad", 0, muted),
        [
            [0x99, 32, 0x70],
            [0x99, 48, 0x70],
            [0x99, 64, 0x70],
            [0x99, 80, 0x70]
        ]
    );
    assert_eq!(sent("pad", 3, Light::default())[0], [0x99, 35, 0]);
    // Tints go round the palette, dim unless asked bright.
    let tint = |n| Light {
        meaning: Meaning::Tint(n),
        ..Light::default()
    };
    assert_eq!(sent("pad", 0, tint(1))[0], [0x99, 32, 0x34]);
    assert_eq!(sent("pad", 0, tint(9))[0], [0x99, 32, 0x34]);
    // Play: its own controller, on channel 2.
    assert_eq!(sent("play", 0, muted), [[0xB1, 80, 127]]);
    assert_eq!(sent("play", 0, Light::default()), [[0xB1, 80, 0]]);
    // Strip 3's solo button, in the first of its banks; a fader has no light.
    assert_eq!(sent("strip_solo", 2, muted)[0], [0xB3, 20, 127]);
    assert!(sent("fader", 0, muted).is_empty());

    // A row of the display: Bitwig's frame, sixteen cells whatever the text.
    let line = |row, text: &str| {
        show(FeedbackOp::Line {
            row,
            text: text.into(),
        })
    };
    let mut frame = vec![0xF0, 0x26, 0x4A, 0x16, 0x04, 1];
    frame.extend(b"caf  au lait, tr");
    frame.push(0xF7);
    assert_eq!(line(1, "caf\u{e9} au lait, tr\u{e8}s long"), [frame]);
    assert!(line(4, "no such row").is_empty());
    assert_eq!(line(0, "")[0].len(), 6 + 16 + 1);
}

#[test]
fn the_device_is_heard_on_two_ports_and_lit_on_one() {
    let (mock, _) = setup();
    let device = &mock.profile().device;
    assert_eq!(device.inputs, ["Keypad Pro", "KEYPAD MIDI Bluetooth"]);
    assert_eq!(device.outputs, ["Keypad Pro"]);
}

#[test]
fn a_reversed_binding_works_the_other_way_round() {
    let profile = Profile::from_toml(PROFILE).unwrap();
    // Fader 1 and encoder 1 of the instrument mode, turned upside down.
    let text = MAPPING
        .replacen(
            "target = \"instrument.gain\"",
            "target = \"instrument.gain\"\nreversed = true",
            1,
        )
        .replacen(
            "target = \"instrument.pitch\"",
            "target = \"instrument.pitch\"\nreversed = true",
            1,
        );
    let mut mapper = Mapper::from_toml(&text, &profile).unwrap();
    let mock = MockController::new(profile);
    let value = |command| match command {
        Some(Command::SetParam { value, .. }) => value,
        other => panic!("not a parameter: {other:?}"),
    };
    // Reversed, the gain's 0 dB is near the bottom: take hold there.
    play(&mock, &mut mapper, mock.slide("fader", 0, 18));
    // The fader at the top gives the least gain, at the bottom the most.
    assert_eq!(
        value(play(&mock, &mut mapper, mock.slide("fader", 0, 127))),
        -36.0
    );
    assert_eq!(
        value(play(&mock, &mut mapper, mock.slide("fader", 0, 0))),
        6.0
    );
    // The encoder turned clockwise goes down from its default of 0.
    assert_eq!(
        value(play(&mock, &mut mapper, mock.turn("encoder", 0, 1))),
        -10.0
    );
}

#[test]
fn a_binding_lights_its_control_and_a_toggle_only_while_it_is_on() {
    let (mock, mut mapper) = setup();
    let p = mock.profile();
    let lit = |mapper: &Mapper, group: &str, index| {
        let control = p.control(group, index).unwrap();
        mapper.lights().find(|l| l.control == control)
    };
    // The pads, each its own tint; a fader has no light.
    let pad = lit(&mapper, "pad", 5).unwrap();
    assert_eq!(
        (pad.meaning, pad.on, pad.param),
        (Meaning::Tint(5), true, None)
    );
    assert!(lit(&mapper, "fader", 0).is_none());
    assert!(lit(&mapper, "strip_solo", 2).is_none());

    // In the mixer, a solo button is its switch's light.
    scene(&mock, &mut mapper, 1);
    let solo = lit(&mapper, "strip_solo", 2).unwrap();
    assert_eq!((solo.meaning, solo.on), (Meaning::Playing, false));
    play(&mock, &mut mapper, mock.press("strip_solo", 2, 127));
    assert!(lit(&mapper, "strip_solo", 2).unwrap().on);
    assert!(!lit(&mapper, "strip_solo", 3).unwrap().on);
    // And the pads, which the mixer does not bind, are dark there.
    assert!(lit(&mapper, "pad", 5).is_none());
}

#[test]
fn an_encoder_pushed_down_turns_faster_and_resets_with_shift() {
    let (mock, mut mapper) = setup();
    let value = |command| match command {
        Some(Command::SetParam { value, .. }) => value,
        other => panic!("not a parameter: {other:?}"),
    };
    // Encoder 1 of the instrument mode is the pitch, 10 cents a step.
    assert_eq!(
        value(play(&mock, &mut mapper, mock.turn("encoder", 0, 1))),
        10.0
    );
    // Pushed down, a step is four times as large; let go, it is not.
    assert_eq!(
        play(&mock, &mut mapper, mock.press("encoder_push", 0, 127)),
        None
    );
    assert_eq!(
        value(play(&mock, &mut mapper, mock.turn("encoder", 0, 1))),
        50.0
    );
    // Another encoder's push does not speed this one up.
    play(&mock, &mut mapper, mock.release("encoder_push", 0));
    play(&mock, &mut mapper, mock.press("encoder_push", 1, 127));
    assert_eq!(
        value(play(&mock, &mut mapper, mock.turn("encoder", 0, 1))),
        60.0
    );
    play(&mock, &mut mapper, mock.release("encoder_push", 1));
    // With shift held, the push puts the pitch back where it started.
    play(&mock, &mut mapper, mock.press("shift", 0, 127));
    assert_eq!(
        value(play(&mock, &mut mapper, mock.press("encoder_push", 0, 127))),
        0.0
    );
    play(&mock, &mut mapper, mock.release("encoder_push", 0));
    play(&mock, &mut mapper, mock.release("shift", 0));
    assert_eq!(
        value(play(&mock, &mut mapper, mock.turn("encoder", 0, 1))),
        10.0
    );
}

#[test]
fn in_the_design_mode_the_pads_play_steps_and_the_knob_picks_the_scale() {
    let (mock, mut mapper) = setup();
    scene(&mock, &mut mapper, 2);
    assert_eq!(mapper.modes()[usize::from(mapper.mode())], "design");
    assert_eq!(
        play(&mock, &mut mapper, mock.press("pad", 3, 90)),
        Some(Command::Play {
            step: 3,
            velocity: 90
        })
    );
    assert_eq!(
        play(&mock, &mut mapper, mock.release("pad", 3)),
        Some(Command::Stop { step: 3 })
    );
    let p = mock.profile();
    let pad = p.control("pad", 3).unwrap();
    let lit = mapper.lights().find(|l| l.control == pad).unwrap();
    assert_eq!(lit.play, Some(3));
    // The navigation knob steps the scale, and shifted, the root.
    let scale = mapper.param("scale.type").unwrap();
    let root = mapper.param("scale.root").unwrap();
    assert_eq!(
        play(&mock, &mut mapper, mock.turn("nav", 0, 1)),
        Some(Command::SetParam {
            param: scale,
            value: 1.0
        })
    );
    assert_eq!(
        play(&mock, &mut mapper, mock.turn("nav_shifted", 0, 1)),
        Some(Command::SetParam {
            param: root,
            value: 1.0
        })
    );
}

#[test]
fn the_tempo_goes_to_the_device_on_two_seven_bit_bytes() {
    let (mock, _) = setup();
    let p = mock.profile();
    let message = |bpm| p.tempo_message(bpm).unwrap();
    assert_eq!(
        message(114.0),
        [0xF0, 0x26, 0x4A, 0x16, 0x03, 0, 114, 0, 0xF7]
    );
    // 300 is 2 * 128 + 44; a fraction is rounded.
    assert_eq!(message(299.6)[5..7], [2, 44]);
    // Held to what the device takes.
    assert_eq!(message(5.0)[5..7], [0, 20]);
    assert_eq!(message(999.0)[5..7], [3, 96]);
}

#[test]
fn a_fader_takes_hold_only_when_it_reaches_its_parameter() {
    let (mock, mut mapper) = setup();
    let gain = mapper.param("instrument.gain").unwrap();
    let slide = |mapper: &mut Mapper, value| play(&mock, mapper, mock.slide("fader", 0, value));
    let approach = |above| Some(Command::Approach { param: gain, above });
    // The gain stands at 0 dB; the fader is at the bottom. Nothing jumps.
    assert_eq!(slide(&mut mapper, 10), approach(false));
    assert_eq!(slide(&mut mapper, 60), approach(false));
    assert_eq!(mapper.params()[usize::from(gain.0)].value, 0.0);
    // It crosses 0 dB on the way up, and has hold from there.
    assert!(matches!(
        slide(&mut mapper, 120),
        Some(Command::SetParam { .. })
    ));
    assert!(matches!(
        slide(&mut mapper, 40),
        Some(Command::SetParam { .. })
    ));
    // In the mixer the same fader is another parameter's, and far from it.
    scene(&mock, &mut mapper, 1);
    assert!(matches!(
        slide(&mut mapper, 40),
        Some(Command::Approach { above: false, .. })
    ));
    // Back in the instrument mode it has lost its hold: the gain stays.
    scene(&mock, &mut mapper, 0);
    let held = mapper.params()[usize::from(gain.0)].value;
    assert_eq!(slide(&mut mapper, 127), approach(true));
    assert_eq!(mapper.params()[usize::from(gain.0)].value, held);
}

#[test]
fn every_cutoff_is_an_offset_in_octaves() {
    let (_, mapper) = setup();
    for p in mapper
        .params()
        .iter()
        .filter(|p| p.name.ends_with(".cutoff"))
    {
        assert!(
            p.min >= -8.0 && p.max <= 8.0,
            "{} runs {}..{}",
            p.name,
            p.min,
            p.max
        );
    }
}

#[test]
fn a_latching_button_is_pressed_on_both_of_its_values() {
    let (mock, _) = setup();
    let p = mock.profile();
    let vel = p.control("velocity", 0).unwrap();
    for value in [127, 0] {
        let event = p.decode(&Message::parse(&[0xB1, 110, value]).unwrap());
        assert_eq!(
            event,
            Some(ControlEvent::Pressed {
                control: vel,
                velocity: 127
            })
        );
    }
}

#[test]
fn the_design_mode_has_three_pages_on_the_strip_buttons() {
    let (mock, mut mapper) = setup();
    let p = mock.profile();
    let mode = |m: &Mapper| m.modes()[usize::from(m.mode())].clone();
    scene(&mock, &mut mapper, 2);
    assert_eq!(mode(&mapper), "design");
    let moves = |m: &mut Mapper| match play(&mock, m, mock.turn("encoder", 0, 1)) {
        Some(Command::SetParam { param, .. }) => m.params()[usize::from(param.0)].name.clone(),
        other => panic!("not a parameter: {other:?}"),
    };
    assert_eq!(moves(&mut mapper), "patch.cutoff");
    // White button 2 is the envelopes, 3 the LFOs; each page's button is lit apart.
    play(&mock, &mut mapper, mock.press("strip_select", 1, 127));
    assert_eq!(mode(&mapper), "design.env");
    assert_eq!(moves(&mut mapper), "patch.attack");
    let look = |m: &Mapper, i| {
        let c = p.control("strip_select", i).unwrap();
        m.lights().find(|l| l.control == c).unwrap().meaning
    };
    assert_eq!(
        [look(&mapper, 0), look(&mapper, 1)],
        [Meaning::Selected, Meaning::Focus]
    );
    play(&mock, &mut mapper, mock.press("strip_select", 2, 127));
    assert_eq!(moves(&mut mapper), "patch.lfo1.rate");
    // The pages keep the design mode's pads and knob.
    assert!(matches!(
        play(&mock, &mut mapper, mock.press("pad", 0, 90)),
        Some(Command::Play { step: 0, .. })
    ));
    play(&mock, &mut mapper, mock.press("strip_select", 0, 127));
    assert_eq!(mode(&mapper), "design");
}

#[test]
fn a_mode_cannot_build_on_a_mode_that_is_not_there() {
    let profile = Profile::from_toml(PROFILE).unwrap();
    let broken = MAPPING.replacen("base = \"design\"", "base = \"desing\"", 1);
    let err = Mapper::from_toml(&broken, &profile)
        .unwrap_err()
        .to_string();
    assert!(err.contains("`desing` is not a mode"), "{err}");
}

#[test]
fn perform_tapped_goes_to_the_instrument_and_held_shows_the_mixer_while_down() {
    let (mock, mut mapper) = setup();
    let mode = |m: &Mapper, name: &str| m.modes().iter().position(|n| n == name).unwrap() as u8;
    let (instrument, mixer, design) = (
        mode(&mapper, "instrument"),
        mode(&mapper, "mixer"),
        mode(&mapper, "design"),
    );
    scene(&mock, &mut mapper, 2);
    assert_eq!(mapper.mode(), design);

    // Held: the mixer opens at once, and closes on release.
    let down = play_at(&mock, &mut mapper, mock.press("perform", 0, 127), 1000);
    assert_eq!(down, Some(Command::Mode { mode: mixer }));
    let up = play_at(&mock, &mut mapper, mock.release("perform", 0), 1900);
    assert_eq!(up, Some(Command::Mode { mode: design }));

    // Tapped: the mixer flashes open, then the tap goes to the instrument.
    play_at(&mock, &mut mapper, mock.press("perform", 0, 127), 3000);
    let up = play_at(&mock, &mut mapper, mock.release("perform", 0), 3100);
    assert_eq!(up, Some(Command::Mode { mode: instrument }));
    assert_eq!(mapper.mode(), instrument);
}

#[test]
fn a_tap_or_a_hold_fires_only_a_toggle_an_invoke_or_a_mode() {
    let (mock, _) = setup();
    let broken = MAPPING.replacen(
        "control = \"master_fader\"\n",
        "control = \"master_fader\"\non = \"hold\"\n",
        1,
    );
    let error = Mapper::from_toml(&broken, mock.profile()).err().unwrap();
    assert!(error.to_string().contains("tap or a hold"), "{error}");
}

#[test]
fn shift_scene_held_shows_the_modes_on_the_pads_and_one_of_them_stays() {
    let (mock, mut mapper) = setup();
    let mode = |m: &Mapper, name: &str| m.modes().iter().position(|n| n == name).unwrap() as u8;
    let (mixer, design, scenes) = (
        mode(&mapper, "mixer"),
        mode(&mapper, "design"),
        mode(&mapper, "scenes"),
    );
    assert_eq!(
        scene(&mock, &mut mapper, 1),
        Some(Command::Mode { mode: mixer })
    );

    // Held: the pads choose; the choice stays after it is let go.
    let down = play_at(&mock, &mut mapper, mock.press("view", 0, 127), 1000);
    assert_eq!(down, Some(Command::Mode { mode: scenes }));
    let pads = mock.profile().control("pad", 0).unwrap().group;
    let lit = mapper.lights().filter(|l| l.control.group == pads).count();
    assert_eq!(lit, 4);
    let picked = play(&mock, &mut mapper, mock.press("pad", 2, 100));
    assert_eq!(picked, Some(Command::Mode { mode: design }));
    play(&mock, &mut mapper, mock.release("pad", 2));
    let up = play_at(&mock, &mut mapper, mock.release("view", 0), 2000);
    assert_eq!(up, None);
    assert_eq!(mapper.mode(), design);

    // Held and let go with no choice: back to where it was.
    play_at(&mock, &mut mapper, mock.press("view", 0, 127), 3000);
    let up = play_at(&mock, &mut mapper, mock.release("view", 0), 4000);
    assert_eq!(up, Some(Command::Mode { mode: design }));
}

#[test]
fn shift_makes_an_encoder_fine_and_a_fader_a_fine_relative_control() {
    let (mock, mut mapper) = setup();
    scene(&mock, &mut mapper, 1);
    let pan = mapper.param("bus.3.pan").unwrap();
    let value =
        |m: &Mapper, p: mstudio_control::mapping::ParamId| m.params()[usize::from(p.0)].value;
    let click = |m: &mut Mapper| {
        let before = value(m, pan);
        play(&mock, m, mock.turn("encoder", 2, 1));
        value(m, pan) - before
    };
    // Three step sizes: plain, pushed down, and with shift held.
    let plain = click(&mut mapper);
    play(&mock, &mut mapper, mock.press("encoder_push", 2, 127));
    let fast = click(&mut mapper);
    play(&mock, &mut mapper, mock.release("encoder_push", 2));
    play(&mock, &mut mapper, mock.press("shift", 0, 127));
    let fine = click(&mut mapper);
    for (got, want) in [(plain, 0.02), (fast, 0.08), (fine, 0.005)] {
        assert!((got - want).abs() < 1e-6, "{got} for {want}");
    }

    // With shift held a fader nudges from where the parameter is: no jump.
    scene(&mock, &mut mapper, 0);
    let gain = mapper.param("instrument.gain").unwrap();
    let start = value(&mapper, gain);
    let slide = |m: &mut Mapper, at| play(&mock, m, mock.slide("fader", 0, at));
    assert_eq!(
        slide(&mut mapper, 10),
        None,
        "the first move only says where it is"
    );
    assert!(matches!(
        slide(&mut mapper, 30),
        Some(Command::SetParam { .. })
    ));
    let p = &mapper.params()[usize::from(gain.0)];
    let want = start + (p.max - p.min) * 20.0 / 127.0 * 0.25;
    assert!((p.value - want).abs() < 1e-4, "{} for {want}", p.value);
}

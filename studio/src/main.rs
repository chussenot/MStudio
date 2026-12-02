//! `mstudio`: plays Sonomorph's live studio from the Reloop Keypad Pro.
//!
//! ```text
//! raw MIDI -> midi::Message -> Profile::decode -> Mapper::handle -> Command
//!          -> (this file) -> sonomorph::advanced::LiveEvent -> the device
//! ```
//!
//! The device and what its controls do are `mstudio-control`'s data files.
//! This file is the application those commands reach: it gives a mapping's
//! parameter names (`instrument.cutoff`, `bus.2.gain`, `master.gain`) their
//! place in the rig. What the profile does not know (the keys, the wheels)
//! plays the chosen instrument directly.
//!
//! ```text
//! cargo run --release
//! cargo run --release -- --instrument band_bass
//! cargo run --release -- --port /dev/snd/midiC2D0 my_rig.score
//! ```
//!
//! While it plays it serves a debug page (`ui.rs`) on
//! <http://127.0.0.1:7878> (`--ui <port>` for another): the surface, every
//! message and what became of it, and a guided walk through the controls.
//!
//! shortcut: reads ALSA's raw MIDI device node, so Linux only, one port,
//! held exclusively; move to midir behind `transport` when another
//! platform needs it.

mod ui;

use std::fmt::Write as _;
use std::io::{Read, Write as _};
use std::process::ExitCode;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use mstudio_control::event::ControlEvent;
use mstudio_control::feedback::{Differ, Light, Meaning, Motion, Surface};
use mstudio_control::keypad_pro;
use mstudio_control::mapping::{Command, Mapper};
use mstudio_control::midi::Message;
use mstudio_control::profile::Profile;
use sonomorph::advanced::{LiveEvent, LiveOutput, Param, Target, TargetKind};

const PROFILE: &str = include_str!("../../control/profiles/reloop-keypad-pro.toml");
const MAPPING: &str = include_str!("../../control/mappings/reloop-keypad-pro.default.toml");

/// What a row of eight pads plays: (instrument, the pitch it is struck at).
const KIT: [(&str, f32); 8] = [
    ("kit_kick", 33.0),
    ("kit_snare", 55.0),
    ("kit_snare_wires", 60.0),
    ("kit_clap", 60.0),
    ("kit_hat", 60.0),
    ("kit_hat_open", 60.0),
    ("kit_shaker", 60.0),
    ("kit_tom", 48.0),
];

/// Whole channel messages out of a raw MIDI byte stream, which may use
/// running status and carry real-time bytes anywhere.
#[derive(Default)]
struct Framer {
    status: u8,
    data: [u8; 2],
    len: usize,
}

impl Framer {
    /// The message `byte` completes, and its length.
    fn push(&mut self, byte: u8) -> Option<([u8; 3], usize)> {
        if byte >= 0xF8 {
            return None; // real time: may fall inside another message
        }
        if byte >= 0x80 {
            // A system message ends running status; its data is skipped.
            self.status = if byte < 0xF0 { byte } else { 0 };
            self.len = 0;
            return None;
        }
        if self.status == 0 {
            return None;
        }
        self.data[self.len] = byte;
        self.len += 1;
        let need = if matches!(self.status & 0xF0, 0xC0 | 0xD0) {
            1
        } else {
            2
        };
        if self.len < need {
            return None;
        }
        self.len = 0;
        Some(([self.status, self.data[0], self.data[1]], 1 + need))
    }
}

/// Where a mapping's parameter lands in the rig.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Wire {
    Set(Target, Param),
    /// A send to the aux return of that index.
    Send(Target, u8),
    /// A bus's mute and solo switches: the engine has no word for either,
    /// so [`Mix`] turns them into bus gains.
    Mute(u8),
    Solo(u8),
}

/// The mixer's switches, and the gain each bus's fader asked for.
struct Mix {
    gain: Vec<f32>,
    muted: Vec<bool>,
    solo: Vec<bool>,
}

impl Mix {
    /// A bus's gain as it should sound now, in dB: its fader's, or silence
    /// when it is muted or another bus is soloed.
    fn level(&self, bus: usize) -> f32 {
        if self.muted[bus] || (self.solo.contains(&true) && !self.solo[bus]) {
            -200.0
        } else {
            self.gain[bus]
        }
    }
}

/// The strip buttons' lights: in the mixer, a strip that has a bus, and
/// its solo and mute switches while they are on.
fn paint(surface: &mut Surface, profile: &Profile, mode: &str, mix: &Mix) {
    let on = Light {
        meaning: Meaning::Playing,
        motion: Motion::Steady,
        bright: true,
    };
    let mixing = matches!(mode, "mixer" | "performance");
    for strip in 0..8_u8 {
        let bus = usize::from(strip);
        let here = bus < mix.gain.len();
        let wanted = [
            ("strip_select", mode == "mixer" && here),
            ("strip_solo", mixing && here && mix.solo[bus]),
            ("strip_shift_b", mixing && here && mix.muted[bus]),
        ];
        for (group, lit) in wanted {
            let Some(id) = profile.control(group, strip) else {
                continue;
            };
            if lit {
                surface.lights.insert(id, on);
            } else {
                surface.lights.remove(&id);
            }
        }
    }
}

/// The place of a parameter name: `instrument.<p>` and `patch.<p>` on the
/// played instrument, `bus.<n>.<p>` on the rig's n-th bus, `master.<p>`;
/// `<p>` a studio parameter or `send.<aux>`. `None` for a name the engine
/// has nothing for (a transport, a pattern, a macro).
fn wire(name: &str, keys: u8, buses: usize, aux: impl Fn(&str) -> Option<u8>) -> Option<Wire> {
    let (head, mut rest) = name.split_once('.')?;
    let mut bus = None;
    let target = match head {
        "instrument" | "patch" => Target::Instrument(keys),
        "master" => Target::Master,
        "bus" => {
            let (n, tail) = rest.split_once('.')?;
            rest = tail;
            let n: usize = n.parse().ok()?;
            let at = u8::try_from(n.checked_sub(1).filter(|&at| at < buses)?).ok()?;
            bus = Some(at);
            Target::Bus(at)
        }
        _ => return None,
    };
    if let Some(name) = rest.strip_prefix("send.") {
        return Some(Wire::Send(target, aux(name)?));
    }
    match (rest, bus) {
        ("mute", Some(bus)) => return Some(Wire::Mute(bus)),
        ("solo", Some(bus)) => return Some(Wire::Solo(bus)),
        _ => {}
    }
    let param = match rest {
        "gain" => Param::Gain,
        "cutoff" => Param::Cutoff,
        "pitch" => Param::Pitch,
        "pan" => Param::Pan,
        "res" => Param::Resonance,
        "attack" => Param::Attack,
        "decay" => Param::Decay,
        "sustain" => Param::Sustain,
        "release" => Param::Release,
        "fenv" => Param::FilterEnv,
        "drive" => Param::Drive,
        "sub" => Param::Sub,
        "lfo1.rate" => Param::Lfo1Rate,
        "lfo1.cutoff" => Param::Lfo1Cutoff,
        _ => return None,
    };
    Some(Wire::Set(target, param))
}

/// The first raw MIDI port ALSA lists.
fn first_port() -> Option<String> {
    let mut ports: Vec<_> = std::fs::read_dir("/dev/snd")
        .ok()?
        .filter_map(|entry| entry.ok()?.path().to_str().map(str::to_owned))
        .filter(|path| path.contains("/midiC"))
        .collect();
    ports.sort();
    ports.into_iter().next()
}

fn main() -> ExitCode {
    let mut path = concat!(env!("CARGO_MANIFEST_DIR"), "/rig.score").to_owned();
    let mut name = "synth_sequence".to_owned();
    let mut port = None;
    let mut ui_port = "7878".to_owned();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let slot = match arg.as_str() {
            "--instrument" => &mut name,
            "--ui" => &mut ui_port,
            "--port" => port.insert(String::new()),
            _ => {
                path = arg;
                continue;
            }
        };
        let Some(value) = args.next() else {
            eprintln!(
                "usage: mstudio [--port <device>] [--instrument <name>] [--ui <port>] [rig.score]"
            );
            return ExitCode::from(2);
        };
        *slot = value;
    }
    let profile = Profile::from_toml(PROFILE).expect("the shipped profile loads");
    let mut mapper = Mapper::from_toml(MAPPING, &profile).expect("the shipped mapping fits it");
    let Some(port) = port.or_else(first_port) else {
        eprintln!("no MIDI port in /dev/snd: is the controller plugged in?");
        return ExitCode::FAILURE;
    };
    let mut midi = match std::fs::File::open(&port) {
        Ok(midi) => midi,
        Err(err) => {
            eprintln!("{port}: {err}");
            return ExitCode::FAILURE;
        }
    };
    // A tap of three seconds of blocks, drained many times a second.
    let (rig, mut tap) = match LiveOutput::open_tapped(&path, 1024, 4096) {
        Ok(opened) => opened,
        Err(err) => {
            eprintln!("{path}: {err}");
            return ExitCode::FAILURE;
        }
    };
    let index_of = |kind, name: &str| match rig.find(kind, name)? {
        Target::Instrument(index) | Target::Bus(index) | Target::Aux(index) => Some(index),
        Target::Master => None,
    };
    let Some(keys) = index_of(TargetKind::Instrument, &name) else {
        eprintln!(
            "{path}: the rig has no instrument `{name}`. It has: {}",
            rig.names(TargetKind::Instrument).join(", ")
        );
        return ExitCode::FAILURE;
    };
    let kit: Vec<(u8, f32)> = KIT
        .iter()
        .filter_map(|&(name, pitch)| Some((index_of(TargetKind::Instrument, name)?, pitch)))
        .collect();
    let buses = rig.names(TargetKind::Bus).len();
    // Every parameter of the mapping, resolved once; `None` is told once.
    let mut wires: Vec<(Option<Wire>, bool)> = mapper
        .params()
        .iter()
        .map(|p| {
            let aux = |name: &str| index_of(TargetKind::Aux, name);
            (wire(&p.name, keys, buses, aux), false)
        })
        .collect();
    let list = |names: &[String]| {
        let names: Vec<_> = names.iter().map(|name| ui::js(name)).collect();
        format!("[{}]", names.join(","))
    };
    let params: Vec<_> = mapper
        .params()
        .iter()
        .zip(&wires)
        .map(|(p, (wire, _))| {
            format!(
                "{{\"name\":{},\"min\":{},\"max\":{},\"value\":{},\"wired\":{}}}",
                ui::js(&p.name),
                p.min,
                p.max,
                p.value,
                wire.is_some()
            )
        })
        .collect();
    let groups: Vec<_> = profile
        .groups()
        .iter()
        .map(|g| {
            format!(
                "{{\"name\":{},\"encoding\":\"{:?}\",\"channel\":{},\"number\":{},\"count\":{},\"along\":\"{:?}\"}}",
                ui::js(&g.name),
                g.encoding,
                g.channel,
                g.number,
                g.count,
                g.along
            )
        })
        .collect();
    let state = format!(
        "{{\"device\":{},\"status\":\"{:?}\",\"port\":{},\"rig\":{},\"rate\":{},\"instrument\":{},\"instruments\":{},\"buses\":{},\"aux\":{},\"modes\":{},\"mode\":{},\"params\":[{}],\"groups\":[{}]}}",
        ui::js(&profile.device.name),
        profile.device.status,
        ui::js(&port),
        ui::js(&path),
        rig.sample_rate(),
        ui::js(&name),
        list(rig.names(TargetKind::Instrument)),
        list(rig.names(TargetKind::Bus)),
        list(rig.names(TargetKind::Aux)),
        list(mapper.modes()),
        mapper.mode(),
        params.join(","),
        groups.join(",")
    );
    let captures = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../docs/hardware/reloop-keypad-pro/captures"
    );
    let page = ui_port
        .parse()
        .map_err(|_| std::io::Error::other("not a port"))
        .and_then(|ui_port| ui::serve(ui_port, state, captures.into()));
    let page = match page {
        Ok(page) => Some(page),
        Err(err) => {
            eprintln!("no debug page on port {ui_port}: {err}");
            None
        }
    };
    println!(
        "{port} plays `{name}` of {path} at {} Hz, mode `{}`; Ctrl-C to stop",
        rig.sample_rate(),
        mapper.modes()[usize::from(mapper.mode())]
    );
    if page.is_some() {
        println!("debug page: http://127.0.0.1:{ui_port}");
    }
    // The page's meter: the peak of what the studio rendered.
    let meter = page.clone();
    std::thread::spawn(move || {
        let mut frames = Vec::new();
        loop {
            std::thread::sleep(Duration::from_millis(60));
            frames.clear();
            tap.drain(&mut frames);
            if let Some(page) = &meter {
                page.level(frames.iter().fold(0.0, |peak: f32, s| peak.max(s.abs())));
            }
        }
    });

    // The lights: what the pads should show, and the device told only of
    // what changed. Without a writable port the surface stays dark.
    let mut lights = std::fs::OpenOptions::new().write(true).open(&port);
    if let Err(err) = &lights {
        eprintln!("no lights: {port} does not open for writing: {err}");
    }
    let mut mix = Mix {
        gain: vec![0.0; buses],
        muted: vec![false; buses],
        solo: vec![false; buses],
    };
    let mut surface = Surface::default();
    let mut differ = Differ::new();
    if !kit.is_empty() {
        // A colour a drum, dim; the pad brightens while it is held.
        for id in (0..16).filter_map(|index| profile.control("pad", index)) {
            let light = Light {
                meaning: Meaning::Tint((usize::from(id.index) % kit.len()) as u8),
                motion: Motion::Steady,
                bright: false,
            };
            surface.lights.insert(id, light);
        }
    }
    if let Ok(out) = &mut lights {
        let _ = out.write_all(&keypad_pro::ENTER_DAW_MODE);
    }
    let mut show = |differ: &mut Differ, surface: &Surface, budget: usize| {
        let Ok(out) = &mut lights else { return };
        differ.flush(surface, budget, |op| {
            keypad_pro::encode(&profile, &op, |bytes| {
                let _ = out.write_all(bytes);
            });
        });
    };
    show(&mut differ, &surface, usize::MAX);
    // The display, apart from the lights: it takes one row a tick, as
    // Bitwig's script sends it, and no faster.
    const TICK: Duration = Duration::from_millis(35);
    let mut screen = Surface::default();
    let mut screen_differ = Differ::new();
    let mut screen_at = Instant::now();
    // The last parameter moved, and where to.
    let mut moved = (String::new(), String::new());

    // The port is read on a thread of its own, so that this one wakes on
    // the tick as well as on a message.
    let (chunks, incoming) = std::sync::mpsc::sync_channel(64);
    std::thread::spawn(move || {
        let mut bytes = [0_u8; 64];
        while let Ok(read @ 1..) = midi.read(&mut bytes) {
            if chunks.send((bytes, read)).is_err() {
                break;
            }
        }
    });
    let mut framer = Framer::default();
    loop {
        let mode = &mapper.modes()[usize::from(mapper.mode())];
        screen.lines = vec![mode.clone(), name.clone(), moved.0.clone(), moved.1.clone()];
        if screen_at.elapsed() >= TICK {
            show(&mut screen_differ, &screen, 1);
            screen_at = Instant::now();
        }
        let (bytes, read) = match incoming.recv_timeout(TICK) {
            Ok(chunk) => chunk,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => {
                eprintln!("{port}: the device is gone");
                return ExitCode::FAILURE;
            }
        };
        for (raw, len) in bytes[..read].iter().filter_map(|&byte| framer.push(byte)) {
            let Ok(message) = Message::parse(&raw[..len]) else {
                continue;
            };
            // Pressure does nothing yet, and a held pad sends a flood of it.
            if matches!(
                message,
                Message::PolyPressure { .. } | Message::ChannelPressure { .. }
            ) {
                continue;
            }
            let target = Target::Instrument(keys);
            // What the page is told of this message: JSON members.
            let mut trace = format!("\"raw\":{:?}", &raw[..len]);
            let event = if let Some(control) = profile.decode(&message) {
                // A control of the surface: the mapping says what it does.
                let id = control.control();
                let _ = write!(
                    trace,
                    ",\"group\":{},\"index\":{},\"control\":{}",
                    ui::js(&profile.group_of(id).name),
                    id.index,
                    ui::js(&format!("{control:?}"))
                );
                if let Some(light) = surface.lights.get_mut(&id) {
                    match control {
                        ControlEvent::Pressed { .. } => light.bright = true,
                        ControlEvent::Released { .. } => light.bright = false,
                        _ => {}
                    }
                }
                let command = mapper.handle(&control);
                if let Some(command) = command {
                    let _ = write!(trace, ",\"command\":{}", ui::js(&format!("{command:?}")));
                }
                let event = match command {
                    Some(Command::Trigger { slot, velocity }) if !kit.is_empty() => {
                        let (instrument, pitch) = kit[usize::from(slot) % kit.len()];
                        Some(LiveEvent::NoteOn {
                            instrument,
                            pitch,
                            velocity,
                        })
                    }
                    Some(Command::Release { slot }) if !kit.is_empty() => {
                        let (instrument, pitch) = kit[usize::from(slot) % kit.len()];
                        Some(LiveEvent::NoteOff { instrument, pitch })
                    }
                    Some(Command::SetParam { param, value }) => {
                        let (wire, told) = &mut wires[usize::from(param.0)];
                        let name = &mapper.params()[usize::from(param.0)].name;
                        let _ = write!(trace, ",\"param\":{},\"value\":{value}", ui::js(name));
                        moved = (name.clone(), format!("{value:.2}"));
                        match *wire {
                            // A bus's fader is heard through its switches.
                            Some(Wire::Set(Target::Bus(bus), Param::Gain)) => {
                                mix.gain[usize::from(bus)] = value;
                                Some(LiveEvent::Set {
                                    target: Target::Bus(bus),
                                    param: Param::Gain,
                                    value: mix.level(usize::from(bus)),
                                })
                            }
                            Some(wire @ (Wire::Mute(bus) | Wire::Solo(bus))) => {
                                let switches = match wire {
                                    Wire::Mute(_) => &mut mix.muted,
                                    _ => &mut mix.solo,
                                };
                                switches[usize::from(bus)] = value != 0.0;
                                // Either moves other buses too: tell them all.
                                let levels: Vec<f32> = (0..buses).map(|b| mix.level(b)).collect();
                                for (b, &value) in levels.iter().enumerate() {
                                    let _ = rig.send(LiveEvent::Set {
                                        target: Target::Bus(b as u8),
                                        param: Param::Gain,
                                        value,
                                    });
                                }
                                let told = format!("bus gains {levels:?}");
                                let _ = write!(trace, ",\"engine\":{}", ui::js(&told));
                                None
                            }
                            Some(Wire::Set(target, param)) => Some(LiveEvent::Set {
                                target,
                                param,
                                value,
                            }),
                            Some(Wire::Send(from, aux)) => Some(LiveEvent::SetSend {
                                from,
                                aux,
                                db: value,
                            }),
                            None => {
                                if !std::mem::replace(told, true) {
                                    println!("`{name}` has no place in the engine yet");
                                }
                                None
                            }
                        }
                    }
                    Some(Command::Mode { mode }) => {
                        println!("mode `{}`", mapper.modes()[usize::from(mode)]);
                        let _ = write!(trace, ",\"mode\":{mode}");
                        None
                    }
                    Some(Command::Invoke { action }) => {
                        let name = &mapper.actions()[usize::from(action.0)];
                        println!("`{name}` is not written yet");
                        let _ = write!(trace, ",\"action\":{}", ui::js(name));
                        None
                    }
                    _ => None,
                };
                let mode = &mapper.modes()[usize::from(mapper.mode())];
                paint(&mut surface, &profile, mode, &mix);
                show(&mut differ, &surface, usize::MAX);
                event
            } else {
                // Not the surface's: the keys and the wheels, played as they are.
                match message {
                    Message::NoteOn { note, velocity, .. } if velocity > 0 => {
                        Some(LiveEvent::NoteOn {
                            instrument: keys,
                            pitch: f32::from(note),
                            velocity,
                        })
                    }
                    Message::NoteOn { note, .. } | Message::NoteOff { note, .. } => {
                        Some(LiveEvent::NoteOff {
                            instrument: keys,
                            pitch: f32::from(note),
                        })
                    }
                    // The modulation wheel opens the filter three octaves.
                    Message::ControlChange {
                        channel: 1,
                        controller: 1,
                        value,
                    } => Some(LiveEvent::Set {
                        target,
                        param: Param::Cutoff,
                        value: 3.0 * f32::from(value) / 127.0,
                    }),
                    // The pitch wheel bends a tone each way.
                    Message::PitchBend { value, .. } => Some(LiveEvent::Set {
                        target,
                        param: Param::Pitch,
                        value: 200.0 * f32::from(value) / 8192.0,
                    }),
                    other => {
                        println!("not in the profile: {other:?}");
                        trace.push_str(",\"unknown\":true");
                        None
                    }
                }
            };
            if let Some(event) = event {
                let _ = write!(trace, ",\"engine\":{}", ui::js(&format!("{event:?}")));
                if rig.send(event).is_err() {
                    eprintln!("dropped an event: the queue is full");
                    trace.push_str(",\"dropped\":true");
                }
            }
            if let Some(page) = &page {
                page.emit(&format!("{{{trace}}}"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_framer_follows_running_status_through_real_time_bytes() {
        let mut framer = Framer::default();
        let stream = [
            0x40, // data before any status: ignored
            0x90, 60, 0xF8, 100, // a note on with a clock tick inside it
            62, 0, // running status
            0xF0, 1, 2, 0xF7, 3, // a SysEx, and data that belongs to nothing
            0xD1, 5, // one data byte
            0xE0, 0, 64,
        ];
        let got: Vec<_> = stream
            .iter()
            .filter_map(|&b| framer.push(b))
            .map(|(raw, len)| raw[..len].to_vec())
            .collect();
        assert_eq!(
            got,
            [
                vec![0x90, 60, 100],
                vec![0x90, 62, 0],
                vec![0xD1, 5],
                vec![0xE0, 0, 64]
            ]
        );
    }

    #[test]
    fn a_mute_or_another_bus_soloed_silences_a_bus_and_keeps_its_fader() {
        let mut mix = Mix {
            gain: vec![-3.0, 0.0, 2.0],
            muted: vec![false; 3],
            solo: vec![false; 3],
        };
        mix.muted[0] = true;
        assert_eq!([mix.level(0), mix.level(1)], [-200.0, 0.0]);
        mix.muted[0] = false;
        mix.solo[2] = true;
        assert_eq!(
            [mix.level(0), mix.level(1), mix.level(2)],
            [-200.0, -200.0, 2.0]
        );
        mix.solo[2] = false;
        assert_eq!(mix.level(0), -3.0);
    }

    #[test]
    fn every_parameter_of_the_shipped_mapping_is_wired_or_known_not_to_be() {
        let profile = Profile::from_toml(PROFILE).unwrap();
        let mapper = Mapper::from_toml(MAPPING, &profile).unwrap();
        let aux = |name: &str| {
            ["hall", "echo"]
                .iter()
                .position(|a| *a == name)
                .map(|a| a as u8)
        };
        let wired = |name: &str| wire(name, 3, 8, aux);
        assert_eq!(
            wired("instrument.cutoff"),
            Some(Wire::Set(Target::Instrument(3), Param::Cutoff))
        );
        assert_eq!(
            wired("bus.2.send.echo"),
            Some(Wire::Send(Target::Bus(1), 1))
        );
        assert_eq!(
            wired("master.gain"),
            Some(Wire::Set(Target::Master, Param::Gain))
        );
        assert_eq!(wired("bus.9.gain"), None);
        assert_eq!(wired("bus.3.mute"), Some(Wire::Mute(2)));
        assert_eq!(wired("instrument.mute"), None);
        assert_eq!(wired("bus.0.gain"), None);
        // What the engine has nothing for, by its first word: a new family
        // in the mapping must be wired here or added to this list.
        for p in mapper.params() {
            let family = p.name.split('.').next().unwrap();
            let unwired = ["transport", "surface", "pattern", "macro", "gen"].contains(&family)
                || ["patch.detune", "bus.select"].contains(
                    &p.name
                        .replace(|c: char| c.is_ascii_digit(), "")
                        .replace("..", ".")
                        .as_str(),
                );
            assert_eq!(wired(&p.name).is_none(), unwired, "{}", p.name);
        }
    }
}

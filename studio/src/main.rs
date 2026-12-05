//! `mstudio`: plays Sonomorph's live studio from the Reloop Keypad Pro.
//!
//! ```text
//! MIDI    -> midi::Message -> Profile::decode -> Mapper::handle -> Command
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
//! cargo run --release -- --port bluetooth my_rig.score
//! ```
//!
//! While it plays it serves a debug page (`ui.rs`) on
//! <http://127.0.0.1:7878> (`--ui <port>` for another): the surface, every
//! message and what became of it, and a guided walk through the controls.
//!
//! The device is found by name among the system's MIDI ports (midir: the
//! ALSA sequencer on Linux), so it is the same over USB and over Bluetooth.
//! The profile names the ports to listen on and the ones to light;
//! `--port` takes a part of another name to listen on.

mod snapshots;
mod ui;

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::fmt::Write as _;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::SyncSender;
use std::time::{Duration, Instant};

use midir::{MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};
use mstudio_control::event::{ControlEvent, ControlId};
use mstudio_control::feedback::{Differ, FeedbackOp, Light, Meaning, Motion, Surface};
use mstudio_control::mapping::{Command, Mapper, ParamId};
use mstudio_control::midi::Message;
use mstudio_control::profile::{Encoding, Profile};
use music_theory_core::midi::{MidiNote, OctaveConvention};
use music_theory_core::scale::{Scale, ScalePattern};
use music_theory_core::{NoteName, PitchClass, SpellingPreference};
use sonomorph::advanced::{LiveEvent, LiveOutput, Param, Score, Target, TargetKind};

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

/// The scales the pads can play: the name shown, and the scale itself.
/// The mapping picks a scale by its place here (`scale.type`), so the
/// order is part of the mapping's format: add at the end.
const SCALES: [(&str, ScalePattern); 9] = [
    ("chromatic", ScalePattern::CHROMATIC),
    ("major", ScalePattern::MAJOR),
    ("minor", ScalePattern::NATURAL_MINOR),
    ("pentatonic", ScalePattern::MAJOR_PENTATONIC),
    ("penta minor", ScalePattern::MINOR_PENTATONIC),
    ("dorian", ScalePattern::DORIAN),
    ("mixolydian", ScalePattern::MIXOLYDIAN),
    ("major blues", ScalePattern::MAJOR_BLUES),
    ("minor blues", ScalePattern::MINOR_BLUES),
];
/// The octave of the lowest pad's root: with the root on C, that pad is C3.
const LOWEST_OCTAVE: i8 = 3;

/// The name of a root, 0 for C to 11 for B, as the surface shows it:
/// with a sharp where it needs one.
fn root_name(root: u8) -> NoteName {
    PitchClass::from_semitones(i32::from(root)).spell(SpellingPreference::Sharps)
}

/// The MIDI note of a step of a scale: step 0 is the root, and each run
/// through the scale is an octave higher. `None` past the top of MIDI,
/// where there is no note to play.
fn pitch_of(scale: ScalePattern, root: u8, step: u16) -> Option<f32> {
    let pitch = Scale::new(root_name(root), scale)
        .and_then(|scale| scale.pitch_at(LOWEST_OCTAVE, i32::from(step)))
        .ok()?;
    let note = MidiNote::from_pitch(pitch.to_absolute(), OctaveConvention::MIDDLE_C4).ok()?;
    Some(f32::from(note.number()))
}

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
    /// Which scale the pads play, and from which note: the studio's own.
    Scale,
    /// Which of the rig's instruments the keys play.
    Instrument,
    Root,
}

/// How hard a hit sounds: a name, and how a velocity becomes another.
type Shape = (&'static str, fn(u8) -> u8);
const SHAPES: [Shape; 4] = [
    ("linear", |v| v),
    // Soft hits come out louder; hard ones are hardly changed.
    ("soft", |v| {
        (127.0 * (f32::from(v) / 127.0).powf(0.6)).round() as u8
    }),
    // It takes a hard hit to be loud.
    ("hard", |v| {
        (127.0 * (f32::from(v) / 127.0).powf(1.7)).round().max(1.0) as u8
    }),
    ("fixed", |_| 100),
];

/// The sustain pedal: while it is down, notes let go are held back, and
/// they end together when it comes up. The engine has no pedal of its own.
#[derive(Default)]
struct Sustain {
    down: bool,
    held: Vec<(u8, f32)>,
}

impl Sustain {
    /// The note-off for a note let go, or `None` while the pedal holds it.
    fn release(&mut self, instrument: u8, pitch: f32) -> Option<LiveEvent> {
        if self.down {
            self.held.push((instrument, pitch));
            return None;
        }
        Some(LiveEvent::NoteOff { instrument, pitch })
    }

    /// The pedal goes down or up; up ends every note it held.
    fn pedal(&mut self, down: bool) -> Vec<LiveEvent> {
        self.down = down;
        if down {
            return Vec::new();
        }
        self.held
            .drain(..)
            .map(|(instrument, pitch)| LiveEvent::NoteOff { instrument, pitch })
            .collect()
    }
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

/// What the surface should show: the lights the mapping gives the current
/// mode, a held control in its pressed look, and nothing for a switch the
/// engine has no use for.
fn paint(
    surface: &mut Surface,
    mapper: &Mapper,
    held: &BTreeSet<ControlId>,
    wired: impl Fn(ParamId) -> bool,
    tone: impl Fn(u16) -> Option<Meaning>,
) {
    surface.lights.clear();
    for lit in mapper.lights() {
        if !lit.on || !lit.param.is_none_or(&wired) {
            continue;
        }
        let down = held.contains(&lit.control);
        // A pad that plays a step may have a light of its own (a root).
        let meaning = lit.play.and_then(&tone).unwrap_or(lit.meaning);
        let light = Light {
            meaning: if down {
                lit.pressed.unwrap_or(meaning)
            } else {
                meaning
            },
            // A held control is steady: the hand is on it.
            motion: if down { Motion::Steady } else { lit.motion },
            bright: down || lit.param.is_some(),
        };
        surface.lights.insert(lit.control, light);
    }
}

/// In the snapshots mode, a pad whose slot keeps a sound shows it: the
/// mapping lights every slot as empty.
fn show_kept(
    surface: &mut Surface,
    mapper: &Mapper,
    kept: &snapshots::Snapshots,
    pads: &[ControlId],
) {
    if mapper.modes()[usize::from(mapper.mode())] != "snapshots" {
        return;
    }
    for (slot, pad) in pads.iter().enumerate() {
        if let Some(light) = surface.lights.get_mut(pad).filter(|_| kept.is_full(slot)) {
            light.meaning = Meaning::Playing;
        }
    }
}

/// The place of a parameter name: `instrument.<p>` and `patch.<p>` on the
/// played instrument, `bus.<n>.<p>` on the rig's n-th bus, `master.<p>`;
/// `<p>` a studio parameter or `send.<aux>`. `None` for a name the engine
/// has nothing for (a transport, a pattern, a macro).
fn wire(name: &str, keys: u8, buses: usize, aux: impl Fn(&str) -> Option<u8>) -> Option<Wire> {
    match name {
        "scale.type" => return Some(Wire::Scale),
        "keys.instrument" => return Some(Wire::Instrument),
        "scale.root" => return Some(Wire::Root),
        _ => {}
    }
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
        "lfo1.pitch" => Param::Lfo1Pitch,
        "lfo1.amp" => Param::Lfo1Amp,
        "lfo2.rate" => Param::Lfo2Rate,
        "lfo2.pitch" => Param::Lfo2Pitch,
        "lfo2.cutoff" => Param::Lfo2Cutoff,
        "lfo2.amp" => Param::Lfo2Amp,
        "fattack" => Param::FilterAttack,
        "fdecay" => Param::FilterDecay,
        "fsustain" => Param::FilterSustain,
        "frelease" => Param::FilterRelease,
        "noise" => Param::Noise,
        "pw" => Param::PulseWidth,
        "glide" => Param::Glide,
        _ => return None,
    };
    Some(Wire::Set(target, param))
}

/// Set by Ctrl-C or a request to terminate: the loop sees it within a tick.
static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn stop(_signal: libc::c_int) {
    STOP.store(true, Ordering::Relaxed);
}

/// Whether the sound server's description of an output says Bluetooth.
fn sink_is_bluetooth(described: &str) -> bool {
    described.lines().any(|line| {
        line.contains("bluez")
            && ["device.api", "node.name"]
                .iter()
                .any(|key| line.contains(key))
    })
}

/// Whether the sound goes out over Bluetooth, which delays it enough to
/// spoil playing in time.
///
/// shortcut: asks PipeWire's `wpctl` about the default output, so Linux
/// with PipeWire only, and silence where there is no `wpctl`; ask the
/// engine instead when it can name the transport of the device it opened.
fn bluetooth_audio() -> bool {
    std::process::Command::new("wpctl")
        .args(["inspect", "@DEFAULT_AUDIO_SINK@"])
        .output()
        .is_ok_and(|out| sink_is_bluetooth(&String::from_utf8_lossy(&out.stdout)))
}

/// One queued message: its bytes, and how many of them count.
type Chunk = ([u8; 64], usize);

/// The names of the system's input ports: to find the device, and to see
/// it go and come back.
fn input_names(midi: &MidiInput) -> Vec<String> {
    midi.ports()
        .iter()
        .map(|port| midi.port_name(port).unwrap_or_default())
        .collect()
}

/// Subscribes to the first input port named like one of `wanted`, and
/// queues what it sends. Gives the port's name with the connection.
fn listen(
    wanted: &[String],
    chunks: &SyncSender<Chunk>,
) -> Result<(String, MidiInputConnection<()>), String> {
    let midi = MidiInput::new("mstudio").map_err(|err| format!("no MIDI on this system: {err}"))?;
    let ports = midi.ports();
    let names = input_names(&midi);
    let at = pick(&names, wanted).ok_or_else(|| {
        format!(
            "no MIDI port named like `{}`: is the controller plugged in, or connected? There is: {}",
            wanted.join("` or `"),
            names.join(", ")
        )
    })?;
    let chunks = chunks.clone();
    // On the MIDI library's thread: only queue. A full queue, or a message
    // too long for a chunk (SysEx), is dropped.
    let queue = move |_, message: &[u8], _: &mut ()| {
        let mut bytes = [0_u8; 64];
        if let Some(chunk) = bytes.get_mut(..message.len()) {
            chunk.copy_from_slice(message);
            let _ = chunks.try_send((bytes, message.len()));
        }
    };
    let reading = midi
        .connect(&ports[at], "mstudio in", queue, ())
        .map_err(|err| format!("{}: {err}", names[at]))?;
    Ok((names[at].clone(), reading))
}

/// Connects to the port the device takes its lights on: the first output
/// port named like one of `wanted`.
fn light(wanted: &[String]) -> Result<MidiOutputConnection, String> {
    let midi = MidiOutput::new("mstudio").map_err(|err| err.to_string())?;
    let ports = midi.ports();
    let names: Vec<String> = ports
        .iter()
        .map(|port| midi.port_name(port).unwrap_or_default())
        .collect();
    let at = pick(&names, wanted).ok_or_else(|| {
        format!(
            "the device takes them on a port named like `{}`, and none is there",
            wanted.join("` or `")
        )
    })?;
    midi.connect(&ports[at], "mstudio out")
        .map_err(|err| err.to_string())
}

/// How long the device is left alone after it is asked for its display.
const SETTLE: Duration = Duration::from_millis(200);

/// The tempo a rig starts at, as the engine reads it: its tempo map
/// (`advanced::Score`, Sonomorph 0.2.0) covers the rig's own `tempo`
/// lines and those of the files it includes, placed in time. A rig that
/// does not parse has no tempo; opening it for real reports why.
fn score_tempo(path: &str) -> Option<f32> {
    let score = Score::open(path).ok()?;
    Some(score.bpm_at(0.0) as f32)
}

/// Taps further apart than this start a new count.
const TAP_PAUSE: Duration = Duration::from_secs(2);

/// The tempo tapped, in beats a minute: from the mean gap of the last
/// taps, four gaps at most. `None` until there are two taps.
fn tapped_tempo(taps: &[Instant]) -> Option<f32> {
    let recent = &taps[taps.len().saturating_sub(5)..];
    let (first, last) = (recent.first()?, recent.last()?);
    let gaps = recent.len() - 1;
    (gaps > 0).then(|| 60.0 * gaps as f32 / last.duration_since(*first).as_secs_f32())
}

/// What a device is told when the studio reaches it: that the host wants
/// its display, if its profile says it must be asked, and the tempo, if it
/// has a use for one.
fn greet(out: &mut Option<MidiOutputConnection>, profile: &Profile, tempo: Option<f32>) {
    let Some(out) = out else { return };
    if let Some(display) = profile.display.as_ref().filter(|d| !d.enter.is_empty()) {
        let _ = out.send(&display.enter);
    }
    if let Some(message) = tempo.and_then(|bpm| profile.tempo_message(bpm)) {
        let _ = out.send(&message);
    }
}

/// Tells the debug page what the device was just told to show: a light as
/// the byte the device takes for it (a pad's colour, a button's on or
/// off), a row of the display as its text.
fn mirror(page: &ui::Ui, profile: &Profile, op: &FeedbackOp) {
    match op {
        FeedbackOp::Light { control, .. } => {
            let group = profile.group_of(*control);
            let id = format!("{}:{}", group.name, control.index);
            let mut value = None;
            profile.show(op, |bytes| value = value.or(bytes.get(2).copied()));
            let json = format!(
                "{{\"light\":{{\"id\":{},\"value\":{},\"colour\":{}}}}}",
                ui::js(&id),
                value.unwrap_or(0),
                group.encoding == Encoding::Note
            );
            page.shows(format!("light {id}"), json);
        }
        FeedbackOp::Line { row, text } => {
            let json = format!("{{\"line\":{{\"row\":{row},\"text\":{}}}}}", ui::js(text));
            page.shows(format!("line {row}"), json);
        }
    }
}

/// Tells the device what changed on a surface, at most `budget` changes.
/// With no port to write to, nothing is sent and nothing is forgotten.
fn show(
    out: &mut Option<MidiOutputConnection>,
    profile: &Profile,
    differ: &mut Differ,
    surface: &Surface,
    budget: usize,
) {
    let Some(out) = out else { return };
    differ.flush(surface, budget, |op| {
        profile.show(&op, |bytes| {
            let _ = out.send(bytes);
        });
    });
}

/// Where each of the mapping's parameters lands, `keys` being the played
/// instrument; `None` for one the engine has no use for.
fn wiring(mapper: &Mapper, keys: u8, buses: usize, aux: &[String]) -> Vec<(Option<Wire>, bool)> {
    let aux = |name: &str| aux.iter().position(|a| a == name).map(|at| at as u8);
    mapper
        .params()
        .iter()
        .map(|p| (wire(&p.name, keys, buses, aux), false))
        .collect()
}

/// Which of `names` to open: the first that holds one of `wanted`,
/// whatever the case.
fn pick(names: &[String], wanted: &[String]) -> Option<usize> {
    names.iter().position(|name| {
        let name = name.to_lowercase();
        wanted
            .iter()
            .any(|want| name.contains(&want.to_lowercase()))
    })
}

fn main() -> ExitCode {
    let mut path = concat!(env!("CARGO_MANIFEST_DIR"), "/rig.score").to_owned();
    let mut name = "synth_sequence".to_owned();
    let mut port = None;
    let mut ui_port = "7878".to_owned();
    let mut tempo_asked = String::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let slot = match arg.as_str() {
            "--instrument" => &mut name,
            "--ui" => &mut ui_port,
            "--tempo" => &mut tempo_asked,
            "--port" => port.insert(String::new()),
            _ => {
                path = arg;
                continue;
            }
        };
        let Some(value) = args.next() else {
            eprintln!(
                "usage: mstudio [--port <part of its name>] [--instrument <name>] [--tempo <beats a minute>] [--ui <port>] [rig.score]"
            );
            return ExitCode::from(2);
        };
        *slot = value;
    }
    let profile = Profile::from_toml(PROFILE).expect("the shipped profile loads");
    // The tempo the device is given, for its arpeggiator: the one asked
    // for, or the rig's.
    let mut tempo = tempo_asked.parse().ok().or_else(|| score_tempo(&path));
    let mut mapper = Mapper::from_toml(MAPPING, &profile).expect("the shipped mapping fits it");
    // Where to listen: the port asked for, or the ones the profile names.
    let wanted = port.map_or_else(|| profile.device.inputs.clone(), |port| vec![port]);
    // Messages wait in a queue this thread empties: it wakes on its tick as
    // well as on a message.
    let (chunks, incoming) = std::sync::mpsc::sync_channel(256);
    let (mut port, reading) = match listen(&wanted, &chunks) {
        Ok(found) => found,
        Err(err) => {
            eprintln!("{err}");
            return ExitCode::FAILURE;
        }
    };
    let mut reading = Some(reading);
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
    let instruments = rig.names(TargetKind::Instrument).to_vec();
    let aux_names = rig.names(TargetKind::Aux).to_vec();
    let mut keys = keys;
    let mut wires = wiring(&mapper, keys, buses, &aux_names);
    // The knob that picks the instrument starts on the one being played.
    if let Some(param) = mapper.param("keys.instrument") {
        mapper.sync_param(param, f32::from(keys));
    }
    // An instrument picked while a message is handled, taken up after it.
    let mut picked: Option<u8> = None;
    let late = bluetooth_audio();
    if late {
        eprintln!(
            "the sound goes out over Bluetooth: expect a delay between a pad and its sound. Use wired headphones or speakers to play in time"
        );
    }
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
        "{{\"device\":{},\"status\":\"{:?}\",\"port\":{},\"rig\":{},\"rate\":{},\"instrument\":{},\"instruments\":{},\"buses\":{},\"aux\":{},\"modes\":{},\"mode\":{},\"params\":[{}],\"groups\":[{}],\"bluetooth_audio\":{late}}}",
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
    // The profile says which ports take lights: a transport the device
    // ignores the host on (the Keypad's Bluetooth) is not among them.
    let mut lights = light(&profile.device.outputs)
        .map_err(|err| eprintln!("no lights: {err}"))
        .ok();
    greet(&mut lights, &profile, tempo);
    let mut mix = Mix {
        gain: vec![0.0; buses],
        muted: vec![false; buses],
        solo: vec![false; buses],
    };
    let mut surface = Surface::default();
    let mut differ = Differ::new();
    // The scale the pads play in the modes that bind them to `play`, its
    // root, and the note each sounding step was started with.
    let (mut scale, mut root) = (0_usize, 0_u8);
    let mut sounding: HashMap<u16, (u8, f32)> = HashMap::new();
    // The instrument each key down was started on, to end it there.
    let mut keys_down: HashMap<u8, u8> = HashMap::new();
    let mut sustain = Sustain::default();
    // The keys' channel can be changed on the device: learn it from the notes.
    let mut keys_channel: u8 = 1;
    let mut shape = 0_usize;
    // Whether the device's own arpeggiator runs: its ARP button is 127
    // while on and 0 while off. While it runs, the device latches notes
    // on SUS itself, and turns its navigation knob into the arpeggio's
    // velocity, sending what SHIFT + VEL sends.
    let mut arp_on = false;
    // When TAP was last tapped, for the tempo.
    let mut taps: Vec<Instant> = Vec::new();
    // The controls held down, for their pressed look.
    let mut held: BTreeSet<ControlId> = BTreeSet::new();
    // Sounds kept on the pads, in a file beside the rig.
    let mut kept =
        snapshots::Snapshots::load(std::path::Path::new(&path).with_extension("snapshots"));
    let pads: Vec<ControlId> = (0..snapshots::SLOTS as u8)
        .filter_map(|at| profile.control("pad", at))
        .collect();
    let shift = profile.control("shift", 0);
    paint(
        &mut surface,
        &mapper,
        &held,
        |p| wires[usize::from(p.0)].0.is_some(),
        // The roots of the scale stand out.
        |step| {
            usize::from(step)
                .is_multiple_of(SCALES[scale].1.len())
                .then_some(Meaning::Selected)
        },
    );
    show_kept(&mut surface, &mapper, &kept, &pads);
    // The lights are shown at the top of every turn of the loop, as they
    // look at that moment: a light that blinks is timed here.
    let started = Instant::now();
    // The display, apart from the lights: one row at a time, at the pace
    // the profile gives for the device.
    const TICK: Duration = Duration::from_millis(35);
    let row_every = Duration::from_millis(
        profile
            .display
            .as_ref()
            .map_or(35, |d| u64::from(d.interval_ms)),
    );
    let mut screen = Surface::default();
    let mut screen_differ = Differ::new();
    // What the debug page has been told of both, to tell it only changes.
    let mut page_lights = Differ::new();
    let mut page_screen = Differ::new();
    let mut screen_at = Instant::now() + SETTLE;
    // The last parameter moved, and where to.
    let mut moved = (String::new(), String::new());

    // Seeing the device go and come back: the port list is read once a
    // second, and four times a second while the device is away.
    let watch = MidiInput::new("mstudio watch").ok();
    let mut watched_at = Instant::now();
    // SAFETY: the handler only stores to an atomic, which a signal handler
    // may do.
    unsafe {
        libc::signal(libc::SIGINT, stop as *const () as libc::sighandler_t);
        libc::signal(libc::SIGTERM, stop as *const () as libc::sighandler_t);
    }
    let mut framer = Framer::default();
    loop {
        if STOP.load(Ordering::Relaxed) {
            // Nothing held or sustained is left sounding; the display's
            // blanking below gives the releases time to end.
            if rig.send(LiveEvent::AllNotesOff).is_err() {
                eprintln!("could not silence the engine: the queue is full");
            }
            println!("all notes off: stopping");
            // Leave the surface dark: every light out, the display blank.
            surface.lights.clear();
            show(&mut lights, &profile, &mut differ, &surface, usize::MAX);
            let rows = profile.display.as_ref().map_or(0, |d| d.rows);
            screen.lines = vec![String::new(); usize::from(rows)];
            for _ in 0..rows {
                show(&mut lights, &profile, &mut screen_differ, &screen, 1);
                std::thread::sleep(row_every);
            }
            // Give the device its display back.
            if let (Some(out), Some(display)) = (&mut lights, &profile.display) {
                if !display.leave.is_empty() {
                    let _ = out.send(&display.leave);
                }
            }
            return ExitCode::SUCCESS;
        }
        let now = surface.at(started.elapsed().as_millis() as u64);
        show(&mut lights, &profile, &mut differ, &now, usize::MAX);
        // An instrument was picked: the keys and the instrument's controls
        // follow it; notes already sounding end where they started.
        if let Some(at) = picked.take() {
            keys = at;
            name = instruments[usize::from(at)].clone();
            wires = wiring(&mapper, keys, buses, &aux_names);
            if let Some(param) = mapper.param("keys.instrument") {
                mapper.sync_param(param, f32::from(at));
            }
            moved = ("instrument".to_owned(), name.clone());
        }
        let mode = &mapper.modes()[usize::from(mapper.mode())];
        screen.lines = vec![mode.clone(), name.clone(), moved.0.clone(), moved.1.clone()];
        if let Some(page) = &page {
            page_lights.flush(&now, usize::MAX, |op| mirror(page, &profile, &op));
            page_screen.flush(&screen, usize::MAX, |op| mirror(page, &profile, &op));
        }
        if Instant::now() >= screen_at + row_every {
            show(&mut lights, &profile, &mut screen_differ, &screen, 1);
            screen_at = Instant::now();
        }
        let every = Duration::from_millis(if reading.is_some() { 1000 } else { 250 });
        if let Some(watch) = watch.as_ref().filter(|_| watched_at.elapsed() >= every) {
            watched_at = Instant::now();
            let names = input_names(watch);
            let there = pick(&names, &wanted).map(|at| names[at].as_str());
            if reading.is_some() && there != Some(port.as_str()) {
                // Gone, or back under another number before it was seen
                // to go: either way what was subscribed to is dead.
                reading = None;
                lights = None;
                eprintln!("{port}: the device is gone; waiting for it");
                // Its keys can no longer be let go: let go of them all.
                let _ = rig.send(LiveEvent::AllNotesOff);
                sustain = Sustain::default();
                keys_down.clear();
                sounding.clear();
                println!("all notes off: the device is gone");
                if let Some(page) = &page {
                    page.emit("{\"device\":\"gone\"}");
                }
            }
            if reading.is_none() && there.is_some() {
                if let Ok((name, back)) = listen(&wanted, &chunks) {
                    port = name;
                    reading = Some(back);
                    lights = light(&profile.device.outputs).ok();
                    greet(&mut lights, &profile, tempo);
                    screen_at = Instant::now() + SETTLE;
                    // The device forgot what it showed: tell it all again.
                    differ.invalidate();
                    screen_differ.invalidate();
                    eprintln!("{port}: the device is back");
                    if let Some(page) = &page {
                        page.emit("{\"device\":\"back\"}");
                    }
                }
            }
        }
        let Ok((bytes, read)) = incoming.recv_timeout(TICK) else {
            continue;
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
            let events = if let Some(control) = profile.decode(&message) {
                // A control of the surface: the mapping says what it does.
                let id = control.control();
                let _ = write!(
                    trace,
                    ",\"group\":{},\"index\":{},\"control\":{}",
                    ui::js(&profile.group_of(id).name),
                    id.index,
                    ui::js(&format!("{control:?}"))
                );
                match control {
                    ControlEvent::Pressed { .. } => drop(held.insert(id)),
                    ControlEvent::Released { .. } => drop(held.remove(&id)),
                    _ => {}
                }
                let group = profile.group_of(id).name.as_str();
                if group == "arp" {
                    arp_on = matches!(control, ControlEvent::Pressed { .. });
                    moved = (
                        "arp".to_owned(),
                        if arp_on { "on" } else { "off" }.to_owned(),
                    );
                }
                // The device's arpeggio velocity, not SHIFT + VEL: the device's.
                let command = if group == "velocity" && arp_on {
                    None
                } else {
                    mapper.handle_at(&control, started.elapsed().as_millis() as u64)
                };
                if let Some(command) = command {
                    let _ = write!(trace, ",\"command\":{}", ui::js(&format!("{command:?}")));
                }
                // A command can bring others: a sound recalled moves many
                // parameters, each as if a control had.
                let mut queue: VecDeque<Command> = command.into_iter().collect();
                let mut events = Vec::new();
                let mut recalled = None;
                while let Some(command) = queue.pop_front() {
                    let event = match Some(command) {
                        Some(Command::Trigger { slot, velocity }) if !kit.is_empty() => {
                            let (instrument, pitch) = kit[usize::from(slot) % kit.len()];
                            Some(LiveEvent::NoteOn {
                                instrument,
                                pitch,
                                velocity: SHAPES[shape].1(velocity),
                            })
                        }
                        Some(Command::Release { slot }) if !kit.is_empty() => {
                            let (instrument, pitch) = kit[usize::from(slot) % kit.len()];
                            Some(LiveEvent::NoteOff { instrument, pitch })
                        }
                        Some(Command::Play { step, velocity }) => {
                            pitch_of(SCALES[scale].1, root, step).map(|pitch| {
                                sounding.insert(step, (keys, pitch));
                                LiveEvent::NoteOn {
                                    instrument: keys,
                                    pitch,
                                    velocity: SHAPES[shape].1(velocity),
                                }
                            })
                        }
                        // Released at the pitch it was started with, whatever
                        // the scale has become since.
                        Some(Command::Stop { step }) => sounding
                            .remove(&step)
                            .and_then(|(instrument, pitch)| sustain.release(instrument, pitch)),
                        // A fader that has not reached its parameter yet: show
                        // where the parameter stands, and which way to go.
                        Some(Command::Approach { param, above }) => {
                            let p = &mapper.params()[usize::from(param.0)];
                            let way = if above { "down" } else { "up" };
                            moved = (p.name.clone(), format!("{:.2} go {way}", p.value));
                            let _ = write!(trace, ",\"param\":{}", ui::js(&p.name));
                            None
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
                                Some(Wire::Instrument) => {
                                    let at = (value.max(0.0) as usize).min(instruments.len() - 1);
                                    picked = Some(at as u8);
                                    None
                                }
                                Some(wire @ (Wire::Scale | Wire::Root)) => {
                                    match wire {
                                        Wire::Scale => {
                                            scale = (value as usize).min(SCALES.len() - 1)
                                        }
                                        _ => root = (value as u8).min(11),
                                    }
                                    moved = (
                                        "scale".to_owned(),
                                        format!("{} {}", root_name(root), SCALES[scale].0),
                                    );
                                    None
                                }
                                Some(wire @ (Wire::Mute(bus) | Wire::Solo(bus))) => {
                                    let switches = match wire {
                                        Wire::Mute(_) => &mut mix.muted,
                                        _ => &mut mix.solo,
                                    };
                                    switches[usize::from(bus)] = value != 0.0;
                                    // Either moves other buses too: tell them all.
                                    let levels: Vec<f32> =
                                        (0..buses).map(|b| mix.level(b)).collect();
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
                            let called = mapper.actions()[usize::from(action.0)].clone();
                            let _ = write!(trace, ",\"action\":{}", ui::js(&called));
                            let slot = called
                                .strip_prefix("snapshot.")
                                .and_then(|n| n.parse::<usize>().ok())
                                .and_then(|n| n.checked_sub(1));
                            if called == "velocity.shape" {
                                shape = (shape + 1) % SHAPES.len();
                                moved = ("velocity".to_owned(), SHAPES[shape].0.to_owned());
                            } else if called == "transport.tap" {
                                // Tap tempo, for the device's arpeggiator.
                                let now = Instant::now();
                                if taps.last().is_some_and(|last| now - *last > TAP_PAUSE) {
                                    taps.clear();
                                }
                                taps.push(now);
                                if let Some(bpm) = tapped_tempo(&taps) {
                                    tempo = Some(bpm);
                                    let told = profile.tempo_message(bpm);
                                    if let (Some(out), Some(message)) = (&mut lights, &told) {
                                        let _ = out.send(message);
                                    }
                                    moved = ("tempo".to_owned(), format!("{bpm:.0}"));
                                    let _ = write!(trace, ",\"engine\":\"tempo {bpm:.0}\"");
                                }
                            } else if called == "snapshot.clear" {
                                // Every sound at once: only with SHIFT held.
                                let shifted = shift.is_some_and(|shift| held.contains(&shift));
                                moved = ("sound".to_owned(), "SHIFT + Stop clears".to_owned());
                                if shifted {
                                    if let Err(error) = kept.clear() {
                                        eprintln!(
                                            "the slots are cleared, but not written: {error}"
                                        );
                                    }
                                    moved.1 = "all cleared".to_owned();
                                }
                            } else if let Some(slot) = slot {
                                // An empty slot keeps the sound; a full one
                                // brings it back, unless SHIFT says keep over it.
                                let over = shift.is_some_and(|shift| held.contains(&shift));
                                if !kept.is_full(slot) || over {
                                    if let Err(error) = kept.store(slot, &mapper) {
                                        eprintln!("the sound is kept, but not written: {error}");
                                    }
                                    moved = ("sound".to_owned(), format!("kept in {}", slot + 1));
                                } else {
                                    let instrument = mapper.param("keys.instrument");
                                    let moves = kept.recall(slot, &mut mapper);
                                    // The instrument first, at once: the
                                    // settings that follow are its own.
                                    let at =
                                        instrument.map(|p| mapper.params()[usize::from(p.0)].value);
                                    let at = at.map_or(keys, |v| {
                                        (v.max(0.0) as usize).min(instruments.len() - 1) as u8
                                    });
                                    if at != keys {
                                        keys = at;
                                        name = instruments[usize::from(at)].clone();
                                        wires = wiring(&mapper, keys, buses, &aux_names);
                                    }
                                    queue.extend(moves.into_iter().filter(|m| {
                                        !matches!(m, Command::SetParam { param, .. } if Some(*param) == instrument)
                                    }));
                                    recalled = Some(slot);
                                }
                            } else {
                                println!("`{called}` is not written yet");
                            }
                            None
                        }
                        _ => None,
                    };
                    events.extend(event);
                }
                if let Some(slot) = recalled {
                    moved = ("sound".to_owned(), format!("from {}", slot + 1));
                }
                paint(
                    &mut surface,
                    &mapper,
                    &held,
                    |p| wires[usize::from(p.0)].0.is_some(),
                    // The roots of the scale stand out.
                    |step| {
                        usize::from(step)
                            .is_multiple_of(SCALES[scale].1.len())
                            .then_some(Meaning::Selected)
                    },
                );
                show_kept(&mut surface, &mapper, &kept, &pads);
                events
            } else {
                // Not the surface's: the keys and the wheels, played as they are.
                Vec::from_iter(match message {
                    Message::NoteOn {
                        channel,
                        note,
                        velocity,
                    } if velocity > 0 => {
                        keys_channel = channel;
                        keys_down.insert(note, keys);
                        Some(LiveEvent::NoteOn {
                            instrument: keys,
                            pitch: f32::from(note),
                            velocity: SHAPES[shape].1(velocity),
                        })
                    }
                    Message::NoteOn { note, .. } | Message::NoteOff { note, .. } => {
                        let instrument = keys_down.remove(&note).unwrap_or(keys);
                        sustain.release(instrument, f32::from(note))
                    }
                    // The SUS button: the sustain controller, on the keys' channel.
                    Message::ControlChange {
                        controller: 64,
                        value,
                        ..
                    } => {
                        // With the arpeggiator on, SUS latches it in the
                        // device: hold nothing more here. Letting go still
                        // ends what was held before.
                        let down = value >= 64 && !arp_on;
                        for event in sustain.pedal(down) {
                            let _ = rig.send(event);
                        }
                        let state = if sustain.down { "on" } else { "off" };
                        moved = ("sustain".to_owned(), state.to_owned());
                        trace.push_str(",\"engine\":\"sustain\"");
                        None
                    }
                    // The modulation wheel opens the filter three octaves. Only
                    // on the keys' channel: the state dump carries controller 1
                    // on the strips' channels.
                    Message::ControlChange {
                        channel,
                        controller: 1,
                        value,
                    } if channel == keys_channel => Some(LiveEvent::Set {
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
                })
            };
            for event in events {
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
    fn a_bluetooth_output_is_told_from_a_wired_one() {
        let wired = "    device.api = \"alsa\"\n  * node.name = \"alsa_output.pci-0000_c4_00.6.HiFi__Speaker__sink\"";
        let headset = "    device.api = \"bluez5\"\n  * node.name = \"bluez_output.AA_BB_CC.1\"\n    node.description = \"Headset\"";
        assert!(!sink_is_bluetooth(wired));
        assert!(sink_is_bluetooth(headset));
        // The word alone, in a name someone chose, is not the transport.
        assert!(!sink_is_bluetooth("    node.description = \"not bluez\""));
    }

    #[test]
    fn a_step_of_a_scale_is_a_note_an_octave_higher_each_time_round() {
        let scale = |name: &str| SCALES.iter().find(|s| s.0 == name).unwrap().1;
        let notes = |name, root, steps: std::ops::Range<u16>| {
            steps
                .map(|step| pitch_of(scale(name), root, step).map(|pitch| pitch as u8))
                .collect::<Option<Vec<_>>>()
                .expect("within MIDI")
        };
        // C major from C3: the white keys, and C4 on the eighth pad.
        assert_eq!(notes("major", 0, 0..8), [48, 50, 52, 53, 55, 57, 59, 60]);
        // A minor pentatonic, five notes a turn.
        assert_eq!(notes("penta minor", 9, 0..7), [57, 60, 62, 64, 67, 69, 72]);
        // Sixteen chromatic pads are sixteen semitones.
        assert_eq!(notes("chromatic", 0, 14..16), [62, 63]);
        // Past the top of MIDI there is no note: B from B3, seven octaves up.
        assert_eq!(pitch_of(scale("chromatic"), 11, 12 * 6), None);
        assert_eq!(pitch_of(scale("chromatic"), 11, 12 * 5 + 8), Some(127.0));
    }

    /// The scales are the library's; the semitones the pads have always
    /// played are kept here so that a change of pin cannot move a pad.
    #[test]
    fn the_scales_are_the_ones_the_mapping_numbers() {
        let semitones: [(&str, &[u8]); 9] = [
            ("chromatic", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]),
            ("major", &[0, 2, 4, 5, 7, 9, 11]),
            ("minor", &[0, 2, 3, 5, 7, 8, 10]),
            ("pentatonic", &[0, 2, 4, 7, 9]),
            ("penta minor", &[0, 3, 5, 7, 10]),
            ("dorian", &[0, 2, 3, 5, 7, 9, 10]),
            ("mixolydian", &[0, 2, 4, 5, 7, 9, 10]),
            ("major blues", &[0, 2, 3, 4, 7, 9]),
            ("minor blues", &[0, 3, 5, 6, 7, 10]),
        ];
        for ((name, scale), (expected_name, expected)) in SCALES.iter().zip(semitones) {
            assert_eq!(*name, expected_name);
            assert_eq!(scale.len(), expected.len(), "{name}");
            for root in 0..12 {
                for (step, above) in expected.iter().enumerate() {
                    assert_eq!(
                        pitch_of(*scale, root, step as u16),
                        Some(f32::from(48 + root + above)),
                        "{name} on {root}, step {step}"
                    );
                }
            }
        }
        let roots: Vec<String> = (0..12).map(|root| root_name(root).to_string()).collect();
        assert_eq!(
            roots,
            ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]
        );
    }

    #[test]
    fn a_rigs_starting_tempo_is_found_even_in_an_include() {
        let dir = std::env::temp_dir().join(format!("mstudio-tempo-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let write = |name: &str, text: &str| {
            let path = dir.join(name);
            std::fs::write(&path, text).unwrap();
            path.to_str().unwrap().to_owned()
        };
        let own = write("own.score", "score 1\ntitle Rig\ntempo 0 114\nseed 1\n");
        assert_eq!(score_tempo(&own), Some(114.0));
        let later = write("later.score", "score 1\ntempo 0 96.5\ntempo 8 120\n");
        assert_eq!(
            score_tempo(&later),
            Some(96.5),
            "the first, not a later one"
        );
        write("band.inc", "tempo 0 90\ninst keys synth\n");
        let included = write("included.score", "score 1\ninclude band.inc\n");
        assert_eq!(
            score_tempo(&included),
            Some(90.0),
            "set in a file it includes"
        );
        let none = write("none.score", "score 1\n# tempo 0 90\ntitle no tempo\n");
        assert_eq!(score_tempo(&none), Some(120.0), "the engine's default");
        let broken = write("broken.score", "tempo\n");
        assert_eq!(score_tempo(&broken), None, "a rig that does not parse");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The live engine is the renderer: the rev in Cargo.toml is the
    /// `SONOMORPH_REV` the renders are made with (../mise.toml).
    #[test]
    fn the_live_engine_is_pinned_to_the_renderers_commit() {
        let quoted = |text: &str, key: &str| -> String {
            text.lines()
                .find_map(|line| {
                    let rest = line.trim().strip_prefix(key)?.trim().strip_prefix('=')?;
                    Some(rest.trim().trim_matches('"').to_owned())
                })
                .unwrap_or_else(|| panic!("no `{key} = ...` line"))
        };
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
        let mise = std::fs::read_to_string(format!("{root}/mise.toml")).unwrap();
        let cargo = std::fs::read_to_string(format!("{root}/studio/Cargo.toml")).unwrap();
        let sonomorph = cargo
            .split("[dependencies.sonomorph]")
            .nth(1)
            .expect("a sonomorph dependency");
        assert_eq!(quoted(sonomorph, "rev"), quoted(&mise, "SONOMORPH_REV"));
    }

    #[test]
    fn regular_taps_give_their_tempo_and_one_tap_gives_none() {
        let start = Instant::now();
        let at = |ms: &[u64]| -> Vec<Instant> {
            ms.iter()
                .map(|ms| start + Duration::from_millis(*ms))
                .collect()
        };
        assert_eq!(tapped_tempo(&at(&[0])), None);
        assert_eq!(tapped_tempo(&[]), None);
        // Half a second apart is 120; three taps a second apart, 60.
        assert_eq!(tapped_tempo(&at(&[0, 500])), Some(120.0));
        assert_eq!(tapped_tempo(&at(&[0, 1000, 2000])), Some(60.0));
        // Only the last four gaps count: an old, slow start is forgotten.
        assert_eq!(
            tapped_tempo(&at(&[0, 1900, 2400, 2900, 3400, 3900])),
            Some(120.0)
        );
    }

    #[test]
    fn the_pedal_holds_notes_let_go_and_ends_them_together() {
        let mut pedal = Sustain::default();
        // Up: a note let go ends at once.
        assert!(pedal.release(3, 60.0).is_some());
        // Down: three notes let go are held.
        assert!(pedal.pedal(true).is_empty());
        for pitch in [60.0, 64.0, 67.0] {
            assert_eq!(pedal.release(3, pitch), None);
        }
        // Up again: they end together, and only once.
        let ended = pedal.pedal(false);
        assert_eq!(ended.len(), 3);
        assert_eq!(
            ended[2],
            LiveEvent::NoteOff {
                instrument: 3,
                pitch: 67.0
            }
        );
        assert!(pedal.pedal(false).is_empty());
    }

    #[test]
    fn a_shape_keeps_a_velocity_between_1_and_127_and_in_order() {
        for (name, shape) in SHAPES {
            let out: Vec<u8> = (1..=127).map(shape).collect();
            assert!(out.iter().all(|v| (1..=127).contains(v)), "{name}");
            assert!(out.windows(2).all(|w| w[0] <= w[1]), "{name} goes down");
        }
        let at = |name: &str, v| SHAPES.iter().find(|s| s.0 == name).unwrap().1(v);
        assert_eq!(
            [at("linear", 40), at("fixed", 40), at("fixed", 127)],
            [40, 100, 100]
        );
        // A soft hit of 40 is louder in soft, quieter in hard.
        assert!(at("soft", 40) > 40 && at("hard", 40) < 40);
        assert_eq!([at("soft", 127), at("hard", 127)], [127, 127]);
    }

    #[test]
    fn the_instruments_controls_follow_the_instrument_played() {
        let profile = Profile::from_toml(PROFILE).unwrap();
        let mapper = Mapper::from_toml(MAPPING, &profile).unwrap();
        let aux = ["hall".to_owned(), "echo".to_owned()];
        let at = |keys| {
            let wires = wiring(&mapper, keys, 6, &aux);
            wires[usize::from(mapper.param("instrument.cutoff").unwrap().0)].0
        };
        assert_eq!(at(3), Some(Wire::Set(Target::Instrument(3), Param::Cutoff)));
        assert_eq!(at(9), Some(Wire::Set(Target::Instrument(9), Param::Cutoff)));
        let pick = mapper.param("keys.instrument").unwrap();
        assert_eq!(
            wiring(&mapper, 9, 6, &aux)[usize::from(pick.0)].0,
            Some(Wire::Instrument)
        );
    }

    #[test]
    fn a_port_is_found_by_a_part_of_its_name_whatever_the_case() {
        let names = [
            "Midi Through:Midi Through Port-0 14:0".to_owned(),
            "Keypad Pro:Keypad Pro MIDI 1 24:0".to_owned(),
            "KEYPAD MIDI:KEYPAD MIDI Bluetooth 128:0".to_owned(),
        ];
        let pick = |wanted: &[&str]| {
            let wanted: Vec<String> = wanted.iter().map(|w| (*w).to_owned()).collect();
            super::pick(&names, &wanted)
        };
        // The shipped profile's lists: listen on either, light over USB.
        assert_eq!(pick(&["Keypad Pro", "KEYPAD MIDI Bluetooth"]), Some(1));
        assert_eq!(pick(&["bluetooth"]), Some(2));
        assert_eq!(pick(&["launchpad"]), None);
        assert_eq!(pick(&[]), None);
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

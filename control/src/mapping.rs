//! What the controls do, as data: a mapping file binds a profile's
//! controls to semantic commands, per mode.
//!
//! The mapper knows nothing about MIDI and nothing about audio. It turns a
//! [`ControlEvent`] into a [`Command`] the application carries out, and it
//! owns the one piece of state a mapping needs: the current value of every
//! parameter an endless encoder or a toggle moves.

use std::collections::{HashMap, HashSet};

use serde::Deserialize;

use crate::event::{ControlEvent, ControlId};
use crate::feedback::{Meaning, Motion};
use crate::profile::{Encoding, Profile};

/// A parameter of the application, by its place in [`Mapper::params`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ParamId(pub u16);

/// A named thing to do (`transport.play`), by its place in
/// [`Mapper::actions`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ActionId(pub u16);

/// What the application is asked to do. `Copy`, with no heap behind it: a
/// command can cross a bounded queue to an audio thread as it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command {
    /// Start slot `slot` (a sample, a note, a pattern: the mode decides).
    Trigger {
        slot: u16,
        velocity: u8,
    },
    /// Pressure on a slot that is sounding.
    Pressure {
        slot: u16,
        value: u8,
    },
    Release {
        slot: u16,
    },
    /// Sound step `step` of whatever the application plays in steps (a
    /// scale): the lowest is 0.
    Play {
        step: u16,
        velocity: u8,
    },
    Stop {
        step: u16,
    },
    /// A fader or knob is being moved but has not reached its parameter's
    /// value yet, so it changes nothing: it stands above it, or below.
    Approach {
        param: ParamId,
        above: bool,
    },
    /// A parameter's new value, in its own unit.
    SetParam {
        param: ParamId,
        value: f32,
    },
    Invoke {
        action: ActionId,
    },
    /// The surface changed mode: the feedback should be redrawn.
    Mode {
        mode: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Pads and keys: press, squeeze and release a slot.
    Trigger,
    /// Pads and keys: play a step, the control's place in its group
    /// counted from `slot`.
    Play,
    /// A fader or knob with ends: its position is the value.
    Set,
    /// An endless encoder: each step moves the value by `step`.
    Nudge,
    /// A button: each press flips the value between `min` and `max`.
    Toggle,
    /// A button: each press asks for the named action.
    Invoke,
    /// A button: each press enters the named mode.
    Mode,
}

/// The light a binding gives its control: one of the feedback's meanings,
/// or `tint`, a colour of its own for each control of the group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Look {
    Playing,
    Selected,
    Pending,
    Muted,
    Design,
    Focus,
    Tint,
}

impl Look {
    fn meaning(self, control: ControlId) -> Meaning {
        match self {
            Look::Playing => Meaning::Playing,
            Look::Selected => Meaning::Selected,
            Look::Pending => Meaning::Pending,
            Look::Muted => Meaning::Muted,
            Look::Design => Meaning::Design,
            Look::Focus => Meaning::Focus,
            Look::Tint => Meaning::Tint(control.index),
        }
    }
}

/// A binding's light, its look while held, and how it moves.
type Lighting = (Look, Option<Look>, Motion);

/// A control the current mode lights.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lit {
    pub control: ControlId,
    pub meaning: Meaning,
    /// What it shows while it is held, if not the same light brighter.
    pub pressed: Option<Meaning>,
    /// Steady, or blinking slowly or fast.
    pub motion: Motion,
    /// The step it plays, for a control bound to `play`.
    pub play: Option<u16>,
    /// A toggle's parameter: the light is the switch's, on while it is.
    pub param: Option<ParamId>,
    /// Whether it is lit now: a toggle that is on, or anything else.
    pub on: bool,
}

/// What a fader or a knob with ends does when it is first moved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Takeover {
    /// The parameter jumps to wherever the control stands.
    #[default]
    Jump,
    /// The control moves nothing until it reaches the parameter's value,
    /// or crosses it; from then on it has hold of it.
    Pickup,
}

/// What shift held makes of a step, or of a fader's move.
const FINE: f32 = 0.25;

/// Where an absolute control last stood, in the unit of the parameter it
/// was moving, and whether it had hold of it.
#[derive(Debug, Clone, Copy)]
struct Grip {
    param: ParamId,
    at: f32,
    holds: bool,
}

/// When a button's binding fires.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gesture {
    /// As it is pressed.
    #[default]
    Press,
    /// When it is let go before the mapping's `hold_ms`.
    Tap,
    /// When it is kept down: a `mode` binding then lasts as long as the
    /// button is held, and the mode before comes back when it is let go.
    /// Any other action fires when it is let go after `hold_ms`.
    Hold,
}

/// One binding, as the file writes it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bind {
    /// A control group of the profile.
    pub control: String,
    /// One control of the group, from 0; without it, the whole group.
    pub index: Option<u8>,
    pub action: Action,
    /// A parameter, an action or a mode. `{n}` becomes the control's place
    /// in its group, from 1: `strip.{n}.gain`.
    #[serde(default)]
    pub target: String,
    /// `trigger`: the first control's slot.
    #[serde(default)]
    pub slot: u16,
    #[serde(default)]
    pub min: f32,
    #[serde(default = "one")]
    pub max: f32,
    /// `nudge`: the value of one encoder step.
    pub step: Option<f32>,
    /// Where the value starts; `min` without it.
    pub default: Option<f32>,
    /// `nudge`: a control of the profile, at the same place in its group,
    /// that makes each step `fast` times larger while it is held (an
    /// encoder's own push button).
    pub fast_while: Option<String>,
    /// How many times larger; 4 without it.
    pub fast: Option<f32>,
    /// `nudge`: a control, at the same place in its group, that puts the
    /// parameter back to its default when pressed with the mapping's
    /// `shift` held.
    pub reset_on: Option<String>,
    /// The control's light in this mode; without it the control is dark.
    /// A toggle's is lit while the toggle is on.
    pub light: Option<Look>,
    /// The light while the control is held; without it, `light` brighter.
    pub pressed: Option<Look>,
    /// How the light moves: `steady` without it, `pulse` for a slow blink,
    /// `blink` for a fast one.
    #[serde(default)]
    pub motion: Motion,
    /// `toggle`, `invoke` and `mode`: on a press (default), a tap or a
    /// hold. A button may have a tap and a hold binding in one mode.
    #[serde(default)]
    pub on: Gesture,
    /// `set` and `nudge`: the control works the other way round. A fader
    /// at the top gives `min`; an encoder turned clockwise goes down.
    #[serde(default)]
    pub reversed: bool,
}

fn one() -> f32 {
    1.0
}

fn hold_ms() -> u64 {
    400
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ModeFile {
    name: String,
    /// Another mode whose bindings this one starts from: a page of a mode
    /// shares its pads and knobs, and binds its own encoders.
    base: Option<String>,
    #[serde(default)]
    bind: Vec<Bind>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    /// The device this mapping is for: must be the profile's name.
    device: String,
    start_mode: String,
    /// The control that is held to reach a second layer, if any.
    shift: Option<String>,
    #[serde(default)]
    takeover: Takeover,
    /// How long a button is held before it is a hold, in milliseconds.
    #[serde(default = "hold_ms")]
    hold_ms: u64,
    /// Bindings that hold in every mode, unless the mode rebinds the control.
    #[serde(default)]
    global: Vec<Bind>,
    mode: Vec<ModeFile>,
}

/// A parameter a mapping moves.
#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub name: String,
    pub min: f32,
    pub max: f32,
    pub value: f32,
    /// Where it started, and returns to when reset.
    pub default: f32,
}

#[derive(Debug, Clone, Copy)]
enum Bound {
    Trigger {
        slot: u16,
    },
    Play {
        step: u16,
    },
    Set {
        param: ParamId,
        reversed: bool,
    },
    Nudge {
        param: ParamId,
        step: f32,
        /// The control that, held, multiplies the step by this much.
        fast: Option<(ControlId, f32)>,
    },
    Toggle {
        param: ParamId,
    },
    Invoke {
        action: ActionId,
    },
    Mode {
        mode: u8,
    },
}

#[derive(Debug)]
pub enum MappingError {
    Toml(toml::de::Error),
    /// A binding that cannot be: the message says which and why.
    Bind(String),
}

impl std::fmt::Display for MappingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MappingError::Toml(e) => write!(f, "{e}"),
            MappingError::Bind(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for MappingError {}

/// A mapping, bound to a profile and ready to run.
#[derive(Debug, Clone)]
pub struct Mapper {
    modes: Vec<String>,
    mode: u8,
    params: Vec<Param>,
    actions: Vec<String>,
    /// `binds[mode]`, the mode's own over the global ones.
    binds: Vec<HashMap<ControlId, Bound>>,
    /// `looks[mode]`: the light of each control that has one.
    looks: Vec<HashMap<ControlId, Lighting>>,
    /// `resets[mode]`: the controls that, pressed with `shift` held, put a
    /// parameter back to its default.
    resets: Vec<HashMap<ControlId, ParamId>>,
    shift: Option<ControlId>,
    /// The controls held down now.
    held: HashSet<ControlId>,
    takeover: Takeover,
    grips: HashMap<ControlId, Grip>,
    /// `taps[mode]` and `holds[mode]`: what a button does when tapped, and
    /// when held, where the mode says so.
    taps: Vec<HashMap<ControlId, Bound>>,
    holds: Vec<HashMap<ControlId, Bound>>,
    hold_ms: u64,
    /// When each button with a tap or a hold was pressed, in milliseconds.
    pressed_at: HashMap<ControlId, u64>,
    /// The button holding a mode open, and the mode to return to.
    back: Option<(ControlId, u8)>,
}

impl Mapper {
    /// Reads a mapping against the profile it is for. Every name is
    /// resolved here, so a typo is an error at load and never a silent
    /// control at a concert.
    pub fn from_toml(text: &str, profile: &Profile) -> Result<Self, MappingError> {
        let file: File = toml::from_str(text).map_err(MappingError::Toml)?;
        let err = |why: String| Err(MappingError::Bind(why));
        if file.device != profile.device.name {
            return err(format!(
                "this mapping is for `{}`, the profile is `{}`",
                file.device, profile.device.name
            ));
        }
        if file.mode.is_empty() || file.mode.len() > 255 {
            return err("a mapping needs 1 to 255 modes".into());
        }
        let modes: Vec<String> = file.mode.iter().map(|m| m.name.clone()).collect();
        let mode_of = |name: &str| modes.iter().position(|m| m == name);
        let Some(start) = mode_of(&file.start_mode) else {
            return err(format!("start_mode `{}` is not a mode", file.start_mode));
        };
        let mut params: Vec<Param> = Vec::new();
        let mut actions: Vec<String> = Vec::new();
        let mut binds = Vec::new();
        let (mut taps, mut holds) = (Vec::new(), Vec::new());
        let mut looks = Vec::new();
        let mut resets = Vec::new();
        let shift = match &file.shift {
            Some(name) => match profile.control(name, 0) {
                Some(control) => Some(control),
                None => return err(format!("shift: `{name}` is not a control")),
            },
            None => None,
        };
        for (mi, mode) in file.mode.iter().enumerate() {
            if modes[..mi].contains(&mode.name) {
                return err(format!("mode `{}` is declared twice", mode.name));
            }
            let mut table: HashMap<ControlId, Bound> = HashMap::new();
            let mut tapped: HashMap<ControlId, Bound> = HashMap::new();
            let mut held: HashMap<ControlId, Bound> = HashMap::new();
            let mut lit: HashMap<ControlId, Lighting> = HashMap::new();
            let mut reset: HashMap<ControlId, ParamId> = HashMap::new();
            // Global first, then the mode it builds on, then its own; a later
            // layer may replace an earlier one, and within one layer a
            // control is bound once.
            let mut layers = vec![("global", &file.global)];
            if let Some(base) = &mode.base {
                let Some(under) = file.mode.iter().find(|m| &m.name == base) else {
                    return err(format!("mode `{}`: base `{base}` is not a mode", mode.name));
                };
                if under.base.is_some() || under.name == mode.name {
                    return err(format!(
                        "mode `{}`: base `{base}` builds on another mode itself",
                        mode.name
                    ));
                }
                layers.push((base.as_str(), &under.bind));
            }
            layers.push((mode.name.as_str(), &mode.bind));
            let mut layer_of: HashMap<ControlId, usize> = HashMap::new();
            for (depth, (layer, list)) in layers.into_iter().enumerate() {
                let mut seen: Vec<(ControlId, Gesture)> = Vec::new();
                for bind in list {
                    let wher = format!("{layer}: `{}`", bind.control);
                    let Some(first) = profile.control(&bind.control, 0) else {
                        return err(format!(
                            "{wher} is not a control of {}",
                            profile.device.name
                        ));
                    };
                    let group = profile.group_of(first);
                    let fits = match bind.action {
                        Action::Trigger => {
                            matches!(group.encoding, Encoding::Note | Encoding::Button)
                        }
                        Action::Play => {
                            matches!(group.encoding, Encoding::Note | Encoding::Button)
                        }
                        Action::Set => group.encoding == Encoding::Absolute,
                        Action::Nudge => matches!(
                            group.encoding,
                            Encoding::RelativeTwosComplement
                                | Encoding::RelativeSignedBit
                                | Encoding::RelativeBinaryOffset
                                | Encoding::RelativeStep
                        ),
                        Action::Toggle | Action::Invoke | Action::Mode => {
                            matches!(group.encoding, Encoding::Note | Encoding::Button)
                        }
                    };
                    if !fits {
                        return err(format!(
                            "{wher} cannot `{:?}`: it is {:?}",
                            bind.action, group.encoding
                        ));
                    }
                    let aimless = matches!(bind.action, Action::Trigger | Action::Play);
                    if !aimless && bind.target.is_empty() {
                        return err(format!("{wher} needs a target"));
                    }
                    if bind.min >= bind.max {
                        return err(format!("{wher}: min must be below max"));
                    }
                    let indices = match bind.index {
                        Some(i) if i >= group.count => {
                            return err(format!("{wher} has no index {i}"))
                        }
                        Some(i) => i..=i,
                        None => 0..=group.count - 1,
                    };
                    for index in indices {
                        let control = ControlId {
                            group: first.group,
                            index,
                        };
                        if seen.contains(&(control, bind.on)) {
                            return err(format!("{wher} index {index} is bound twice"));
                        }
                        seen.push((control, bind.on));
                        let target = bind
                            .target
                            .replace("{n}", &(u16::from(index) + 1).to_string());
                        let param = |params: &mut Vec<Param>| -> Result<ParamId, MappingError> {
                            let value = bind.default.unwrap_or(bind.min).clamp(bind.min, bind.max);
                            if let Some(at) = params.iter().position(|p| p.name == target) {
                                if params[at].min != bind.min || params[at].max != bind.max {
                                    return Err(MappingError::Bind(format!(
                                        "{wher}: `{target}` is bound elsewhere with another range"
                                    )));
                                }
                                return Ok(ParamId(at as u16));
                            }
                            params.push(Param {
                                name: target.clone(),
                                min: bind.min,
                                max: bind.max,
                                value,
                                default: value,
                            });
                            Ok(ParamId((params.len() - 1) as u16))
                        };
                        let bound = match bind.action {
                            Action::Trigger => Bound::Trigger {
                                slot: bind.slot + u16::from(index),
                            },
                            Action::Play => Bound::Play {
                                step: bind.slot + u16::from(index),
                            },
                            Action::Set => Bound::Set {
                                param: param(&mut params)?,
                                reversed: bind.reversed,
                            },
                            Action::Nudge => {
                                let step = bind.step.unwrap_or((bind.max - bind.min) / 127.0)
                                    * if bind.reversed { -1.0 } else { 1.0 };
                                // A helper control sits at the same place in
                                // its own group as this one does in its.
                                let beside = |name: &Option<String>| match name {
                                    Some(name) => match profile.control(name, index) {
                                        Some(control) => Ok(Some(control)),
                                        None => Err(MappingError::Bind(format!(
                                            "{wher}: `{name}` has no control {index}"
                                        ))),
                                    },
                                    None => Ok(None),
                                };
                                let param = param(&mut params)?;
                                if let Some(control) = beside(&bind.reset_on)? {
                                    reset.insert(control, param);
                                }
                                let fast = beside(&bind.fast_while)?
                                    .map(|control| (control, bind.fast.unwrap_or(4.0)));
                                Bound::Nudge { param, step, fast }
                            }
                            Action::Toggle => Bound::Toggle {
                                param: param(&mut params)?,
                            },
                            Action::Invoke => {
                                let at = actions.iter().position(|a| *a == target).unwrap_or_else(
                                    || {
                                        actions.push(target.clone());
                                        actions.len() - 1
                                    },
                                );
                                Bound::Invoke {
                                    action: ActionId(at as u16),
                                }
                            }
                            Action::Mode => match mode_of(&target) {
                                Some(to) => Bound::Mode { mode: to as u8 },
                                None => return err(format!("{wher}: `{target}` is not a mode")),
                            },
                        };
                        let gestured =
                            matches!(bind.action, Action::Toggle | Action::Invoke | Action::Mode);
                        if bind.on != Gesture::Press && !gestured {
                            return err(format!(
                                "{wher}: only toggle, invoke and mode can be on a tap or a hold"
                            ));
                        }
                        // A later layer replaces what an earlier one bound
                        // to this control, whatever the gesture; one layer
                        // may bind a tap and a hold side by side.
                        if layer_of.insert(control, depth) != Some(depth) {
                            table.remove(&control);
                            tapped.remove(&control);
                            held.remove(&control);
                        }
                        match bind.on {
                            Gesture::Press => table.insert(control, bound),
                            Gesture::Tap => tapped.insert(control, bound),
                            Gesture::Hold => held.insert(control, bound),
                        };
                        // A mode's binding replaces a global one's light too.
                        match bind.light {
                            Some(look) => lit.insert(control, (look, bind.pressed, bind.motion)),
                            None => lit.remove(&control),
                        };
                    }
                }
            }
            binds.push(table);
            taps.push(tapped);
            holds.push(held);
            looks.push(lit);
            resets.push(reset);
        }
        Ok(Mapper {
            modes,
            mode: start as u8,
            params,
            actions,
            binds,
            looks,
            resets,
            shift,
            held: HashSet::new(),
            takeover: file.takeover,
            grips: HashMap::new(),
            taps,
            holds,
            hold_ms: file.hold_ms,
            pressed_at: HashMap::new(),
            back: None,
        })
    }

    /// The command an event is in the current mode, or `None` for a
    /// control this mode leaves alone. No allocation. As
    /// [`handle_at`](Self::handle_at) with no time passing: every press is
    /// a tap.
    pub fn handle(&mut self, event: &ControlEvent) -> Option<Command> {
        self.handle_at(event, 0)
    }

    /// As [`handle`](Self::handle), `now_ms` being the time of the event in
    /// milliseconds from any start: it tells a tap from a hold.
    pub fn handle_at(&mut self, event: &ControlEvent, now_ms: u64) -> Option<Command> {
        let control = event.control();
        let mode = usize::from(self.mode);
        let gestured = self.taps[mode].contains_key(&control)
            || self.holds[mode].contains_key(&control)
            || self.back.is_some_and(|(by, _)| by == control);
        match event {
            ControlEvent::Pressed { .. } if gestured => {
                self.held.insert(control);
                self.pressed_at.insert(control, now_ms);
                // A held mode opens at once, so it can be played in while
                // the button is down.
                if let Some(Bound::Mode { mode: to }) = self.holds[mode].get(&control).copied() {
                    self.back = Some((control, self.mode));
                    return (to != self.mode).then(|| {
                        self.mode = to;
                        Command::Mode { mode: to }
                    });
                }
                return None;
            }
            ControlEvent::Released { .. } if gestured => {
                self.held.remove(&control);
                let since = self.pressed_at.remove(&control).unwrap_or(now_ms);
                let quick = now_ms.saturating_sub(since) < self.hold_ms;
                // The mode it held open closes, back to the one before;
                // unless a control in it chose another, which then stays.
                if let Some((_, before)) = self.back.filter(|(by, _)| *by == control) {
                    self.back = None;
                    let opened = self.holds[usize::from(before)].get(&control).copied();
                    if !matches!(opened, Some(Bound::Mode { mode }) if mode == self.mode) {
                        return None;
                    }
                    self.mode = before;
                    let tap = quick.then(|| self.taps[usize::from(before)].get(&control).copied());
                    if let Some(Some(tap)) = tap {
                        if let Some(command) = self.fire(tap) {
                            return Some(command);
                        }
                    }
                    return Some(Command::Mode { mode: self.mode });
                }
                let mode = usize::from(self.mode);
                let bound = if quick {
                    self.taps[mode].get(&control)
                } else {
                    self.holds[mode].get(&control)
                };
                return bound.copied().and_then(|bound| self.fire(bound));
            }
            _ => {}
        }
        match event {
            ControlEvent::Pressed { .. } => {
                self.held.insert(control);
                // With shift held, a reset control puts its parameter back.
                let shifted = self.shift.is_some_and(|shift| self.held.contains(&shift));
                let reset = self.resets[usize::from(self.mode)].get(&control);
                if let Some(&param) = reset.filter(|_| shifted) {
                    let p = &mut self.params[usize::from(param.0)];
                    p.value = p.default;
                    return Some(Command::SetParam {
                        param,
                        value: p.value,
                    });
                }
            }
            ControlEvent::Released { .. } => {
                self.held.remove(&control);
            }
            _ => {}
        }
        let bound = *self.binds[usize::from(self.mode)].get(&control)?;
        match (bound, *event) {
            (Bound::Trigger { slot }, ControlEvent::Pressed { velocity, .. }) => {
                Some(Command::Trigger { slot, velocity })
            }
            (Bound::Trigger { slot }, ControlEvent::Pressure { value, .. }) => {
                Some(Command::Pressure { slot, value })
            }
            (Bound::Trigger { slot }, ControlEvent::Released { .. }) => {
                Some(Command::Release { slot })
            }
            (Bound::Play { step }, ControlEvent::Pressed { velocity, .. }) => {
                Some(Command::Play { step, velocity })
            }
            (Bound::Play { step }, ControlEvent::Released { .. }) => Some(Command::Stop { step }),
            (Bound::Set { param, reversed }, ControlEvent::Absolute { value, .. }) => {
                let p = &mut self.params[usize::from(param.0)];
                let at = if reversed {
                    127 - value.min(127)
                } else {
                    value.min(127)
                };
                let stands = p.min + (p.max - p.min) * f32::from(at) / 127.0;
                // With shift held it moves the parameter from where it is,
                // by a fraction of its own move: no jump, no catching up.
                if self.shift.is_some_and(|shift| self.held.contains(&shift)) {
                    let before = self.grips.get(&control).filter(|g| g.param == param);
                    let moved = before.map_or(0.0, |g| stands - g.at);
                    self.grips.insert(
                        control,
                        Grip {
                            param,
                            at: stands,
                            holds: false,
                        },
                    );
                    let next = (p.value + moved * FINE).clamp(p.min, p.max);
                    return (next != p.value).then(|| {
                        p.value = next;
                        Command::SetParam { param, value: next }
                    });
                }
                if self.takeover == Takeover::Pickup {
                    // It has hold if it was the last to set this parameter;
                    // it takes hold by coming within two steps of the
                    // value, or by crossing it.
                    let before = self.grips.get(&control).filter(|g| g.param == param);
                    let holds = before.is_some_and(|g| g.holds && g.at == p.value);
                    let near = (stands - p.value).abs() <= (p.max - p.min) * 2.0 / 127.0;
                    let crossed =
                        before.is_some_and(|g| (g.at - p.value) * (stands - p.value) <= 0.0);
                    let holds = holds || near || crossed;
                    self.grips.insert(
                        control,
                        Grip {
                            param,
                            at: stands,
                            holds,
                        },
                    );
                    if !holds {
                        return Some(Command::Approach {
                            param,
                            above: stands > p.value,
                        });
                    }
                }
                p.value = stands;
                Some(Command::SetParam {
                    param,
                    value: p.value,
                })
            }
            (Bound::Nudge { param, step, fast }, ControlEvent::Relative { delta, .. }) => {
                let shifted = self.shift.is_some_and(|shift| self.held.contains(&shift));
                let step = match fast {
                    _ if shifted => step * FINE,
                    Some((held, times)) if self.held.contains(&held) => step * times,
                    _ => step,
                };
                let p = &mut self.params[usize::from(param.0)];
                let next = (p.value + step * f32::from(delta)).clamp(p.min, p.max);
                // At an end stop, turning further says nothing.
                (next != p.value).then(|| {
                    p.value = next;
                    Command::SetParam { param, value: next }
                })
            }
            (
                bound @ (Bound::Toggle { .. } | Bound::Invoke { .. } | Bound::Mode { .. }),
                ControlEvent::Pressed { .. },
            ) => self.fire(bound),
            _ => None,
        }
    }

    /// What a button's toggle, invoke or mode binding does when it fires.
    fn fire(&mut self, bound: Bound) -> Option<Command> {
        match bound {
            Bound::Toggle { param } => {
                let p = &mut self.params[usize::from(param.0)];
                p.value = if p.value == p.max { p.min } else { p.max };
                Some(Command::SetParam {
                    param,
                    value: p.value,
                })
            }
            Bound::Invoke { action } => Some(Command::Invoke { action }),
            Bound::Mode { mode } => (mode != self.mode).then(|| {
                self.mode = mode;
                Command::Mode { mode }
            }),
            _ => None,
        }
    }

    /// The controls the current mode lights, in no order.
    pub fn lights(&self) -> impl Iterator<Item = Lit> + '_ {
        let mode = usize::from(self.mode);
        self.looks[mode]
            .iter()
            .map(move |(&control, &(look, pressed, motion))| {
                let param = match self.binds[mode].get(&control) {
                    Some(Bound::Toggle { param }) => Some(*param),
                    _ => None,
                };
                let on = param.is_none_or(|p| {
                    let p = &self.params[usize::from(p.0)];
                    p.value == p.max
                });
                Lit {
                    control,
                    meaning: look.meaning(control),
                    pressed: pressed.map(|look| look.meaning(control)),
                    motion,
                    play: match self.binds[mode].get(&control) {
                        Some(Bound::Play { step }) => Some(*step),
                        _ => None,
                    },
                    param,
                    on,
                }
            })
    }

    pub fn mode(&self) -> u8 {
        self.mode
    }

    pub fn modes(&self) -> &[String] {
        &self.modes
    }

    pub fn params(&self) -> &[Param] {
        &self.params
    }

    pub fn actions(&self) -> &[String] {
        &self.actions
    }

    pub fn param(&self, name: &str) -> Option<ParamId> {
        self.params
            .iter()
            .position(|p| p.name == name)
            .map(|at| ParamId(at as u16))
    }

    /// The application's word on a parameter (a preset was loaded, the
    /// engine clamped it): the next encoder step starts from here.
    pub fn sync_param(&mut self, param: ParamId, value: f32) {
        if let Some(p) = self.params.get_mut(usize::from(param.0)) {
            p.value = value.clamp(p.min, p.max);
        }
    }
}

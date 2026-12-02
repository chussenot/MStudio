//! What the surface should show, and the least that must be sent to show it.
//!
//! The application describes the whole surface each time something changes
//! ([`Surface`]); the [`Differ`] remembers what the device already shows
//! and emits only the differences, a bounded number per flush. Turning an
//! op into a device's bytes is [`Profile::show`](crate::profile::Profile::show),
//! from what the device's profile says of its lights and display.

use std::collections::BTreeMap;

use crate::event::ControlId;

/// MStudio's colour conventions. They are meanings, not RGB values: each
/// device's encoder picks its nearest colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Meaning {
    #[default]
    Off,
    /// Green: active or playing.
    Playing,
    /// Blue: the selected instrument.
    Selected,
    /// Orange: a transition or a pending action.
    Pending,
    /// Red: muted or disabled.
    Muted,
    /// Purple: effects and sound design.
    Design,
    /// White: the control in focus.
    Focus,
    /// A colour that means nothing by itself, to tell like things apart
    /// (the drums of a kit): the device's n-th, going round its palette.
    Tint(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Motion {
    #[default]
    Steady,
    /// Follows playback: a slow blink.
    Pulse,
    /// Waits for something: a fast blink.
    Blink,
}

impl Motion {
    /// How long the light is on, then off, in milliseconds; `None` for a
    /// steady one. The host times it: a device only shows what it is sent.
    pub fn half_period_ms(self) -> Option<u64> {
        match self {
            Motion::Steady => None,
            Motion::Pulse => Some(400),
            Motion::Blink => Some(120),
        }
    }

    /// Whether the light shows at `elapsed_ms`: always for a steady one,
    /// the first half of each period for the others.
    pub fn shows_at(self, elapsed_ms: u64) -> bool {
        self.half_period_ms()
            .is_none_or(|half| (elapsed_ms / half).is_multiple_of(2))
    }
}

/// One light.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Light {
    pub meaning: Meaning,
    pub motion: Motion,
    /// Dim when false: "there is something here", against "this is it".
    pub bright: bool,
}

impl Surface {
    /// The surface as it looks at `elapsed_ms`: the lights that blink are
    /// absent in the dark half of their period. Flush this on a tick to
    /// make them blink.
    pub fn at(&self, elapsed_ms: u64) -> Surface {
        Surface {
            lights: self
                .lights
                .iter()
                .filter(|(_, light)| light.motion.shows_at(elapsed_ms))
                .map(|(control, light)| (*control, *light))
                .collect(),
            lines: self.lines.clone(),
        }
    }
}

/// Everything the surface shows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Surface {
    pub lights: BTreeMap<ControlId, Light>,
    /// The display, a line each.
    pub lines: Vec<String>,
}

/// One change to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FeedbackOp {
    Light { control: ControlId, light: Light },
    Line { row: u8, text: String },
}

/// The state-diff: what the device has been told, control by control. A
/// control or a line that was never sent is unknown, and unknown is always
/// different from what is wanted.
#[derive(Debug, Clone, Default)]
pub struct Differ {
    lights: BTreeMap<ControlId, Light>,
    lines: Vec<Option<String>>,
}

impl Differ {
    pub fn new() -> Self {
        Differ::default()
    }

    /// The device forgot everything (unplugged, power-cycled, mode
    /// changed): everything is unknown again, and will be resent.
    pub fn invalidate(&mut self) {
        self.lights.clear();
        self.lines.clear();
    }

    /// Emits at most `budget` ops that move the device toward `want`,
    /// lights before the display, and returns how many changes are still
    /// owed. Call it on a timer; an unchanged surface emits nothing.
    ///
    /// The budget is there because a device has a rate it can take
    /// (Bitwig's script sends this one a single display line every 35 ms).
    pub fn flush(
        &mut self,
        want: &Surface,
        budget: usize,
        mut emit: impl FnMut(FeedbackOp),
    ) -> usize {
        let mut sent = 0;
        let mut owed = 0;
        // A light the surface no longer mentions goes dark.
        let gone: Vec<ControlId> = self
            .lights
            .iter()
            .filter(|(c, shown)| !want.lights.contains_key(c) && **shown != Light::default())
            .map(|(c, _)| *c)
            .collect();
        let wanted = want.lights.iter().map(|(c, l)| (*c, *l));
        for (control, light) in wanted.chain(gone.into_iter().map(|c| (c, Light::default()))) {
            if self.lights.get(&control) == Some(&light) {
                continue;
            }
            if sent == budget {
                owed += 1;
                continue;
            }
            emit(FeedbackOp::Light { control, light });
            self.lights.insert(control, light);
            sent += 1;
        }
        if self.lines.len() < want.lines.len() {
            self.lines.resize(want.lines.len(), None);
        }
        for (row, text) in want.lines.iter().enumerate() {
            if self.lines[row].as_deref() == Some(text.as_str()) {
                continue;
            }
            if sent == budget {
                owed += 1;
                continue;
            }
            emit(FeedbackOp::Line {
                row: row as u8,
                text: text.clone(),
            });
            self.lines[row] = Some(text.clone());
            sent += 1;
        }
        owed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pad(index: u8) -> ControlId {
        ControlId { group: 0, index }
    }

    fn run(d: &mut Differ, want: &Surface, budget: usize) -> (Vec<FeedbackOp>, usize) {
        let mut ops = Vec::new();
        let owed = d.flush(want, budget, |op| ops.push(op));
        (ops, owed)
    }

    #[test]
    fn a_blinking_light_is_there_half_the_time_and_a_steady_one_always() {
        let mut s = Surface::default();
        let lit = |motion| Light {
            meaning: Meaning::Playing,
            motion,
            bright: true,
        };
        s.lights.insert(pad(0), lit(Motion::Steady));
        s.lights.insert(pad(1), lit(Motion::Pulse));
        s.lights.insert(pad(2), lit(Motion::Blink));
        let shown = |ms| s.at(ms).lights.keys().map(|c| c.index).collect::<Vec<_>>();
        assert_eq!(shown(0), [0, 1, 2]);
        assert_eq!(shown(130), [0, 1]); // the fast one is in its dark half
        assert_eq!(shown(250), [0, 1, 2]);
        assert_eq!(shown(410), [0]); // the slow one too, the fast one as well
        assert_eq!(shown(850), [0, 1]);
    }

    fn surface() -> Surface {
        let mut s = Surface::default();
        s.lights.insert(
            pad(0),
            Light {
                meaning: Meaning::Playing,
                motion: Motion::Pulse,
                bright: true,
            },
        );
        s.lights.insert(
            pad(1),
            Light {
                meaning: Meaning::Selected,
                ..Light::default()
            },
        );
        s.lines = vec!["Filament".into(), "114 BPM".into()];
        s
    }

    #[test]
    fn the_first_flush_sends_everything_and_the_second_nothing() {
        let mut d = Differ::new();
        let want = surface();
        let (ops, owed) = run(&mut d, &want, 100);
        assert_eq!((ops.len(), owed), (4, 0));
        assert_eq!(run(&mut d, &want, 100), (vec![], 0));
    }

    #[test]
    fn only_what_changed_is_sent() {
        let mut d = Differ::new();
        let mut want = surface();
        run(&mut d, &want, 100);
        want.lights.get_mut(&pad(1)).unwrap().bright = true;
        want.lines[1] = "120 BPM".into();
        let (ops, _) = run(&mut d, &want, 100);
        assert_eq!(
            ops,
            vec![
                FeedbackOp::Light {
                    control: pad(1),
                    light: Light {
                        meaning: Meaning::Selected,
                        motion: Motion::Steady,
                        bright: true
                    }
                },
                FeedbackOp::Line {
                    row: 1,
                    text: "120 BPM".into()
                },
            ]
        );
    }

    #[test]
    fn a_light_dropped_from_the_surface_is_turned_off_once() {
        let mut d = Differ::new();
        let mut want = surface();
        run(&mut d, &want, 100);
        want.lights.remove(&pad(0));
        let (ops, _) = run(&mut d, &want, 100);
        assert_eq!(
            ops,
            vec![FeedbackOp::Light {
                control: pad(0),
                light: Light::default()
            }]
        );
        assert_eq!(run(&mut d, &want, 100), (vec![], 0));
    }

    #[test]
    fn a_budget_spreads_the_changes_over_flushes_without_losing_any() {
        let mut d = Differ::new();
        let want = surface();
        let mut all = Vec::new();
        let mut rounds = 0;
        loop {
            let (ops, owed) = run(&mut d, &want, 1);
            assert!(ops.len() <= 1);
            all.extend(ops);
            rounds += 1;
            if owed == 0 {
                break;
            }
            assert!(rounds < 10);
        }
        assert_eq!(all.len(), 4);
        assert_eq!(run(&mut d, &want, 1), (vec![], 0));
    }

    #[test]
    fn a_reconnected_device_is_told_everything_again() {
        let mut d = Differ::new();
        let want = surface();
        run(&mut d, &want, 100);
        d.invalidate();
        assert_eq!(run(&mut d, &want, 100).0.len(), 4);
    }
}

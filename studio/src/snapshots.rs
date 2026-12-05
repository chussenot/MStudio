//! Sounds kept in slots: the instrument the keys play and its settings, in
//! a text file beside the rig, a slot a line:
//!
//! ```text
//! 3 keys.instrument=10 patch.cutoff=1.5 patch.res=0.3 instrument.gain=-6
//! ```

use std::path::PathBuf;

use mstudio_control::mapping::{Command, Mapper};

/// One slot a pad.
pub const SLOTS: usize = 16;

/// A parameter's name and value.
type Sound = Vec<(String, f32)>;

pub struct Snapshots {
    file: PathBuf,
    slots: Vec<Option<Sound>>,
}

/// Whether a parameter is part of the sound, rather than of the mix or the
/// surface: the instrument the keys play, and its settings.
fn of_the_sound(name: &str) -> bool {
    name == "keys.instrument" || name.starts_with("instrument.") || name.starts_with("patch.")
}

impl Snapshots {
    /// The slots kept in `file`; none if it is not there. A line that does
    /// not read is skipped.
    pub fn load(file: PathBuf) -> Self {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let mut slots = vec![None; SLOTS];
        for line in text.lines() {
            let mut words = line.split_whitespace();
            let Some(slot) = words.next().and_then(|w| w.parse::<usize>().ok()) else {
                continue;
            };
            let sound: Sound = words
                .filter_map(|w| {
                    let (name, value) = w.split_once('=')?;
                    Some((name.to_owned(), value.parse().ok()?))
                })
                .collect();
            if let Some(at) = slots.get_mut(slot) {
                *at = Some(sound);
            }
        }
        Snapshots { file, slots }
    }

    pub fn is_full(&self, slot: usize) -> bool {
        self.slots.get(slot).is_some_and(Option::is_some)
    }

    /// Keeps the sound as it is in `slot`, and writes the file.
    pub fn store(&mut self, slot: usize, mapper: &Mapper) -> std::io::Result<()> {
        let sound = mapper
            .params()
            .iter()
            .filter(|p| of_the_sound(&p.name))
            .map(|p| (p.name.clone(), p.value))
            .collect();
        if let Some(at) = self.slots.get_mut(slot) {
            *at = Some(sound);
        }
        self.write()
    }

    /// Empties every slot, and the file.
    pub fn clear(&mut self) -> std::io::Result<()> {
        self.slots.fill(None);
        self.write()
    }

    fn write(&self) -> std::io::Result<()> {
        let mut text = String::new();
        for (slot, sound) in self.slots.iter().enumerate() {
            let Some(sound) = sound else { continue };
            text.push_str(&slot.to_string());
            for (name, value) in sound {
                text.push_str(&format!(" {name}={value}"));
            }
            text.push('\n');
        }
        std::fs::write(&self.file, text)
    }

    /// Puts the sound in `slot` back into the mapper, and says what moved,
    /// as the mapper would have. A fader then has to catch up with it.
    pub fn recall(&self, slot: usize, mapper: &mut Mapper) -> Vec<Command> {
        let Some(Some(sound)) = self.slots.get(slot) else {
            return Vec::new();
        };
        let mut moved = Vec::new();
        for (name, value) in sound {
            let Some(param) = mapper.param(name) else {
                continue;
            };
            let before = mapper.params()[usize::from(param.0)].value;
            mapper.sync_param(param, *value);
            let value = mapper.params()[usize::from(param.0)].value;
            if value != before {
                moved.push(Command::SetParam { param, value });
            }
        }
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mstudio_control::profile::Profile;

    #[test]
    fn a_sound_is_kept_changed_and_brought_back_from_the_file() {
        let profile = Profile::from_toml(crate::PROFILE).unwrap();
        let mut mapper = Mapper::from_toml(crate::MAPPING, &profile).unwrap();
        let cutoff = mapper.param("patch.cutoff").unwrap();
        let instrument = mapper.param("keys.instrument").unwrap();
        let gain = mapper.param("master.gain").unwrap();
        let file = std::env::temp_dir().join(format!("mstudio-snapshots-{}", std::process::id()));
        let _ = std::fs::remove_file(&file);

        let mut slots = Snapshots::load(file.clone());
        assert!(!slots.is_full(3));
        mapper.sync_param(cutoff, 1.5);
        mapper.sync_param(instrument, 3.0);
        slots.store(3, &mapper).unwrap();
        assert!(slots.is_full(3));

        mapper.sync_param(cutoff, -2.0);
        mapper.sync_param(instrument, 5.0);
        mapper.sync_param(gain, -20.0);
        // Read back from the file: the slot survives a restart.
        let slots = Snapshots::load(file.clone());
        let _ = std::fs::remove_file(&file);
        assert_eq!(
            slots.recall(3, &mut mapper),
            [
                Command::SetParam {
                    param: instrument,
                    value: 3.0
                },
                Command::SetParam {
                    param: cutoff,
                    value: 1.5
                }
            ]
        );
        // The mix is not part of a sound.
        assert_eq!(mapper.params()[usize::from(gain.0)].value, -20.0);
        assert!(slots.recall(4, &mut mapper).is_empty());

        let mut slots = slots;
        slots.clear().unwrap();
        assert!(!slots.is_full(3));
        assert!(!Snapshots::load(file.clone()).is_full(3));
        let _ = std::fs::remove_file(&file);
    }
}

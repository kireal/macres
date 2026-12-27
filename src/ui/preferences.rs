//! Local display preferences only. Process names, filters, measurements and
//! window contents never enter this file. Snapshots don't read or save it.
use super::{CADENCES, WINDOWS};
use crate::process::{Column, Sort};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Preferences {
    pub millis: u64,
    pub history: u64,
    pub sensors: bool,
    /// None follows the Mac's Reduce Motion setting across launches.
    pub motion: Option<bool>,
    pub byte_reactions: Option<bool>,
    pub byte: bool,
    pub lookback: u64,
    pub grouped: bool,
    pub topmost: bool,
    pub sort: Sort,
}
pub(super) fn system_motion() -> bool {
    unsafe extern "C" {
        fn mr_reduce_motion() -> bool;
    }
    // SAFETY: reads the system accessibility setting, no arguments.
    !unsafe { mr_reduce_motion() }
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            millis: 1000,
            history: 60,
            sensors: true,
            motion: None,
            byte_reactions: None,
            byte: true,
            lookback: 900,
            grouped: false,
            topmost: false,
            sort: Sort::default(),
        }
    }
}
fn location() -> Option<PathBuf> {
    let base = PathBuf::from(env::var_os("HOME")?);
    base.is_absolute().then(|| {
        base.join("Library/Application Support/MacRes")
            .join("preferences.ini")
    })
}
impl Preferences {
    fn parse(text: &str) -> Self {
        let mut p = Self::default();
        for line in text.lines() {
            let Some((key, val)) = line.split_once('=') else {
                continue;
            };
            let val = val.trim();
            match key.trim() {
                "interval_ms" => {
                    p.millis = val
                        .parse()
                        .ok()
                        .filter(|v| CADENCES.contains(v))
                        .unwrap_or(p.millis)
                }
                "history_s" => {
                    p.history = val
                        .parse()
                        .ok()
                        .filter(|v| WINDOWS.contains(v))
                        .unwrap_or(p.history)
                }
                "gpu_sensors" => p.sensors = val.parse().unwrap_or(p.sensors),
                "motion" => p.motion = val.parse().ok(),
                "byte_reactions" => p.byte_reactions = val.parse().ok(),
                "byte" => p.byte = val.parse().unwrap_or(p.byte),
                "lookback_s" => {
                    p.lookback = val
                        .parse()
                        .ok()
                        .filter(|v| super::byte::WINDOWS.contains(v))
                        .unwrap_or(p.lookback)
                }
                "group" => p.grouped = val.parse().unwrap_or(p.grouped),
                "pin" => p.topmost = val.parse().unwrap_or(p.topmost),
                "sort" => {
                    if let Some(c) = Column::ALL.into_iter().find(|c| c.label() == val) {
                        p.sort.column = c
                    }
                }
                "descending" => p.sort.desc = val.parse().unwrap_or(p.sort.desc),
                _ => (),
            }
        }
        p
    }
    pub fn load() -> Self {
        location()
            .and_then(|p| fs::read_to_string(p).ok())
            .map_or_else(Self::default, |text| Self::parse(&text))
    }
    fn encode(self) -> String {
        format!(
            "interval_ms={}\nhistory_s={}\ngpu_sensors={}\nmotion={}\nbyte_reactions={}\nbyte={}\nlookback_s={}\ngroup={}\npin={}\nsort={}\ndescending={}\n",
            self.millis,
            self.history,
            self.sensors,
            self.motion
                .map_or("system", |on| if on { "true" } else { "false" }),
            self.byte_reactions
                .map_or("system", |on| if on { "true" } else { "false" }),
            self.byte,
            self.lookback,
            self.grouped,
            self.topmost,
            self.sort.column.label(),
            self.sort.desc
        )
    }
    fn save_to(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, self.encode())?;
        if let Err(err) = fs::rename(&tmp, path) {
            let _ = fs::remove_file(&tmp);
            return Err(err);
        }
        Ok(())
    }
    pub fn save(self) {
        if let Some(path) = location()
            && let Err(err) = self.save_to(&path)
        {
            eprintln!("Could not save MacRes preferences: {err}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unrecognized_settings_do_not_change_defaults() {
        assert_eq!(
            Preferences::parse(
                "interval_ms=0\nhistory_s=-8\ngpu_sensors=e\ngrouping=1\nsort=TDP\n"
            ),
            Preferences::default()
        );
    }
    #[test]
    fn every_graph_range_is_saved_independently_of_byte() {
        for seconds in WINDOWS {
            let prefs = Preferences::parse(&format!("history_s={seconds}\n"));
            assert_eq!(prefs.history, seconds);
            assert_eq!(prefs.lookback, Preferences::default().lookback);
        }
    }
    #[test]
    fn unrelated_changes_preserve_system_motion_and_explicit_overrides() {
        for motion in [None, Some(false), Some(true)] {
            let settings = Preferences {
                millis: 500,
                motion,
                ..Default::default()
            };
            assert_eq!(Preferences::parse(&settings.encode()), settings);
        }
        assert_eq!(Preferences::parse("motion=bad").motion, None);
        assert_eq!(Preferences::parse("motion=system").motion, None);
    }
    #[test]
    fn older_preferences_keep_byte_independent_of_chart_motion() {
        let mut prefs =
            Preferences::parse("interval_ms=5000\nhistory_s=3600\nmotion=false\nbyte=true\n");
        assert_eq!(prefs.motion, Some(false));
        assert_eq!(prefs.byte_reactions, None);
        assert!(prefs.byte);
        assert_eq!((prefs.millis, prefs.history), (5000, 3600));
        for choice in [None, Some(true), Some(false)] {
            prefs.byte_reactions = choice;
            assert_eq!(Preferences::parse(&prefs.encode()), prefs);
        }
    }
    #[test]
    fn local_settings_round_trip_even_with_sensor_opt_out() {
        let mut settings = Preferences {
            history: 900,
            sensors: false,
            motion: Some(false),
            millis: 500,
            grouped: true,
            ..Default::default()
        };
        let file =
            std::env::temp_dir().join(format!("macres-pref-check-{}.ini", std::process::id()));
        for column in Column::ALL {
            settings.sort.column = column;
            settings.save_to(&file).unwrap();
            assert_eq!(
                Preferences::parse(&fs::read_to_string(&file).unwrap()),
                settings
            );
        }
        fs::remove_file(file).unwrap();
    }
}

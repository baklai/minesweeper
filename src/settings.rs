//! Persistent settings in a plain `minesweeper.ini` file.
//!
//! The file lives next to the executable. If that folder is not writable
//! (for example `Program Files`), the per-user config folder is used instead.
//! A missing file is created with default values on start-up; a broken or
//! partial file never stops the game, bad lines are simply ignored.

use crate::game::LEVELS;
use crate::records::{Records, Stats};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const FILE_NAME: &str = "minesweeper.ini";

/// Keys of the `[Records]` section, one per level (same order as `LEVELS`).
const RECORD_KEYS: [&str; 3] = ["Novice", "Amateur", "Expert"];

/// Coordinates beyond this are never real (Windows reports -32000 for a
/// minimised window), so such a position is not stored or restored.
const MAX_COORD: i32 = 30_000;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub level: usize,
    pub sound: bool,
    pub window_pos: Option<(i32, i32)>,
    pub records: Records,
    pub stats: [Stats; 3],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            level: 0,
            sound: true,
            window_pos: None,
            records: [None; 3],
            stats: [Stats::default(); 3],
        }
    }
}

/// Returns the position only if it can be a real window position.
pub fn valid_position(pos: (i32, i32)) -> Option<(i32, i32)> {
    (pos.0.abs() <= MAX_COORD && pos.1.abs() <= MAX_COORD).then_some(pos)
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

/// Lenient ini parser: sections and keys are case-insensitive, `;` and `#`
/// start comment lines, unknown or malformed lines are skipped.
pub fn parse(text: &str) -> Settings {
    let mut s: Settings = Settings::default();
    let mut section: String = String::new();
    let (mut x, mut y): (Option<i32>, Option<i32>) = (None, None);

    for line in text.lines() {
        let line: &str = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name.trim().to_ascii_lowercase();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key: String = key.trim().to_ascii_lowercase();
        let value: &str = value.trim();

        match (section.as_str(), key.as_str()) {
            ("game", "level") => {
                if let Ok(v) = value.parse::<usize>()
                    && v < LEVELS.len()
                {
                    s.level = v;
                }
            }
            ("sound", "enabled") => {
                if let Some(b) = parse_bool(value) {
                    s.sound = b;
                }
            }
            ("window", "x") => x = value.parse().ok(),
            ("window", "y") => y = value.parse().ok(),
            ("records", name) => {
                if let Some(i) = RECORD_KEYS
                    .iter()
                    .position(|k| k.eq_ignore_ascii_case(name))
                {
                    s.records[i] = value.parse::<u64>().ok().map(Duration::from_millis);
                }
            }
            ("stats", name) => {
                for (i, level_key) in RECORD_KEYS.iter().enumerate() {
                    let Some(field) = name.strip_prefix(&level_key.to_ascii_lowercase()) else {
                        continue;
                    };
                    match field {
                        "won" => s.stats[i].won = value.parse().unwrap_or(0),
                        "lost" => s.stats[i].lost = value.parse().unwrap_or(0),
                        "wintimems" => {
                            s.stats[i].win_time = Duration::from_millis(value.parse().unwrap_or(0));
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    s.window_pos = x.zip(y).and_then(valid_position);
    s
}

pub fn serialize(s: &Settings) -> String {
    let mut out: String = String::new();
    out.push_str("; Minesweeper settings. Safe to edit while the game is closed.\n\n");

    out.push_str("[Game]\n");
    out.push_str("; 0 = 9x9, 1 = 16x16, 2 = 30x16\n");
    out.push_str(&format!("Level={}\n\n", s.level));

    out.push_str("[Sound]\n");
    out.push_str(&format!("Enabled={}\n\n", u8::from(s.sound)));

    out.push_str("[Window]\n");
    out.push_str("; Top-left corner of the window. Remove both lines to reset.\n");
    if let Some((x, y)) = s.window_pos {
        out.push_str(&format!("X={x}\nY={y}\n"));
    }
    out.push('\n');

    out.push_str("[Records]\n");
    out.push_str("; Best times in milliseconds, empty = no record yet.\n");
    for (key, record) in RECORD_KEYS.iter().zip(s.records.iter()) {
        match record {
            Some(d) => out.push_str(&format!("{key}={}\n", d.as_millis())),
            None => out.push_str(&format!("{key}=\n")),
        }
    }
    out.push('\n');

    out.push_str("[Stats]\n");
    out.push_str("; Finished games per level; WinTimeMs is the total time of won games.\n");
    for (key, st) in RECORD_KEYS.iter().zip(s.stats.iter()) {
        out.push_str(&format!("{key}Won={}\n", st.won));
        out.push_str(&format!("{key}Lost={}\n", st.lost));
        out.push_str(&format!("{key}WinTimeMs={}\n", st.win_time.as_millis()));
    }
    out
}

fn exe_path() -> Option<PathBuf> {
    let exe: PathBuf = std::env::current_exe().ok()?;
    Some(exe.parent()?.join(FILE_NAME))
}

fn config_path() -> Option<PathBuf> {
    let var = |key: &str| {
        std::env::var_os(key)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    #[cfg(windows)]
    let dir: Option<PathBuf> = var("APPDATA");
    #[cfg(target_os = "macos")]
    let dir: Option<PathBuf> = var("HOME").map(|h| h.join("Library").join("Application Support"));
    #[cfg(not(any(windows, target_os = "macos")))]
    let dir: Option<PathBuf> =
        var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config")));

    dir.map(|d| d.join("minesweeper").join(FILE_NAME))
}

/// Writes the file, creating the folder if needed. Returns `true` on success.
pub fn save_to(path: &Path, settings: &Settings) -> bool {
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    fs::write(path, serialize(settings)).is_ok()
}

/// Reads the ini if one exists, otherwise generates it with defaults.
/// Returns the settings and the path they should be saved to (if any).
pub fn load() -> (Settings, Option<PathBuf>) {
    let candidates: Vec<PathBuf> = [exe_path(), config_path()].into_iter().flatten().collect();
    load_from(&candidates)
}

fn load_from(candidates: &[PathBuf]) -> (Settings, Option<PathBuf>) {
    for path in candidates {
        if let Ok(text) = fs::read_to_string(path) {
            return (parse(&text), Some(path.clone()));
        }
    }
    let defaults: Settings = Settings::default();
    for path in candidates {
        if save_to(path, &defaults) {
            return (defaults, Some(path.clone()));
        }
    }
    (defaults, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir: PathBuf =
            std::env::temp_dir().join(format!("minesweeper-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample() -> Settings {
        Settings {
            level: 2,
            sound: false,
            window_pos: Some((-120, 340)),
            records: [
                Some(Duration::from_millis(12_345)),
                None,
                Some(Duration::from_millis(999)),
            ],
            stats: [
                Stats {
                    won: 3,
                    lost: 2,
                    win_time: Duration::from_millis(90_000),
                },
                Stats::default(),
                Stats {
                    won: 0,
                    lost: 7,
                    win_time: Duration::ZERO,
                },
            ],
        }
    }

    #[test]
    fn stats_are_read_by_level_and_ignore_bad_values() {
        let s = parse(
            "[Stats]\nAmateurWon=4\namateurlost=1\nAmateurWinTimeMs=120000\n\
             NoviceWon=many\nExpertLost=-3\nExpertSomething=5\n",
        );
        assert_eq!(s.stats[1].won, 4);
        assert_eq!(s.stats[1].lost, 1);
        assert_eq!(s.stats[1].win_time, Duration::from_secs(120));
        assert_eq!(s.stats[0], Stats::default());
        assert_eq!(s.stats[2], Stats::default());
    }

    #[test]
    fn roundtrip_keeps_every_field() {
        assert_eq!(parse(&serialize(&sample())), sample());
    }

    #[test]
    fn defaults_roundtrip_too() {
        let d = Settings::default();
        assert_eq!(parse(&serialize(&d)), d);
    }

    #[test]
    fn empty_and_garbage_files_give_defaults() {
        assert_eq!(parse(""), Settings::default());
        assert_eq!(
            parse("not an ini\n=\n[broken\n[Game]\nLevel\n"),
            Settings::default()
        );
    }

    #[test]
    fn keys_sections_and_comments_are_lenient() {
        let s = parse(
            "\u{feff}; comment\n# another\n[ game ]\n LEVEL = 1 \n[SOUND]\nenabled=OFF\n\
             [records]\namateur=4200\n",
        );
        assert_eq!(s.level, 1);
        assert!(!s.sound);
        assert_eq!(s.records[1], Some(Duration::from_millis(4200)));
    }

    #[test]
    fn out_of_range_and_bad_values_are_ignored() {
        let s =
            parse("[Game]\nLevel=7\n[Sound]\nEnabled=maybe\n[Records]\nNovice=fast\nExpert=-5\n");
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn one_coordinate_alone_is_not_a_position() {
        assert_eq!(parse("[Window]\nX=10\n").window_pos, None);
    }

    #[test]
    fn minimised_window_position_is_rejected() {
        assert_eq!(valid_position((-32_000, -32_000)), None);
        assert_eq!(valid_position((-1_920, 40)), Some((-1_920, 40)));
        assert_eq!(parse("[Window]\nX=-32000\nY=-32000\n").window_pos, None);
    }

    #[test]
    fn missing_file_is_generated_with_defaults() {
        let dir = temp_dir("generate");
        let path = dir.join(FILE_NAME);
        let (s, used) = load_from(std::slice::from_ref(&path));
        assert_eq!(s, Settings::default());
        assert_eq!(used.as_deref(), Some(path.as_path()));
        let text = fs::read_to_string(&path).expect("the ini must be created");
        assert!(text.contains("[Game]") && text.contains("[Records]"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn existing_file_is_read_and_not_overwritten() {
        let dir = temp_dir("existing");
        let path = dir.join(FILE_NAME);
        fs::write(&path, "[Game]\nLevel=1\n; my note\n").unwrap();
        let (s, used) = load_from(std::slice::from_ref(&path));
        assert_eq!(s.level, 1);
        assert_eq!(used.as_deref(), Some(path.as_path()));
        assert!(fs::read_to_string(&path).unwrap().contains("my note"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn falls_back_to_the_next_location_when_the_first_is_unwritable() {
        let dir = temp_dir("fallback");
        // A file where a folder is expected makes the first path unwritable.
        let blocker = dir.join("blocker");
        fs::write(&blocker, "x").unwrap();
        let bad = blocker.join(FILE_NAME);
        let good = dir.join("ok").join(FILE_NAME);
        let (_, used) = load_from(&[bad, good.clone()]);
        assert_eq!(used, Some(good.clone()));
        assert!(good.exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn no_writable_location_still_returns_defaults() {
        let (s, used) = load_from(&[]);
        assert_eq!(s, Settings::default());
        assert_eq!(used, None);
    }

    #[test]
    fn save_then_load_returns_what_was_saved() {
        let dir = temp_dir("saveload");
        let path = dir.join(FILE_NAME);
        assert!(save_to(&path, &sample()));
        let (s, _) = load_from(&[path]);
        assert_eq!(s, sample());
        let _ = fs::remove_dir_all(dir);
    }
}

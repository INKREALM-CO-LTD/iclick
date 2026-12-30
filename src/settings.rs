//! Settings between two starts: `%APPDATA%\iClick\settings.txt`, one `name=value` for each line.

use crate::core::{CPS_MAX, CPS_MIN, Trigger};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub min: u32,
    pub max: u32,
    pub on_top: bool,
    pub right: bool,
    pub auto: bool,
    pub trigger: Trigger,
    pub open: bool,
    pub place: Option<(i32, i32)>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            min: 8,
            max: 12,
            on_top: true,
            right: false,
            auto: false,
            trigger: Trigger::Mouse(3),
            open: false,
            place: None,
        }
    }
}

impl Settings {
    fn path() -> Option<PathBuf> {
        Some(PathBuf::from(std::env::var_os("APPDATA")?).join("iClick").join("settings.txt"))
    }

    pub fn load() -> Self {
        Self::path().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| Self::parse(&t)).unwrap_or_default()
    }

    /// A disk that refuses costs only the memory of the settings, never the clicker.
    pub fn save(&self) {
        if let Some(path) = Self::path() {
            let _ = path.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(path, self.text());
        }
    }

    /// A broken line keeps its default.
    fn parse(text: &str) -> Self {
        let (mut s, mut x, mut y) = (Settings::default(), None, None);
        for (name, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let number = value.trim().parse::<i64>().ok();
            let Some(n) = number else { continue };
            match name.trim() {
                "min" => s.min = n.clamp(CPS_MIN.into(), CPS_MAX.into()) as u32,
                "max" => s.max = n.clamp(CPS_MIN.into(), CPS_MAX.into()) as u32,
                "on_top" => s.on_top = n != 0,
                "right" => s.right = n != 0,
                "auto" => s.auto = n != 0,
                "open" => s.open = n != 0,
                "trigger" => s.trigger = u32::try_from(n).ok().and_then(Trigger::unpack).unwrap_or(s.trigger),
                "x" => x = i32::try_from(n).ok(),
                "y" => y = i32::try_from(n).ok(),
                _ => {}
            }
        }
        s.max = s.max.max(s.min);
        s.place = x.zip(y);
        s
    }

    fn text(&self) -> String {
        let mut out = format!(
            "min={}\nmax={}\non_top={}\nright={}\nauto={}\ntrigger={}\nopen={}\n",
            self.min,
            self.max,
            self.on_top as u8,
            self.right as u8,
            self.auto as u8,
            self.trigger.pack(),
            self.open as u8
        );
        if let Some((x, y)) = self.place {
            out += &format!("x={x}\ny={y}\n");
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comes_back_as_saved() {
        let s = Settings {
            min: 14,
            max: 40,
            on_top: false,
            right: true,
            auto: true,
            trigger: Trigger::Key { vk: 0x75, mods: 3 },
            open: true,
            place: Some((-1200, 40)),
        };
        assert_eq!(Settings::parse(&s.text()), s);
    }

    #[test]
    fn broken_file_gives_usable_settings() {
        assert_eq!(Settings::parse("min=x\n???\ntrigger=99999999\nx=5"), Settings::default());
        let s = Settings::parse("min=30\nmax=2");
        assert_eq!((s.min, s.max), (30, 30));
    }
}

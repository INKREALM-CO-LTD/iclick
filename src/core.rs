//! What the clicker decides. No Windows call stands here, so each rule has a test.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::time::{Duration, Instant};

pub const CPS_MIN: u32 = 1;
pub const CPS_MAX: u32 = 99;
/// End of the slider. Higher numbers are typed.
pub const SLIDER_MAX: u32 = 50;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button {
    Left,
    Right,
}

impl Button {
    pub fn other(self) -> Self {
        match self {
            Button::Left => Button::Right,
            Button::Right => Button::Left,
        }
    }
}

pub const CTRL: u8 = 1;
pub const SHIFT: u8 = 2;
pub const ALT: u8 = 4;
pub const WIN: u8 = 8;

/// The key or mouse button that switches the clicker on and off.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trigger {
    /// 3 is the wheel, 4 and 5 are the side buttons.
    Mouse(u8),
    Key {
        vk: u8,
        mods: u8,
    },
}

impl Trigger {
    const MOUSE: u32 = 1 << 16;

    pub const fn pack(self) -> u32 {
        match self {
            Trigger::Mouse(n) => Self::MOUSE | n as u32,
            Trigger::Key { vk, mods } => (mods as u32) << 8 | vk as u32,
        }
    }

    pub fn unpack(raw: u32) -> Option<Self> {
        let (low, high) = (raw as u8, (raw >> 8) as u8);
        if raw & Self::MOUSE != 0 {
            (raw >> 17 == 0 && high == 0 && (3..=5).contains(&low)).then_some(Trigger::Mouse(low))
        } else {
            (raw >> 12 == 0 && low > 7 && !is_modifier(low)).then_some(Trigger::Key { vk: low, mods: high })
        }
    }

    pub fn label(self) -> String {
        match self {
            Trigger::Mouse(n) => format!("เมาส์ {n}"),
            Trigger::Key { vk, mods } => {
                let mut out = String::new();
                for (bit, name) in [(CTRL, "Ctrl+"), (SHIFT, "Shift+"), (ALT, "Alt+"), (WIN, "Win+")] {
                    if mods & bit != 0 {
                        out.push_str(name);
                    }
                }
                out + &key_name(vk)
            }
        }
    }
}

pub fn is_modifier(vk: u8) -> bool {
    // Shift, Ctrl, Alt, Caps Lock, both Windows keys, left and right forms.
    matches!(vk, 0x10..=0x12 | 0x14 | 0x5B | 0x5C | 0xA0..=0xA5)
}

/// Names by key code. Windows would name a letter by the active layout, Thai letters on a Thai keyboard.
fn key_name(vk: u8) -> String {
    let name = match vk {
        0x08 => "Backspace",
        0x09 => "Tab",
        0x0D => "Enter",
        0x13 => "Pause",
        0x1B => "Esc",
        0x20 => "Space",
        0x21 => "PgUp",
        0x22 => "PgDn",
        0x23 => "End",
        0x24 => "Home",
        0x25 => "←",
        0x26 => "↑",
        0x27 => "→",
        0x28 => "↓",
        0x2C => "PrtSc",
        0x2D => "Insert",
        0x2E => "Delete",
        0x30..=0x39 | 0x41..=0x5A => return (vk as char).to_string(),
        0x60..=0x69 => return format!("Num {}", vk - 0x60),
        0x6A => "Num *",
        0x6B => "Num +",
        0x6D => "Num -",
        0x6E => "Num .",
        0x6F => "Num /",
        0x70..=0x87 => return format!("F{}", vk - 0x6F),
        0x90 => "NumLk",
        0x91 => "ScrLk",
        0xBA => ";",
        0xBB => "=",
        0xBC => ",",
        0xBD => "-",
        0xBE => ".",
        0xBF => "/",
        0xC0 => "`",
        0xDB => "[",
        0xDC => "\\",
        0xDD => "]",
        0xDE => "'",
        _ => return format!("#{vk}"),
    };
    name.to_string()
}

/// One click of the clicker: the held button, and the other one too when both are held.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Click {
    pub button: Button,
    pub both: bool,
}

/// Shared by the hook thread, the click thread and the window. Only atomics: no thread ever waits for another.
pub struct Core {
    on: AtomicBool,
    focused: AtomicBool,
    use_right: AtomicBool,
    auto: AtomicBool,
    held_left: AtomicBool,
    held_right: AtomicBool,
    trigger_down: AtomicBool,
    presses: AtomicU32,
    range: AtomicU32,
    trigger: AtomicU32,
}

impl Default for Core {
    fn default() -> Self {
        Self::new()
    }
}

impl Core {
    pub const fn new() -> Self {
        Core {
            on: AtomicBool::new(false),
            focused: AtomicBool::new(false),
            use_right: AtomicBool::new(false),
            auto: AtomicBool::new(false),
            held_left: AtomicBool::new(false),
            held_right: AtomicBool::new(false),
            trigger_down: AtomicBool::new(false),
            presses: AtomicU32::new(0),
            range: AtomicU32::new(8 << 8 | 12),
            trigger: AtomicU32::new(Trigger::Mouse(3).pack()),
        }
    }

    pub fn is_on(&self) -> bool {
        self.on.load(SeqCst)
    }

    pub fn set_on(&self, on: bool) {
        // A button that is down now belongs to the time before: it must be pressed again.
        self.held_left.store(false, SeqCst);
        self.held_right.store(false, SeqCst);
        self.on.store(on, SeqCst);
    }

    pub fn toggle(&self) -> bool {
        let on = !self.is_on();
        self.set_on(on);
        on
    }

    /// Our own window has the focus: no clicks and no switching, so the settings can be used.
    pub fn set_focused(&self, focused: bool) {
        self.focused.store(focused, SeqCst);
    }

    pub fn set_use_right(&self, right: bool) {
        self.use_right.store(right, SeqCst);
    }

    /// True: the switch alone makes it click, no button has to be held.
    pub fn set_auto(&self, auto: bool) {
        self.auto.store(auto, SeqCst);
    }

    pub fn target(&self) -> Button {
        if self.use_right.load(SeqCst) { Button::Right } else { Button::Left }
    }

    pub fn set_range(&self, min: u32, max: u32) {
        let min = min.clamp(CPS_MIN, CPS_MAX);
        self.range.store(min << 8 | max.clamp(min, CPS_MAX), SeqCst);
    }

    pub fn range(&self) -> (u32, u32) {
        let raw = self.range.load(SeqCst);
        (raw >> 8, raw & 0xFF)
    }

    pub fn set_trigger(&self, trigger: Trigger) {
        self.trigger.store(trigger.pack(), SeqCst);
        self.trigger_down.store(false, SeqCst);
    }

    fn held(&self, button: Button) -> &AtomicBool {
        match button {
            Button::Left => &self.held_left,
            Button::Right => &self.held_right,
        }
    }

    /// The person pressed or let go of a mouse button.
    pub fn person_button(&self, button: Button, down: bool) {
        if !down {
            self.held(button).store(false, SeqCst);
        } else if self.is_on() {
            self.held(button).store(true, SeqCst);
            if button == self.target() {
                self.presses.fetch_add(1, SeqCst);
            }
        }
    }

    /// Counts presses, so the click thread starts a new rhythm for each one.
    pub fn presses(&self) -> u32 {
        self.presses.load(SeqCst)
    }

    /// Some while the clicker has to click.
    pub fn clicking(&self) -> Option<Click> {
        let button = self.target();
        if !self.is_on() || self.focused.load(SeqCst) {
            return None;
        }
        // Without holding, the other button stays with the person: in many games it turns the camera.
        if self.auto.load(SeqCst) {
            return Some(Click { button, both: false });
        }
        self.held(button).load(SeqCst).then(|| Click { button, both: self.held(button.other()).load(SeqCst) })
    }

    /// A mouse button or key went down or up. True: it switched the clicker.
    /// `mods` are the modifiers that are down now. More of them than asked for is fine.
    pub fn person_trigger(&self, what: Trigger, down: bool) -> bool {
        let hit = match (Trigger::unpack(self.trigger.load(SeqCst)), what) {
            (Some(Trigger::Mouse(a)), Trigger::Mouse(b)) => a == b,
            (Some(Trigger::Key { vk: a, mods: need }), Trigger::Key { vk: b, mods }) => {
                a == b && (!down || mods & need == need)
            }
            _ => false,
        };
        if !hit {
            return false;
        }
        // A key that stays down repeats itself. Only its first report counts.
        let first = !self.trigger_down.swap(down, SeqCst);
        if down && first && !self.focused.load(SeqCst) {
            self.toggle();
            return true;
        }
        false
    }
}

/// Time to the next click: any moment between the slowest and the fastest speed. `dice` is 0 to 1.
pub fn interval((min, max): (u32, u32), dice: f64) -> Duration {
    let (fast, slow) = (1.0 / max as f64, 1.0 / min as f64);
    Duration::from_secs_f64(fast + (slow - fast) * dice.clamp(0.0, 1.0))
}

/// Clicks per second, over the last second.
pub struct Meter {
    times: [Option<Instant>; 128],
    next: usize,
}

impl Default for Meter {
    fn default() -> Self {
        Self::new()
    }
}

impl Meter {
    pub const fn new() -> Self {
        Meter { times: [None; 128], next: 0 }
    }

    pub fn click(&mut self, now: Instant) -> u32 {
        self.times[self.next] = Some(now);
        self.next = (self.next + 1) % self.times.len();
        let recent = || self.times.iter().flatten().filter(|t| now.duration_since(**t) <= Duration::from_secs(1));
        let Some(first) = recent().min() else { return 0 };
        let span = now.duration_since(*first).as_secs_f64();
        if span > 0.0 { ((recent().count() - 1) as f64 / span).round() as u32 } else { 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on() -> Core {
        let core = Core::new();
        core.set_on(true);
        core
    }

    #[test]
    fn clicks_only_while_on_and_held() {
        let core = Core::new();
        core.person_button(Button::Left, true);
        assert_eq!(core.clicking(), None);
        core.set_on(true);
        assert_eq!(core.clicking(), None, "held since before the switch");
        core.person_button(Button::Left, true);
        assert_eq!(core.clicking(), Some(Click { button: Button::Left, both: false }));
        core.person_button(Button::Left, false);
        assert_eq!(core.clicking(), None);
    }

    #[test]
    fn both_buttons_click_both() {
        let core = on();
        core.person_button(Button::Right, true);
        assert_eq!(core.clicking(), None, "the other button alone does nothing");
        core.person_button(Button::Left, true);
        assert_eq!(core.clicking(), Some(Click { button: Button::Left, both: true }));
        core.person_button(Button::Right, false);
        assert_eq!(core.clicking(), Some(Click { button: Button::Left, both: false }));
    }

    #[test]
    fn right_button_mode() {
        let core = on();
        core.set_use_right(true);
        core.person_button(Button::Left, true);
        assert_eq!(core.clicking(), None);
        core.person_button(Button::Right, true);
        assert_eq!(core.clicking(), Some(Click { button: Button::Right, both: true }));
    }

    #[test]
    fn auto_clicks_without_a_held_button() {
        let core = Core::new();
        core.set_auto(true);
        assert_eq!(core.clicking(), None, "off");
        assert!(core.person_trigger(Trigger::Mouse(3), true));
        let click = Some(Click { button: Button::Left, both: false });
        assert_eq!(core.clicking(), click);
        core.person_button(Button::Left, true);
        core.person_button(Button::Right, true);
        assert_eq!(core.clicking(), click, "the right button stays with the person");
        core.person_button(Button::Left, false);
        assert_eq!(core.clicking(), click, "letting go does not stop it");
        core.set_focused(true);
        assert_eq!(core.clicking(), None);
        core.set_focused(false);
        core.person_trigger(Trigger::Mouse(3), false);
        assert!(core.person_trigger(Trigger::Mouse(3), true));
        assert_eq!(core.clicking(), None);
    }

    #[test]
    fn own_window_stops_clicks_and_switching() {
        let core = on();
        core.person_button(Button::Left, true);
        core.set_focused(true);
        assert_eq!(core.clicking(), None);
        assert!(!core.person_trigger(Trigger::Mouse(3), true));
        assert!(core.is_on());
        core.set_focused(false);
        assert!(core.clicking().is_some());
    }

    #[test]
    fn switching_off_stops_at_once() {
        let core = on();
        core.person_button(Button::Left, true);
        assert!(core.person_trigger(Trigger::Mouse(3), true));
        assert_eq!(core.clicking(), None);
    }

    #[test]
    fn repeating_key_switches_once() {
        let core = Core::new();
        core.set_trigger(Trigger::Key { vk: b'R', mods: CTRL });
        let key = |mods| Trigger::Key { vk: b'R', mods };
        assert!(!core.person_trigger(key(0), true), "Ctrl is missing");
        core.person_trigger(key(0), false);
        assert!(core.person_trigger(key(CTRL | SHIFT), true));
        assert!(!core.person_trigger(key(CTRL), true));
        assert!(core.is_on());
        core.person_trigger(key(0), false);
        assert!(core.person_trigger(key(CTRL), true));
        assert!(!core.is_on());
    }

    #[test]
    fn range_stays_in_order() {
        let core = Core::new();
        for (min, max, want) in [(8, 12, (8, 12)), (0, 500, (1, 99)), (20, 5, (20, 20))] {
            core.set_range(min, max);
            assert_eq!(core.range(), want);
        }
    }

    #[test]
    fn interval_covers_the_range() {
        assert_eq!(interval((8, 12), 1.0), Duration::from_millis(125));
        assert_eq!(interval((10, 10), 0.3), Duration::from_millis(100));
        assert!(interval((8, 12), 0.0) < Duration::from_millis(84));
    }

    #[test]
    fn meter_counts_a_second() {
        let (mut meter, start) = (Meter::new(), Instant::now());
        let mut cps = 0;
        for i in 0..300 {
            cps = meter.click(start + Duration::from_millis(i * 20));
        }
        assert_eq!(cps, 50);
        assert_eq!(meter.click(start + Duration::from_secs(60)), 0);
    }

    #[test]
    fn trigger_survives_packing() {
        for t in [Trigger::Mouse(3), Trigger::Mouse(5), Trigger::Key { vk: 0x77, mods: CTRL | WIN }] {
            assert_eq!(Trigger::unpack(t.pack()), Some(t));
        }
        for bad in [0, 1, 0x10, 1 << 16, 1 << 16 | 9, u32::MAX] {
            assert_eq!(Trigger::unpack(bad), None);
        }
        assert_eq!(Trigger::Key { vk: 0x77, mods: CTRL }.label(), "Ctrl+F8");
        assert_eq!(Trigger::Mouse(3).label(), "เมาส์ 3");
    }
}

//! Reads the real mouse and keyboard and sends the clicks.
//!
//! Two threads. The hook thread sees every mouse event of the whole computer before the programs do, so it only
//! writes atomics and never waits. The click thread sleeps until a button is held, then keeps the rhythm.

use crate::core::{Button, Click, Core, Meter, Trigger, interval};
use std::cell::RefCell;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Result;

pub static CORE: Core = Core::new();
/// Speed that the window shows.
pub static CPS: AtomicU32 = AtomicU32::new(0);
/// Told with `WM_CHANGED` when the switch or the speed changes.
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static WAKE: AtomicIsize = AtomicIsize::new(0);

pub const WM_CHANGED: u32 = WM_APP + 1;
/// Marks our own events. Clicks of other programs (remote desktop, mouse software) count as the person.
pub const OURS: usize = 0x6943_6C6B;

pub fn set_window(hwnd: HWND) {
    WINDOW.store(hwnd.0 as isize, SeqCst);
}

fn tell_window() {
    let hwnd = HWND(WINDOW.load(SeqCst) as _);
    if !hwnd.is_invalid() {
        unsafe {
            let _ = PostMessageW(Some(hwnd), WM_CHANGED, WPARAM(0), LPARAM(0));
        }
    }
}

pub fn wake() {
    unsafe {
        let _ = SetEvent(HANDLE(WAKE.load(SeqCst) as _));
    }
}

/// Sends the down or the up of a click.
pub type Send = fn(Click, bool);

pub fn send_click(click: Click, down: bool) {
    let flag = |b| match (b, down) {
        (Button::Left, true) => MOUSEEVENTF_LEFTDOWN,
        (Button::Left, false) => MOUSEEVENTF_LEFTUP,
        (Button::Right, true) => MOUSEEVENTF_RIGHTDOWN,
        (Button::Right, false) => MOUSEEVENTF_RIGHTUP,
    };
    send(flag(click.button));
    if click.both {
        send(flag(click.button.other()));
    }
}

pub fn send(flags: MOUSE_EVENT_FLAGS) {
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: flags, dwExtraInfo: OURS, ..Default::default() } },
    };
    unsafe {
        SendInput(&[input], size_of::<INPUT>() as i32);
    }
}

/// Starts the click thread alone. It touches neither mouse nor keyboard: `send` decides what a click is.
pub fn start_clicks(send: Send) -> Result<()> {
    unsafe {
        WAKE.store(CreateEventW(None, false, false, None)?.0 as isize, SeqCst);
    }
    std::thread::spawn(move || click_loop(send));
    Ok(())
}

/// Starts both threads. An error here means that Windows refused the hooks.
pub fn start(send: Send) -> Result<()> {
    start_clicks(send)?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let hooks = unsafe { hooks() };
        let ok = hooks.is_ok();
        let _ = tx.send(hooks);
        if ok {
            let mut msg = MSG::default();
            while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {}
        }
    });
    rx.recv().unwrap_or_else(|_| Err(E_FAIL.into()))
}

unsafe fn hooks() -> Result<()> {
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        let module = GetModuleHandleW(None)?;
        SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), Some(module.into()), 0)?;
        SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), Some(module.into()), 0)?;
        Ok(())
    }
}

thread_local! {
    static METER: RefCell<(Meter, Option<Instant>)> = const { RefCell::new((Meter::new(), None)) };
}

fn count_click() {
    METER.with_borrow_mut(|(meter, told)| {
        let now = Instant::now();
        CPS.store(meter.click(now), SeqCst);
        // The eye reads ten numbers a second at most.
        if told.is_none_or(|t| now.duration_since(t) >= Duration::from_millis(100)) {
            *told = Some(now);
            tell_window();
        }
    });
}

unsafe extern "system" fn on_mouse(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    let message = w.0 as u32;
    if code >= 0 && message != WM_MOUSEMOVE {
        let info = unsafe { &*(l.0 as *const MSLLHOOKSTRUCT) };
        let side = 3 + (info.mouseData >> 16) as u8;
        match message {
            WM_LBUTTONDOWN => mouse_button(Button::Left, true, info),
            WM_LBUTTONUP => mouse_button(Button::Left, false, info),
            WM_RBUTTONDOWN => mouse_button(Button::Right, true, info),
            WM_RBUTTONUP => mouse_button(Button::Right, false, info),
            WM_MBUTTONDOWN => trigger(Trigger::Mouse(3), true),
            WM_MBUTTONUP => trigger(Trigger::Mouse(3), false),
            WM_XBUTTONDOWN => trigger(Trigger::Mouse(side), true),
            WM_XBUTTONUP => trigger(Trigger::Mouse(side), false),
            _ => {}
        }
    }
    unsafe { CallNextHookEx(None, code, w, l) }
}

fn mouse_button(button: Button, down: bool, info: &MSLLHOOKSTRUCT) {
    if info.dwExtraInfo != OURS {
        CORE.person_button(button, down);
        if CORE.is_on() {
            wake();
        }
    }
    if down && button == CORE.target() {
        count_click();
    }
}

fn trigger(what: Trigger, down: bool) {
    if CORE.person_trigger(what, down) {
        wake();
        tell_window();
    }
}

unsafe extern "system" fn on_key(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0 {
        let info = unsafe { &*(l.0 as *const KBDLLHOOKSTRUCT) };
        let down = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        trigger(Trigger::Key { vk: info.vkCode as u8, mods: if down { modifiers() } else { 0 } }, down);
    }
    unsafe { CallNextHookEx(None, code, w, l) }
}

pub fn modifiers() -> u8 {
    use crate::core::{ALT, CTRL, SHIFT, WIN};
    [(VK_CONTROL, CTRL), (VK_SHIFT, SHIFT), (VK_MENU, ALT), (VK_LWIN, WIN), (VK_RWIN, WIN)]
        .into_iter()
        .filter(|(vk, _)| unsafe { GetAsyncKeyState(vk.0 as i32) } < 0)
        .fold(0, |all, (_, bit)| all | bit)
}

/// xorshift64*: enough for a rhythm, no library needed.
struct Dice(u64);

impl Dice {
    fn new() -> Self {
        use std::hash::{BuildHasher, RandomState};
        Dice(RandomState::new().hash_one(0) | 1)
    }

    fn roll(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn click_loop(send: Send) {
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
    }
    let wake = HANDLE(WAKE.load(SeqCst) as _);
    let (mut dice, mut press, mut next) = (Dice::new(), CORE.presses(), Instant::now());
    // The normal clock of Windows ticks every 15.6 ms, too coarse for 20 clicks a second.
    let timer = unsafe {
        CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0)
            .or_else(|_| CreateWaitableTimerExW(None, None, 0, TIMER_ALL_ACCESS.0))
    };
    let Ok(timer) = timer else { return };
    loop {
        let Some(click) = CORE.clicking() else {
            unsafe { WaitForSingleObject(wake, INFINITE) };
            continue;
        };
        let now = Instant::now();
        if press != CORE.presses() {
            press = CORE.presses();
            next = now + interval(CORE.range(), dice.roll());
        }
        if now < next {
            // A release or the switch ends the wait at once.
            unsafe {
                set_timer(timer, next - now);
                WaitForMultipleObjects(&[wake, timer], false, INFINITE);
            }
            continue;
        }
        if over_own_window() {
            next = now + Duration::from_millis(50);
            continue;
        }
        let gap = interval(CORE.range(), dice.roll());
        send(click, true);
        // Games that look at the mouse once for each picture miss a click without length.
        unsafe {
            set_timer(timer, (gap / 2).min(Duration::from_millis(20)));
            WaitForSingleObject(timer, INFINITE);
        }
        send(click, false);
        // Counted from the planned moment, so small delays do not add up. After a long stall it starts anew.
        next = if now - next > gap { now + gap } else { next + gap };
    }
}

/// The mouse stands on iClick itself. A click there would press its own buttons, also the one that closes it.
fn over_own_window() -> bool {
    let (window, mut at) = (WINDOW.load(SeqCst), POINT::default());
    window != 0 && unsafe { GetCursorPos(&mut at).is_ok() && WindowFromPoint(at).0 as isize == window }
}

unsafe fn set_timer(timer: HANDLE, wait: Duration) {
    let due = -((wait.as_nanos() / 100).max(1) as i64);
    unsafe {
        let _ = SetWaitableTimer(timer, &due, 0, None, None, false);
    }
}

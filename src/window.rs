//! The window: turns messages of Windows into changes of the view, and changes into settings.

use crate::core::{CPS_MAX, CPS_MIN, Trigger, is_modifier};
use crate::input::{self, CORE, CPS, WM_CHANGED};
use crate::settings::Settings;
use crate::view::{Item, Kit, TITLE, View, WIDTH};
use std::cell::RefCell;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::StationsAndDesktops::{GetThreadDesktop, GetUserObjectInformationW, UOI_NAME};
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentThreadId};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, Error, HSTRING, PCWSTR, Result, w};

const CLASS: PCWSTR = w!("iClickWindow");
const SLIDE_TIMER: usize = 1;
const IDLE_TIMER: usize = 2;
const SLIDE: f32 = 0.16;

struct App {
    hwnd: HWND,
    view: View,
    kit: Kit,
    target: ID2D1DCRenderTarget,
    /// Start of the slide of the settings, and where it started.
    slide: Option<(Instant, f32)>,
    /// The slider is held. True: its slow end.
    drag: Option<bool>,
    tracking: bool,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

pub fn complain(error: &Error) {
    let text = HSTRING::from(format!("เปิด iClick ไม่ได้\n\n{}", error.message()));
    unsafe {
        MessageBoxW(None, &text, w!("iClick"), MB_OK | MB_ICONERROR);
    }
}

pub fn run() -> Result<()> {
    unsafe {
        // Two of them would click twice. The second start shows the first.
        let _only = CreateMutexW(None, false, &HSTRING::from(format!("Local\\iClick-{}", desktop_name())))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(first) = FindWindowW(CLASS, None) {
                let _ = ShowWindow(first, SW_RESTORE);
                let _ = SetForegroundWindow(first);
            }
            return Ok(());
        }
        let settings = Settings::load();
        CORE.set_range(settings.min, settings.max);
        CORE.set_use_right(settings.right);
        CORE.set_auto(settings.auto);
        CORE.set_trigger(settings.trigger);
        let hwnd = open(settings)?;
        input::set_window(hwnd);
        input::start(input::send_click)?;

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        // Fonts and drawing go while their libraries are still loaded. At the end of the process it is too late.
        drop(APP.take());
        // A click that is under way gets its release before the program ends.
        CORE.set_on(false);
        std::thread::sleep(Duration::from_millis(30));
        Ok(())
    }
}

/// One iClick for each desktop of Windows: a test on a hidden desktop does not meet the one of the person.
fn desktop_name() -> String {
    let mut name = [0u16; 64];
    unsafe {
        let _ = GetThreadDesktop(GetCurrentThreadId()).and_then(|desktop| {
            GetUserObjectInformationW(
                HANDLE(desktop.0),
                UOI_NAME,
                Some(name.as_mut_ptr() as _),
                size_of_val(&name) as u32,
                None,
            )
        });
    }
    String::from_utf16_lossy(&name).trim_end_matches('\0').to_string()
}

unsafe fn open(settings: Settings) -> Result<HWND> {
    unsafe {
        let module: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(on_message),
            hInstance: module,
            hIcon: LoadIconW(Some(module), PCWSTR(1 as _)).unwrap_or_default(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassExW(&class) == 0 {
            return Err(Error::from_thread());
        }
        // A place on a screen that is gone would hide the window for ever.
        let (x, y) = settings
            .place
            .filter(|(x, y)| !MonitorFromPoint(POINT { x: x + 40, y: y + 20 }, MONITOR_DEFAULTTONULL).is_invalid())
            .unwrap_or((60, 60));
        let on_top = if settings.on_top { WS_EX_TOPMOST } else { Default::default() };
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW | on_top,
            CLASS,
            w!("iClick"),
            WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX,
            x,
            y,
            1,
            1,
            None,
            None,
            Some(module),
            None,
        )?;
        // Round corners and a thin edge from Windows 11. Windows 10 refuses and keeps square ones.
        let (round, edge) = (DWMWCP_ROUND, COLORREF(0x003B_3838));
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as _, 4);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &edge as *const _ as _, 4);

        let kit = Kit::new()?;
        // Drawn by the processor: the window opens the same on every graphics card and driver.
        let target = kit.d2d.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
            ..Default::default()
        })?;
        let app = App { hwnd, view: View::new(settings), kit, target, slide: None, drag: None, tracking: false };
        app.fit();
        APP.set(Some(app));
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        Ok(hwnd)
    }
}

extern "system" fn on_message(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // Some calls send a new message before they return. That inner message must not wait for the outer one.
    let done = APP.with(|app| app.try_borrow_mut().ok().and_then(|mut app| app.as_mut()?.message(msg, w, l)));
    match (done, msg) {
        (Some(result), _) => result,
        (None, WM_ACTIVATE) => {
            CORE.set_focused(w.0 & 0xFFFF != 0);
            input::wake();
            LRESULT(0)
        }
        (None, WM_ERASEBKGND) => LRESULT(1),
        (None, WM_DESTROY) => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
}

impl App {
    fn scale(&self) -> f32 {
        unsafe { GetDpiForWindow(self.hwnd) }.max(96) as f32 / 96.0
    }

    /// Gives the window the size of the view and keeps its lower edge on the screen.
    fn fit(&self) {
        let scale = self.scale();
        let (width, height) = ((WIDTH * scale).round() as i32, (self.view.height() * scale).round() as i32);
        unsafe {
            let mut now = RECT::default();
            let _ = GetWindowRect(self.hwnd, &mut now);
            let mut screen = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let mut y = now.top;
            if GetMonitorInfoW(MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST), &mut screen).as_bool() {
                y = y.min(screen.rcWork.bottom - height).max(screen.rcWork.top.min(now.top));
            }
            let _ = SetWindowPos(self.hwnd, None, now.left, y, width, height, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        self.redraw();
    }

    fn redraw(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn message(&mut self, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let x = (l.0 & 0xFFFF) as i16 as f32 / self.scale();
        let y = (l.0 >> 16 & 0xFFFF) as i16 as f32 / self.scale();
        match msg {
            WM_PAINT => self.paint(),
            WM_CHANGED => {
                self.view.on = CORE.is_on();
                self.view.cps = CPS.load(SeqCst);
                unsafe { SetTimer(Some(self.hwnd), IDLE_TIMER, 1000, None) };
                self.redraw();
            }
            WM_TIMER if w.0 == IDLE_TIMER => {
                unsafe {
                    let _ = KillTimer(Some(self.hwnd), IDLE_TIMER);
                }
                CPS.store(0, SeqCst);
                self.view.cps = 0;
                self.redraw();
            }
            WM_TIMER if w.0 == SLIDE_TIMER => self.slide(),
            WM_ACTIVATE => {
                CORE.set_focused(w.0 & 0xFFFF != 0);
                input::wake();
                if w.0 & 0xFFFF == 0 {
                    self.finish_typing(true);
                    self.view.listening = false;
                    self.view.focus = None;
                    self.redraw();
                }
            }
            WM_NCHITTEST => {
                let mut at = POINT { x: (l.0 & 0xFFFF) as i16 as i32, y: (l.0 >> 16 & 0xFFFF) as i16 as i32 };
                unsafe {
                    let _ = ScreenToClient(self.hwnd, &mut at);
                }
                let (x, y) = (at.x as f32 / self.scale(), at.y as f32 / self.scale());
                let title = y < TITLE && self.view.hit(x, y).is_none();
                return Some(LRESULT(if title { HTCAPTION } else { HTCLIENT } as isize));
            }
            WM_SETCURSOR if l.0 & 0xFFFF == HTCLIENT as isize => {
                let shape = match self.view.hover {
                    Some(Item::Min | Item::Max) => IDC_IBEAM,
                    Some(_) => IDC_HAND,
                    None => IDC_ARROW,
                };
                unsafe { SetCursor(LoadCursorW(None, shape).ok()) };
                return Some(LRESULT(1));
            }
            WM_MOUSEMOVE => self.mouse_move(x, y),
            WM_MOUSELEAVE => {
                self.tracking = false;
                self.view.hover = None;
                self.redraw();
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => self.press(x, y),
            WM_LBUTTONUP | WM_CAPTURECHANGED if self.drag.is_some() => {
                self.drag = None;
                self.view.settings.save();
                unsafe {
                    let _ = ReleaseCapture();
                }
            }
            WM_MBUTTONDOWN if self.view.listening => self.choose(Trigger::Mouse(3)),
            WM_XBUTTONDOWN if self.view.listening => self.choose(Trigger::Mouse(3 + (w.0 >> 16) as u8)),
            WM_KEYDOWN | WM_SYSKEYDOWN => return self.key(w.0 as u8, l).then_some(LRESULT(0)),
            WM_CHAR => self.character(w.0 as u32),
            WM_DPICHANGED => self.fit(),
            WM_CLOSE => {
                self.finish_typing(true);
                let mut now = RECT::default();
                unsafe {
                    // Minimized windows stand at -32000.
                    if !IsIconic(self.hwnd).as_bool() && GetWindowRect(self.hwnd, &mut now).is_ok() {
                        self.view.settings.place = Some((now.left, now.top));
                    }
                }
                self.view.settings.save();
                return None;
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }

    fn paint(&mut self) {
        unsafe {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(self.hwnd, &mut ps);
            let mut area = RECT::default();
            let _ = GetClientRect(self.hwnd, &mut area);
            let dpi = 96.0 * self.scale();
            let draw = || -> Result<()> {
                self.target.BindDC(dc, &area)?;
                self.target.SetDpi(dpi, dpi);
                self.target.BeginDraw();
                let drawn = self.view.draw(&self.target, &self.kit);
                self.target.EndDraw(None, None)?;
                drawn
            };
            let _ = draw();
            let _ = EndPaint(self.hwnd, &ps);
        }
    }

    fn mouse_move(&mut self, x: f32, y: f32) {
        if !self.tracking {
            let mut track = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            self.tracking = unsafe { TrackMouseEvent(&mut track) }.is_ok();
        }
        if let Some(slow_end) = self.drag {
            let value = View::slider_value(x);
            let s = &self.view.settings;
            // The ends push each other instead of crossing.
            let (min, max) = if slow_end { (value, s.max.max(value)) } else { (s.min.min(value), value) };
            self.set_range(min, max);
        } else {
            let hover = self.view.hit(x, y);
            if hover != self.view.hover {
                self.view.hover = hover;
                self.redraw();
            }
        }
    }

    fn press(&mut self, x: f32, y: f32) {
        self.view.focus = None;
        let item = self.view.hit(x, y);
        let typing = self.view.typing.as_ref().map(|t| t.0);
        if typing.is_none() || typing != item {
            self.finish_typing(true);
        }
        if item != Some(Item::Trigger) {
            self.view.listening = false;
        }
        if item == Some(Item::Slider) {
            self.drag = Some(self.view.slider_moves_min(x));
            unsafe { SetCapture(self.hwnd) };
            self.mouse_move(x, y);
        } else if let Some(item) = item {
            self.use_item(item);
        }
        self.redraw();
    }

    fn use_item(&mut self, item: Item) {
        match item {
            Item::Close => unsafe {
                let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            },
            Item::Power => {
                self.view.on = CORE.toggle();
                input::wake();
            }
            Item::Handle => {
                self.view.settings.open = !self.view.settings.open;
                self.view.settings.save();
                self.slide = Some((Instant::now(), self.view.open));
                unsafe { SetTimer(Some(self.hwnd), SLIDE_TIMER, USER_TIMER_MINIMUM, None) };
            }
            Item::Min | Item::Max if self.view.typing.is_none() => self.view.typing = Some((item, String::new())),
            Item::Min | Item::Max | Item::Slider => {}
            Item::OnTop => {
                let on = !self.view.settings.on_top;
                self.view.settings.on_top = on;
                self.view.settings.save();
                let order = if on { HWND_TOPMOST } else { HWND_NOTOPMOST };
                unsafe {
                    let _ = SetWindowPos(self.hwnd, Some(order), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
            Item::Auto => {
                self.view.settings.auto = !self.view.settings.auto;
                CORE.set_auto(self.view.settings.auto);
                self.view.settings.save();
            }
            Item::Right => {
                self.view.settings.right = !self.view.settings.right;
                CORE.set_use_right(self.view.settings.right);
                self.view.settings.save();
            }
            Item::Trigger => self.view.listening = !self.view.listening,
        }
        self.redraw();
    }

    fn slide(&mut self) {
        let Some((start, from)) = self.slide else { return };
        let to = self.view.settings.open as u8 as f32;
        let mut wanted = BOOL(1);
        unsafe {
            let _ = SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                Some(&mut wanted as *mut _ as _),
                Default::default(),
            );
        }
        let part = if wanted.as_bool() { (start.elapsed().as_secs_f32() / SLIDE).min(1.0) } else { 1.0 };
        self.view.open = from + (to - from) * (1.0 - (1.0 - part).powi(3));
        if part >= 1.0 {
            self.view.open = to;
            self.slide = None;
            unsafe {
                let _ = KillTimer(Some(self.hwnd), SLIDE_TIMER);
            }
        }
        self.fit();
    }

    fn set_range(&mut self, min: u32, max: u32) {
        CORE.set_range(min, max);
        (self.view.settings.min, self.view.settings.max) = CORE.range();
        self.redraw();
    }

    /// A number that does not fit the other end goes back to the old one.
    fn finish_typing(&mut self, keep: bool) {
        let Some((item, text)) = self.view.typing.take() else { return };
        let (min, max) = (self.view.settings.min, self.view.settings.max);
        match (text.parse::<u32>(), item) {
            (Ok(n), Item::Min) if keep && (CPS_MIN..=max).contains(&n) => self.set_range(n, max),
            (Ok(n), Item::Max) if keep && (min..=CPS_MAX).contains(&n) => self.set_range(min, n),
            _ => {}
        }
        self.view.settings.save();
        self.redraw();
    }

    fn choose(&mut self, trigger: Trigger) {
        self.view.settings.trigger = trigger;
        self.view.listening = false;
        self.view.settings.save();
        CORE.set_trigger(trigger);
        self.redraw();
    }

    /// True: the key was for us, Windows shall not use it.
    fn key(&mut self, vk: u8, l: LPARAM) -> bool {
        let repeated = l.0 & 1 << 30 != 0;
        if self.view.listening {
            if !is_modifier(vk) && !repeated {
                self.choose(Trigger::Key { vk, mods: input::modifiers() });
            }
            return true;
        }
        let key = VIRTUAL_KEY(vk as u16);
        match key {
            VK_TAB => {
                self.finish_typing(true);
                let items = self.view.items();
                let back = input::modifiers() & crate::core::SHIFT != 0;
                let next = match self.view.focus.and_then(|f| items.iter().position(|i| *i == f)) {
                    None if back => items.len() - 1,
                    None => 0,
                    Some(at) => (at + if back { items.len() - 1 } else { 1 }) % items.len(),
                };
                self.view.focus = Some(items[next]);
                self.redraw();
            }
            VK_RETURN | VK_ESCAPE if self.view.typing.is_some() => self.finish_typing(key == VK_RETURN),
            VK_RETURN | VK_SPACE if !repeated => {
                if let Some(item) = self.view.focus {
                    self.use_item(item);
                }
            }
            VK_BACK => {
                if let Some((_, text)) = &mut self.view.typing {
                    text.pop();
                    self.redraw();
                }
            }
            _ => return false,
        }
        true
    }

    fn character(&mut self, code: u32) {
        let digit = char::from_u32(code).filter(char::is_ascii_digit);
        if let (Some((_, text)), Some(digit)) = (&mut self.view.typing, digit)
            && text.len() < 2
        {
            text.push(digit);
            self.redraw();
        }
    }
}

//! The picture: sizes, colours and where each control stands. Draws on any Direct2D target, window or image.

use crate::core::SLIDER_MAX;
use crate::settings::Settings;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::{Interface, Result, w};
use windows_numerics::Vector2;

// Orange and black. Values of the dark INKREALM theme, with a blacker page.
const PAGE: u32 = 0x0F0F10;
const CARD: u32 = 0x1B1B1D;
const CONTROL: u32 = 0x2C2C2F;
const CONTROL_HOVER: u32 = 0x3A3A3E;
const LINE: u32 = 0x38383B;
const TRACK: u32 = 0x4A4A4E;
const TEXT: u32 = 0xF5F5F5;
const MUTED: u32 = 0xA3A3A3;
const ORANGE: u32 = 0xFA680B;
const ORANGE_HOVER: u32 = 0xFF7A24;
const ORANGE_TEXT: u32 = 0xFF8C4E;
const WHITE: u32 = 0xFFFFFF;

pub const WIDTH: f32 = 240.0;
pub const TITLE: f32 = 36.0;
const PANEL_TOP: f32 = 124.0;
const PANEL: f32 = 212.0;
const HANDLE: f32 = 24.0;

const TRACK_LEFT: f32 = 29.0;
const TRACK_RIGHT: f32 = 211.0;
const TRACK_Y: f32 = 176.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Item {
    Close,
    Power,
    Handle,
    Min,
    Max,
    Slider,
    Auto,
    Right,
    OnTop,
    Trigger,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    fn has(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    fn d2d(self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.h }
    }
    fn grow(self, by: f32) -> Rect {
        rect(self.x - by, self.y - by, self.w + 2.0 * by, self.h + 2.0 * by)
    }
}

pub struct View {
    pub on: bool,
    pub cps: u32,
    pub settings: Settings,
    /// 0 closed, 1 open.
    pub open: f32,
    pub hover: Option<Item>,
    /// Reached with the Tab key, drawn with a ring.
    pub focus: Option<Item>,
    /// Number that is being typed.
    pub typing: Option<(Item, String)>,
    /// The next key or mouse button becomes the switch.
    pub listening: bool,
}

impl View {
    pub fn new(settings: Settings) -> Self {
        let open = settings.open as u8 as f32;
        View { on: false, cps: 0, settings, open, hover: None, focus: None, typing: None, listening: false }
    }

    pub fn height(&self) -> f32 {
        PANEL_TOP + PANEL * self.open + HANDLE
    }

    /// Order of the Tab key.
    pub fn items(&self) -> &'static [Item] {
        use Item::*;
        if self.open > 0.99 {
            &[Power, Min, Max, Auto, Right, OnTop, Trigger, Handle, Close]
        } else {
            &[Power, Handle, Close]
        }
    }

    fn place(&self, item: Item) -> Rect {
        match item {
            Item::Close => rect(WIDTH - 32.0, 4.0, 28.0, 28.0),
            Item::Power => rect(18.0, 46.0, 64.0, 64.0),
            Item::Handle => rect(0.0, self.height() - HANDLE, WIDTH, HANDLE),
            Item::Min => rect(134.0, 131.0, 36.0, 28.0),
            Item::Max => rect(184.0, 131.0, 36.0, 28.0),
            Item::Slider => rect(TRACK_LEFT - 12.0, TRACK_Y - 13.0, TRACK_RIGHT - TRACK_LEFT + 24.0, 26.0),
            Item::Auto => rect(8.0, 194.0, WIDTH - 16.0, 34.0),
            Item::Right => rect(8.0, 228.0, WIDTH - 16.0, 34.0),
            Item::OnTop => rect(8.0, 262.0, WIDTH - 16.0, 34.0),
            Item::Trigger => rect(100.0, 299.0, 120.0, 28.0),
        }
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<Item> {
        // The handle covers the settings while they slide, so it is asked first.
        [Item::Handle, Item::Close]
            .into_iter()
            .chain(self.items().iter().copied())
            .chain((self.open > 0.99).then_some(Item::Slider))
            .find(|i| self.place(*i).has(x, y))
    }

    pub fn slider_value(x: f32) -> u32 {
        let part = ((x - TRACK_LEFT) / (TRACK_RIGHT - TRACK_LEFT)).clamp(0.0, 1.0);
        1 + (part * (SLIDER_MAX - 1) as f32).round() as u32
    }

    fn slider_x(value: u32) -> f32 {
        TRACK_LEFT + (value.min(SLIDER_MAX) - 1) as f32 / (SLIDER_MAX - 1) as f32 * (TRACK_RIGHT - TRACK_LEFT)
    }

    /// Which end of the range a press on the slider moves. True: the slow end.
    pub fn slider_moves_min(&self, x: f32) -> bool {
        let (a, b) = (Self::slider_x(self.settings.min), Self::slider_x(self.settings.max));
        if a == b { x < a } else { (x - a).abs() < (x - b).abs() }
    }

    pub fn draw(&self, to: &ID2D1RenderTarget, kit: &Kit) -> Result<()> {
        let p = Pen { to, kit };
        unsafe { to.Clear(Some(&color(PAGE))) };
        self.draw_top(&p)?;
        if self.open > 0.0 {
            let bottom = self.height() - HANDLE;
            unsafe {
                to.PushAxisAlignedClip(
                    &rect(0.0, PANEL_TOP, WIDTH, bottom - PANEL_TOP).d2d(),
                    D2D1_ANTIALIAS_MODE_ALIASED,
                )
            };
            let done = self.draw_settings(&p);
            unsafe { to.PopAxisAlignedClip() };
            done?;
        }
        let handle = self.place(Item::Handle);
        let (x, y) = (WIDTH / 2.0, handle.y + HANDLE / 2.0 + if self.open > 0.5 { 2.0 } else { -2.0 });
        let tip = if self.open > 0.5 { -4.5 } else { 4.5 };
        let ink = if self.hover == Some(Item::Handle) { TEXT } else { MUTED };
        p.line((x - 6.0, y), (x, y + tip), 1.75, ink)?;
        p.line((x, y + tip), (x + 6.0, y), 1.75, ink)?;
        if let Some(item) = self.focus {
            let r = self.place(item);
            match item {
                Item::Power => p.ring((r.x + r.w / 2.0, r.y + r.h / 2.0), r.w / 2.0 + 3.5, 2.0, WHITE)?,
                Item::Handle => p.frame(r.grow(-4.0), 6.0, 2.0, WHITE)?,
                Item::Auto | Item::Right | Item::OnTop => p.frame(r.grow(-2.0), 8.0, 2.0, WHITE)?,
                _ => p.frame(r.grow(2.0), 9.0, 2.0, WHITE)?,
            }
        }
        Ok(())
    }

    fn draw_top(&self, p: &Pen) -> Result<()> {
        p.arrow(18.0, 11.0, 14.0, ORANGE)?;
        p.text("iClick", rect(37.0, 0.0, 120.0, TITLE), &p.kit.title, TEXT)?;

        let close = self.place(Item::Close);
        let hot = self.hover == Some(Item::Close);
        if hot {
            p.fill(close, 8.0, CONTROL)?;
        }
        let (cx, cy, ink) = (close.x + 14.0, close.y + 14.0, if hot { TEXT } else { MUTED });
        p.line((cx - 4.0, cy - 4.0), (cx + 4.0, cy + 4.0), 1.5, ink)?;
        p.line((cx + 4.0, cy - 4.0), (cx - 4.0, cy + 4.0), 1.5, ink)?;

        let power = self.place(Item::Power);
        let (at, hot) = ((power.x + 32.0, power.y + 32.0), self.hover == Some(Item::Power));
        if self.on {
            p.disc(at, 32.0, if hot { ORANGE_HOVER } else { ORANGE })?;
        } else {
            p.disc(at, 32.0, if hot { CONTROL_HOVER } else { CONTROL })?;
            p.ring(at, 31.5, 1.0, TRACK)?;
        }
        p.power_sign(at, if self.on { WHITE } else { MUTED })?;

        let live = self.on && self.cps > 0;
        let ink = if live {
            ORANGE_TEXT
        } else if self.cps > 0 {
            TEXT
        } else {
            MUTED
        };
        p.text(&format!("{:02}", self.cps.min(99)), rect(98.0, 42.0, 64.0, 48.0), &p.kit.number, ink)?;
        p.text("ครั้ง/วินาที", rect(160.0, 59.0, 76.0, 24.0), &p.kit.small, MUTED)?;
        let status = match (self.on, live) {
            (false, _) => "ปิดอยู่",
            (true, false) if self.settings.auto => "เริ่มเมื่อไปหน้าต่างอื่น",
            (true, false) if self.settings.right => "กดปุ่มขวาค้างไว้",
            (true, false) => "กดปุ่มซ้ายค้างไว้",
            (true, true) => "กำลังคลิก",
        };
        p.text(status, rect(99.0, 88.0, 136.0, 24.0), &p.kit.body, if self.on { TEXT } else { MUTED })
    }

    fn draw_settings(&self, p: &Pen) -> Result<()> {
        let s = &self.settings;
        p.fill(rect(8.0, PANEL_TOP, WIDTH - 16.0, PANEL - 4.0), 12.0, CARD)?;

        p.text("ความเร็วคลิก", rect(20.0, 128.0, 110.0, 34.0), &p.kit.body, TEXT)?;
        for (item, value) in [(Item::Min, s.min), (Item::Max, s.max)] {
            let r = self.place(item);
            let typed = self.typing.as_ref().filter(|(i, _)| *i == item).map(|(_, t)| t.as_str());
            p.fill(r, 7.0, if self.hover == Some(item) { CONTROL_HOVER } else { CONTROL })?;
            if typed.is_some() {
                p.frame(r.grow(-0.75), 6.5, 1.5, ORANGE)?;
            }
            let shown = typed.map_or_else(|| value.to_string(), |t| format!("{t}|"));
            p.text(&shown, r, &p.kit.center, TEXT)?;
        }
        p.line((174.0, 145.0), (180.0, 145.0), 1.5, MUTED)?;

        let (a, b) = (Self::slider_x(s.min), Self::slider_x(s.max));
        p.fill(rect(TRACK_LEFT - 2.0, TRACK_Y - 2.0, TRACK_RIGHT - TRACK_LEFT + 4.0, 4.0), 2.0, TRACK)?;
        p.fill(rect(a, TRACK_Y - 2.0, b - a, 4.0), 2.0, ORANGE)?;
        for x in [a, b] {
            // The dark edge keeps two ends apart that stand close together.
            p.disc((x, TRACK_Y), 10.0, CARD)?;
            p.disc((x, TRACK_Y), 8.0, WHITE)?;
        }

        for (item, name, on) in [
            (Item::Auto, "คลิกเองไม่ต้องกดค้าง", s.auto),
            (Item::Right, "ใช้ปุ่มขวา", s.right),
            (Item::OnTop, "อยู่บนสุดเสมอ", s.on_top),
        ] {
            let r = self.place(item);
            p.line((20.0, r.y), (WIDTH - 8.0, r.y), 1.0, LINE)?;
            p.text(name, rect(20.0, r.y, 150.0, r.h), &p.kit.body, TEXT)?;
            let knob = rect(184.0, r.y + 7.0, 36.0, 20.0);
            let hot = self.hover == Some(item);
            p.fill(
                knob,
                10.0,
                match (on, hot) {
                    (true, false) => ORANGE,
                    (true, true) => ORANGE_HOVER,
                    (false, false) => TRACK,
                    (false, true) => 0x5A5A5F,
                },
            )?;
            p.disc((if on { 210.0 } else { 194.0 }, r.y + 17.0), 8.0, WHITE)?;
        }

        let r = self.place(Item::Trigger);
        p.line((20.0, 296.0), (WIDTH - 8.0, 296.0), 1.0, LINE)?;
        p.text("ปุ่มเปิดปิด", rect(20.0, 296.0, 110.0, 34.0), &p.kit.body, TEXT)?;
        p.fill(r, 7.0, if self.hover == Some(Item::Trigger) { CONTROL_HOVER } else { CONTROL })?;
        if self.listening {
            p.frame(r.grow(-0.75), 6.5, 1.5, ORANGE)?;
        }
        let name = if self.listening { "กดปุ่มใหม่".to_string() } else { s.trigger.label() };
        p.text(&name, r, &p.kit.key, TEXT)
    }
}

fn color(rgb: u32) -> D2D1_COLOR_F {
    let part = |shift: u32| (rgb >> shift & 0xFF) as f32 / 255.0;
    D2D1_COLOR_F { r: part(16), g: part(8), b: part(0), a: 1.0 }
}

/// Fonts and shapes that are made once.
pub struct Kit {
    pub d2d: ID2D1Factory,
    title: IDWriteTextFormat,
    number: IDWriteTextFormat,
    body: IDWriteTextFormat,
    small: IDWriteTextFormat,
    center: IDWriteTextFormat,
    key: IDWriteTextFormat,
    round: ID2D1StrokeStyle,
}

static FONTS: [&[u8]; 2] = [
    include_bytes!("../assets/fonts/NotoSansThaiLooped-500.ttf"),
    include_bytes!("../assets/fonts/NotoSansThaiLooped-700.ttf"),
];

impl Kit {
    pub fn new() -> Result<Self> {
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let write: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let loader = write.CreateInMemoryFontFileLoader()?;
            write.RegisterFontFileLoader(&loader)?;
            let set = write.CreateFontSetBuilder()?;
            for font in FONTS {
                let file =
                    loader.CreateInMemoryFontFileReference(&write, font.as_ptr() as _, font.len() as u32, None)?;
                set.AddFontFile(&file)?;
            }
            let fonts: IDWriteFontCollection = write.CreateFontCollectionFromFontSet(&set.CreateFontSet()?)?.cast()?;
            let format = |size: f32, weight, align| -> Result<IDWriteTextFormat> {
                let f = write.CreateTextFormat(
                    w!("Noto Sans Thai Looped"),
                    &fonts,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!("th-TH"),
                )?;
                f.SetTextAlignment(align)?;
                f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                Ok(f)
            };
            let (medium, bold) = (DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_BOLD);
            let (left, center) = (DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_CENTER);
            Ok(Kit {
                title: format(13.0, bold, left)?,
                number: format(44.0, bold, left)?,
                body: format(13.0, medium, left)?,
                small: format(12.0, medium, left)?,
                center: format(13.0, medium, center)?,
                key: format(12.0, medium, center)?,
                round: d2d.CreateStrokeStyle(
                    &D2D1_STROKE_STYLE_PROPERTIES {
                        startCap: D2D1_CAP_STYLE_ROUND,
                        endCap: D2D1_CAP_STYLE_ROUND,
                        lineJoin: D2D1_LINE_JOIN_ROUND,
                        miterLimit: 1.0,
                        ..Default::default()
                    },
                    None,
                )?,
                d2d,
            })
        }
    }
}

struct Pen<'a> {
    to: &'a ID2D1RenderTarget,
    kit: &'a Kit,
}

type Point = (f32, f32);

impl Pen<'_> {
    fn ink(&self, rgb: u32) -> Result<ID2D1SolidColorBrush> {
        unsafe { self.to.CreateSolidColorBrush(&color(rgb), None) }
    }

    fn fill(&self, r: Rect, radius: f32, rgb: u32) -> Result<()> {
        let shape = D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius };
        unsafe { self.to.FillRoundedRectangle(&shape, &self.ink(rgb)?) };
        Ok(())
    }

    fn frame(&self, r: Rect, radius: f32, width: f32, rgb: u32) -> Result<()> {
        let shape = D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius };
        unsafe { self.to.DrawRoundedRectangle(&shape, &self.ink(rgb)?, width, None) };
        Ok(())
    }

    fn disc(&self, at: Point, radius: f32, rgb: u32) -> Result<()> {
        let shape = D2D1_ELLIPSE { point: Vector2 { x: at.0, y: at.1 }, radiusX: radius, radiusY: radius };
        unsafe { self.to.FillEllipse(&shape, &self.ink(rgb)?) };
        Ok(())
    }

    fn ring(&self, at: Point, radius: f32, width: f32, rgb: u32) -> Result<()> {
        let shape = D2D1_ELLIPSE { point: Vector2 { x: at.0, y: at.1 }, radiusX: radius, radiusY: radius };
        unsafe { self.to.DrawEllipse(&shape, &self.ink(rgb)?, width, None) };
        Ok(())
    }

    fn line(&self, a: Point, b: Point, width: f32, rgb: u32) -> Result<()> {
        let v = |p: Point| Vector2 { x: p.0, y: p.1 };
        unsafe { self.to.DrawLine(v(a), v(b), &self.ink(rgb)?, width, &self.kit.round) };
        Ok(())
    }

    fn text(&self, text: &str, r: Rect, format: &IDWriteTextFormat, rgb: u32) -> Result<()> {
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            self.to.DrawText(
                &wide,
                format,
                &r.d2d(),
                &self.ink(rgb)?,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            )
        };
        Ok(())
    }

    fn power_sign(&self, (x, y): Point, rgb: u32) -> Result<()> {
        const R: f32 = 12.0;
        let (dx, dy) = (R * 0.64, R * 0.768);
        unsafe {
            let shape = self.kit.d2d.CreatePathGeometry()?;
            let path = shape.Open()?;
            path.BeginFigure(Vector2 { x: x + dx, y: y - dy + 1.0 }, D2D1_FIGURE_BEGIN_HOLLOW);
            path.AddArc(&D2D1_ARC_SEGMENT {
                point: Vector2 { x: x - dx, y: y - dy + 1.0 },
                size: D2D_SIZE_F { width: R, height: R },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: D2D1_ARC_SIZE_LARGE,
            });
            path.EndFigure(D2D1_FIGURE_END_OPEN);
            path.Close()?;
            self.to.DrawGeometry(&shape, &self.ink(rgb)?, 3.5, &self.kit.round);
        }
        self.line((x, y - R - 2.0), (x, y - 1.0), 3.5, rgb)
    }

    /// The mark of iClick: a mouse arrow in a box of `size`.
    fn arrow(&self, x: f32, y: f32, size: f32, rgb: u32) -> Result<()> {
        const SHAPE: [Point; 7] =
            [(0.12, 0.0), (0.12, 0.86), (0.35, 0.66), (0.5, 1.0), (0.67, 0.92), (0.52, 0.6), (0.82, 0.58)];
        let at = |(px, py): Point| Vector2 { x: x + px * size, y: y + py * size };
        unsafe {
            let shape = self.kit.d2d.CreatePathGeometry()?;
            let path = shape.Open()?;
            path.BeginFigure(at(SHAPE[0]), D2D1_FIGURE_BEGIN_FILLED);
            for point in &SHAPE[1..] {
                path.AddLine(at(*point));
            }
            path.EndFigure(D2D1_FIGURE_END_CLOSED);
            path.Close()?;
            let ink = self.ink(rgb)?;
            self.to.FillGeometry(&shape, &ink, None);
            // The same colour around it makes the corners soft.
            self.to.DrawGeometry(&shape, &ink, size * 0.1, &self.kit.round);
        }
        Ok(())
    }
}

/// The picture of the program file: the mark on a black tile, `size` points wide.
pub fn draw_icon(to: &ID2D1RenderTarget, kit: &Kit, size: f32) -> Result<()> {
    let p = Pen { to, kit };
    unsafe { to.Clear(None) };
    p.fill(rect(0.0, 0.0, size, size), size * 0.22, PAGE)?;
    p.arrow(size * 0.19, size * 0.16, size * 0.68, ORANGE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_and_number_agree() {
        for value in 1..=SLIDER_MAX {
            assert_eq!(View::slider_value(View::slider_x(value)), value);
        }
        assert_eq!(View::slider_x(99), TRACK_RIGHT);
        assert_eq!((View::slider_value(-50.0), View::slider_value(999.0)), (1, SLIDER_MAX));
    }

    #[test]
    fn closed_settings_take_no_clicks() {
        let mut view = View::new(Settings::default());
        assert_eq!(view.hit(200.0, 145.0), Some(Item::Handle));
        view.open = 1.0;
        assert_eq!(view.hit(200.0, 145.0), Some(Item::Max));
        assert_eq!(view.hit(100.0, view.height() - 5.0), Some(Item::Handle));
    }

    #[test]
    fn controls_do_not_overlap() {
        let mut view = View::new(Settings::default());
        view.open = 1.0;
        let all: Vec<_> = view.items().iter().chain([&Item::Slider]).map(|i| (*i, view.place(*i))).collect();
        for (i, (a, ra)) in all.iter().enumerate() {
            for (b, rb) in &all[i + 1..] {
                let apart = ra.x + ra.w <= rb.x || rb.x + rb.w <= ra.x || ra.y + ra.h <= rb.y || rb.y + rb.h <= ra.y;
                assert!(apart, "{a:?} and {b:?}");
            }
        }
    }
}

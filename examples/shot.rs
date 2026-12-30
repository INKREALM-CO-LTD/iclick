//! Draws the window in its states, and the icon, to PNG files without opening a window.
//! `cargo run --example shot -- <folder>`

use iclick::core::{CTRL, SHIFT, Trigger};
use iclick::settings::Settings;
use iclick::view::{Item, Kit, View, WIDTH, draw_icon};
use windows::Win32::Foundation::GENERIC_WRITE;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::core::{HSTRING, Result};

fn png(
    file: String,
    width: u32,
    height: u32,
    scale: f32,
    kit: &Kit,
    draw: impl Fn(&ID2D1RenderTarget) -> Result<()>,
) -> Result<()> {
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let bitmap = wic.CreateBitmap(width, height, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
        let target = kit.d2d.CreateWicBitmapRenderTarget(
            &bitmap,
            &D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0 * scale,
                dpiY: 96.0 * scale,
                ..Default::default()
            },
        )?;
        target.BeginDraw();
        draw(&target)?;
        target.EndDraw(None, None)?;
        let stream = wic.CreateStream()?;
        stream.InitializeFromFilename(&HSTRING::from(&file), GENERIC_WRITE.0)?;
        let encoder = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.unwrap();
        frame.Initialize(None)?;
        frame.SetSize(width, height)?;
        let mut format = GUID_WICPixelFormat32bppBGRA;
        frame.SetPixelFormat(&mut format)?;
        frame.WriteSource(&bitmap, std::ptr::null())?;
        frame.Commit()?;
        encoder.Commit()?;
    }
    println!("{file}");
    Ok(())
}

/// Pictures of the short film in the README. Each line of `film.txt`: file, time in ms, place of the mouse.
/// `scripts/pictures.py` puts them together.
fn film(folder: &str, kit: &Kit) -> Result<()> {
    let (power, handle, auto, game) = ((50.0, 78.0), (120.0, 136.0), (202.0, 211.0), (300.0, 150.0));
    let mut v = View::new(Settings { min: 17, max: 20, ..Default::default() });
    let mut list = String::new();
    let mut number = 0;
    let mut frame = |v: &View, ms: u32, (x, y): (f32, f32)| -> Result<()> {
        let file = format!("film-{number:03}.png");
        number += 1;
        list += &format!("{file} {ms} {x} {y}\n");
        let (w, h) = ((WIDTH * 2.0) as u32, (v.height() * 2.0) as u32);
        png(format!("{folder}/{file}"), w, h, 2.0, kit, |t| v.draw(t, kit))
    };
    let between = |a: (f32, f32), b: (f32, f32), part: f32| (a.0 + (b.0 - a.0) * part, a.1 + (b.1 - a.1) * part);
    const STEPS: [f32; 6] = [0.3, 0.6, 0.8, 0.92, 0.98, 1.0];

    frame(&v, 900, (190.0, 100.0))?;
    for part in STEPS {
        frame(&v, 40, between((190.0, 100.0), handle, part))?;
    }
    frame(&v, 300, handle)?;
    for part in STEPS {
        v.open = part;
        frame(&v, 40, handle)?;
    }
    frame(&v, 700, handle)?;
    for part in STEPS {
        frame(&v, 40, between(handle, auto, part))?;
    }
    frame(&v, 300, auto)?;
    v.settings.auto = true;
    frame(&v, 900, auto)?;
    for part in STEPS {
        frame(&v, 40, between(auto, power, part))?;
    }
    frame(&v, 300, power)?;
    v.on = true;
    frame(&v, 900, power)?;
    for part in STEPS {
        frame(&v, 40, between(power, game, part))?;
    }
    for cps in [17, 18, 18, 19, 18, 17, 18, 19, 20, 19, 18, 18, 19, 18, 17, 18] {
        v.cps = cps;
        frame(&v, 160, game)?;
    }
    (v.on, v.cps) = (false, 0);
    frame(&v, 1200, game)?;
    std::fs::write(format!("{folder}/film.txt"), list).expect("film.txt");
    Ok(())
}

fn main() -> Result<()> {
    let folder = std::env::args().nth(1).unwrap_or(".artifacts".into());
    std::fs::create_dir_all(&folder).expect("folder");
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let kit = Kit::new()?;
    let scale = 3.0;
    let view = |open: f32, change: fn(&mut View)| {
        let mut v = View::new(Settings::default());
        v.open = open;
        change(&mut v);
        v
    };
    let states = [
        ("1-closed-off", view(0.0, |_| {})),
        ("2-closed-clicking", view(0.0, |v| (v.on, v.cps) = (true, 11))),
        ("3-open-on", view(1.0, |v| v.on = true)),
        (
            "4-open-typing",
            view(1.0, |v| {
                (v.settings.right, v.settings.on_top, v.settings.max) = (true, false, 40);
                v.settings.trigger = Trigger::Key { vk: 0x77, mods: CTRL | SHIFT };
                v.typing = Some((Item::Min, "1".into()));
                v.focus = Some(Item::Trigger);
            }),
        ),
        ("5-open-listening", view(1.0, |v| (v.listening, v.hover) = (true, Some(Item::Handle)))),
        ("7-open-auto", view(1.0, |v| (v.on, v.settings.auto) = (true, true))),
        ("6-sliding", view(0.45, |v| v.on = true)),
    ];
    for (name, v) in &states {
        let (w, h) = ((WIDTH * scale) as u32, (v.height() * scale) as u32);
        png(format!("{folder}/{name}.png"), w, h, scale, &kit, |t| v.draw(t, &kit))?;
    }
    film(&folder, &kit)?;
    for size in [16u32, 20, 24, 32, 40, 48, 64, 128, 256] {
        png(format!("{folder}/icon-{size}.png"), size, size, 1.0, &kit, |t| draw_icon(t, &kit, size as f32))?;
    }
    Ok(())
}

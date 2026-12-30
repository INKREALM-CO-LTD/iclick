<div align="center">

<p><a href="README.md">ภาษาไทย</a> | <b>English</b></p>

<img src="docs/images/icon.png" width="96" alt="iClick" />

# iClick

**An auto clicker for Windows**
<br />One small file. No installer, no Java, opens at once.

<a href="https://github.com/INKREALM-CO-LTD/iclick/releases/latest/download/iClick-portable-win64.zip"><img alt="Download for Windows" src="https://img.shields.io/badge/Windows-Download-FA680B?style=for-the-badge&labelColor=0F0F10" height="40" /></a>

<img src="docs/images/demo.gif" width="560" alt="Open the settings, choose clicking without holding, switch it on" />

</div>

The screen of the program is in Thai. The table below names each setting.

## What it does

- **Hold to click**: hold the mouse button and it clicks for you, let go and it stops.
- **Press once**: it clicks by itself until you press the switch key again.
- **Speed as a range** from 1 to 99 clicks per second. Each click takes a random moment in that range.
- **Your own switch key**, on the keyboard or the mouse.
- **Measured speed** in large numbers.
- **Left, right or both buttons.**

## How to use it

1. Download, unpack the zip and open `iClick.exe`.
2. Press the arrow at the lower edge of the window for the settings.
3. Go to the window you want and press the mouse wheel once to switch it on.
4. Hold the left mouse button. Let go to stop.

To click without holding, turn on "คลิกเองไม่ต้องกดค้าง" and leave out step 4. Press the wheel again to stop.

## Settings

<div align="center"><img src="docs/images/settings.png" width="260" alt="iClick with open settings" /></div>

| On screen | Meaning | Default |
|---|---|---|
| ความเร็วคลิก | Clicks per second, slowest to fastest. Slider to 50, typed to 99 | 8 to 12 |
| คลิกเองไม่ต้องกดค้าง | Clicks without holding until you switch it off | off |
| ใช้ปุ่มขวา | Right button instead of left | off |
| อยู่บนสุดเสมอ | Window stays on top | on |
| ปุ่มเปิดปิด | Switch key: any key with Ctrl, Shift, Alt, Win, or mouse button 3, 4, 5 | mouse 3 (wheel) |

Settings are kept in `%APPDATA%\iClick\settings.txt`.

## Good to know

- While the window of iClick has the focus it neither clicks nor listens to the switch key. Click on another window first.
- A program that runs as administrator takes clicks only when iClick runs as administrator too.
- The file has no paid signature, so Windows warns at the first start. Check that it was built from this code: `gh attestation verify iClick-portable-win64.zip -R INKREALM-CO-LTD/iclick`
- Many game servers forbid auto clickers and ban for it. iClick has nothing that hides it from detection, and we will not add that.
- No network, no logging of keys.

## Build

Windows and [Rust](https://rustup.rs) with the MSVC toolchain:

```
cargo build --release
```

The program is `target\release\iClick.exe`. Tests and the map of the code: [CONTRIBUTING.md](CONTRIBUTING.md).

## Credits and license

The way it works follows [7Clicker](https://github.com/Ruffian7/7Clicker) by Ruffian7. All code and pictures are new.

[MIT License](LICENSE), INKREALM CO., LTD. Font and libraries of others: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

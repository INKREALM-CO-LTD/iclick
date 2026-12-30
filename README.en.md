<div align="center">

<p><a href="README.md">ภาษาไทย</a> | <b>English</b></p>

<img src="docs/images/icon.png" width="96" alt="iClick" />

# iClick

**An auto clicker for Windows**

<a href="https://github.com/INKREALM-CO-LTD/iclick/releases/latest/download/iClick-portable-win64.zip"><img alt="Download for Windows" src="https://img.shields.io/badge/Windows-Download-FA680B?style=for-the-badge&labelColor=3A3A3C" height="40" /></a>

<img src="docs/images/demo.gif" width="420" alt="Open the settings, choose clicking without holding, switch it on" />

</div>

## How to use it

1. Download, unpack the zip and open `iClick.exe`.
2. Go to the window you want and press the mouse wheel once to switch it on.
3. Hold the left mouse button and it clicks for you. Let go to stop.

To click without holding, turn on "คลิกเองไม่ต้องกดค้าง". The wheel then starts and stops it.

## Settings

Press the arrow at the lower edge of the window. The screen is in Thai:

| On screen | Meaning | Default |
|---|---|---|
| ความเร็วคลิก | Clicks per second, slowest to fastest, 1 to 99 | 8 to 12 |
| คลิกเองไม่ต้องกดค้าง | Clicks without holding until you switch it off | off |
| ใช้ปุ่มขวา | Right button instead of left | off |
| อยู่บนสุดเสมอ | Window stays on top | on |
| ปุ่มเปิดปิด | Switch key: keyboard or mouse button 3, 4, 5 | mouse 3 (wheel) |

## If it does not work

- **The switch key does nothing:** click on another window first. iClick waits while its own window has the focus.
- **No clicks in some programs:** right-click `iClick.exe` and choose Run as administrator.
- **Windows warns at the first start:** the file has no digital signature. Choose More info, then Run anyway.
- **Online games:** many forbid auto clickers and may ban you. Read the rules first.

## Build

Windows and [Rust](https://rustup.rs). Tests: [CONTRIBUTING.md](CONTRIBUTING.md).

```
cargo build --release
```

## License

[MIT](LICENSE), INKREALM CO., LTD. The idea comes from [7Clicker](https://github.com/Ruffian7/7Clicker), all code is new. Font and libraries of others: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

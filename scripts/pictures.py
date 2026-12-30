"""Makes the icon and the pictures of the README from what `cargo run --example shot` drew into .artifacts.

Usage: python scripts/pictures.py     (needs Pillow)
"""
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
DRAWN, OUT = ROOT / ".artifacts", ROOT / "docs/images"
OUT.mkdir(parents=True, exist_ok=True)


def window(file: Path, radius: int) -> Image.Image:
    """The picture of a window with the round corners and the thin edge that Windows 11 gives it."""
    image = Image.open(file).convert("RGBA")
    big = Image.new("L", (image.width * 4, image.height * 4), 0)
    ImageDraw.Draw(big).rounded_rectangle((0, 0, big.width - 1, big.height - 1), radius * 4, fill=255)
    image.putalpha(big.resize(image.size, Image.LANCZOS))
    return image


def pointer() -> Image.Image:
    shape = [(0, 0), (0, 17), (4, 13), (7, 20), (10, 19), (7, 12), (12, 12)]
    big = Image.new("RGBA", (14 * 8, 22 * 8))
    ImageDraw.Draw(big).polygon([(x * 8 + 6, y * 8 + 6) for x, y in shape], fill="white", outline="black", width=8)
    return big.resize((28, 44), Image.LANCZOS)


icons = [Image.open(DRAWN / f"icon-{s}.png").convert("RGBA") for s in (256, 128, 64, 48, 40, 32, 24, 20, 16)]
icons[0].save(ROOT / "assets/icon.ico", sizes=[i.size for i in icons], append_images=icons[1:])
icons[0].save(OUT / "icon.png")
window(DRAWN / "7-open-auto.png", 24).save(OUT / "settings.png", optimize=True)

SIZE, AT, mouse = (760, 780), (90, 30), pointer()
frames, times = [], []
for line in (DRAWN / "film.txt").read_text().split("\n")[:-1]:
    file, ms, x, y = line.split()
    page = Image.new("RGBA", SIZE, "#D9D9DC")
    page.alpha_composite(window(DRAWN / file, 16), AT)
    page.alpha_composite(mouse, (int(float(x) * 2) + AT[0], int(float(y) * 2) + AT[1]))
    frames.append(page.convert("RGB"))
    times.append(int(ms))
# One palette for all frames: without it the orange flickers.
colours = Image.new("RGB", (SIZE[0], SIZE[1] * 2))
colours.paste(frames[0], (0, 0))
colours.paste(frames[-5], (0, SIZE[1]))
palette = colours.quantize(128, dither=Image.Dither.NONE)
flat = [f.quantize(palette=palette, dither=Image.Dither.NONE) for f in frames]
flat[0].save(OUT / "demo.gif", save_all=True, append_images=flat[1:], duration=times, loop=0, optimize=True)

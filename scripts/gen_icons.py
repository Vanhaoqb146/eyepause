"""Generate crisp anti-aliased EyePause brand app & tray icons using Pillow."""
from __future__ import annotations

import math
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "src-tauri" / "icons"
OUT.mkdir(parents=True, exist_ok=True)


def draw_emblem(
    size: int,
    fg: tuple[int, int, int, int],
    bg: tuple[int, int, int, int] | None,
    corner_ratio: float = 0.22,
    pad_ratio: float = 0.18,
    stroke_ratio: float = 0.105,
) -> Image.Image:
    scale = 4
    s = size * scale
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)

    if bg is not None:
        r = int(s * corner_ratio)
        draw.rounded_rectangle([0, 0, s - 1, s - 1], radius=r, fill=bg)

    cx = s / 2.0
    cy = s / 2.0
    radius = s * (0.5 - pad_ratio)
    stroke = max(scale * 1.35 if size <= 24 else scale, s * stroke_ratio)
    half_sw = stroke / 2.0

    # Open ring at the top (gap ~68 degrees centered at -90 deg / 270 deg)
    bbox = [cx - radius, cy - radius, cx + radius, cy + radius]
    # PIL arc draws clockwise from 3 o'clock = 0 deg. Top is 270 deg.
    start_deg = 270 + 34
    end_deg = 270 - 34 + 360
    draw.arc(bbox, start=start_deg, end=end_deg, fill=fg, width=int(round(stroke)))

    # Rounded endcaps for the open ring
    cap_r = radius - half_sw * 0.98
    for deg in (start_deg, end_deg):
        rad = math.radians(deg)
        ex = cx + cap_r * math.cos(rad)
        ey = cy + cap_r * math.sin(rad)
        draw.ellipse([ex - half_sw, ey - half_sw, ex + half_sw, ey + half_sw], fill=fg)

    # Two centered vertical rounded pause bars
    bar_w = stroke * 0.92
    bar_h = radius * 0.78
    bar_gap = radius * 0.34
    top_y = cy - bar_h / 2.0 + radius * 0.04
    bot_y = top_y + bar_h
    for sign in (-1, 1):
        bx = cx + sign * (bar_gap / 2.0 + bar_w / 2.0)
        draw.rounded_rectangle(
            [bx - bar_w / 2.0, top_y, bx + bar_w / 2.0, bot_y],
            radius=bar_w / 2.0,
            fill=fg,
        )

    return img.resize((size, size), Image.Resampling.LANCZOS)


def save_ico(path: Path, frames: list[Image.Image]) -> None:
    sizes = [(im.width, im.height) for im in frames]
    # Pillow writes multi-size ICO using the largest image + append_images
    ordered = sorted(frames, key=lambda im: im.width, reverse=True)
    ordered[0].save(
        path,
        format="ICO",
        sizes=sizes,
        append_images=ordered[1:],
    )


def main() -> None:
    app_bg = (36, 107, 84, 255)  # #246B54 deep eucalyptus
    white = (255, 255, 255, 255)
    tray_dark_fg = (238, 246, 241, 255)  # #EEF6F1 crisp for dark taskbar
    tray_light_fg = (23, 42, 34, 255)  # #172A22 crisp for light taskbar
    tray_paused_fg = (217, 155, 56, 255)  # #D99B38 amber paused state

    app_sizes = [16, 24, 32, 48, 256]
    app_frames = [
        draw_emblem(sz, white, app_bg, corner_ratio=0.22, pad_ratio=0.20, stroke_ratio=0.095)
        for sz in app_sizes
    ]
    save_ico(OUT / "icon.ico", app_frames)
    app_frames[-1].save(OUT / "icon.png", format="PNG")

    tray_sizes = [16, 24, 32]
    for name, color in (
        ("tray-dark.ico", tray_dark_fg),
        ("tray-light.ico", tray_light_fg),
        ("tray-paused.ico", tray_paused_fg),
    ):
        frames = [
            draw_emblem(
                sz,
                color,
                None,
                pad_ratio=0.10,
                stroke_ratio=0.135 if sz <= 16 else 0.12,
            )
            for sz in tray_sizes
        ]
        save_ico(OUT / name, frames)

    print("Generated icons in", OUT)
    for p in sorted(OUT.iterdir()):
        print(f"  {p.name}: {p.stat().st_size} bytes")


if __name__ == "__main__":
    main()

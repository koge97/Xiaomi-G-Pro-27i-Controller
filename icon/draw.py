"""Draws the icon: a monitor with its Mini LED zones lighting up. Usage: python draw.py"""
import math
from pathlib import Path
from PIL import Image, ImageDraw

HERE = Path(__file__).parent
K = 8  # oversampling


def mix(a, b, t):
    t = max(0.0, min(1.0, t))
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def gradient(n, a, b):
    im = Image.new("RGB", (64, 64))
    im.putdata([mix(a, b, (x + y) / 126) for y in range(64) for x in range(64)])
    return im.resize((n, n), Image.BICUBIC)


def icon(n):
    """Each size is drawn separately, aligned to its own pixels."""
    N = n * K
    out = Image.new("RGBA", (N, N))
    px = lambda v: round(v) * K  # whole-pixel positions
    border = max(1, round(n * 0.055))
    x0, x1 = round(n * 0.04), n - round(n * 0.04)
    y0, y1 = round(n * 0.12), round(n * 0.76)

    # Stand
    d = ImageDraw.Draw(out)
    c, neck, base = n / 2, max(2, round(n * 0.16)), max(6, round(n * 0.44))
    thick = max(1, round(n * 0.06))
    y2 = y1 + max(1, round(n * 0.08))
    left = round(c - neck / 2)
    d.rectangle([px(left), px(y1), px(n - left) - 1, px(y2)], fill=(122, 132, 168, 255))
    left = round(c - base / 2)
    d.rounded_rectangle([px(left), px(y2), px(n - left) - 1, px(y2 + thick) - 1], radius=thick * K / 2, fill=(168, 178, 210, 255))

    # Frame
    m = Image.new("L", (N, N))
    ImageDraw.Draw(m).rounded_rectangle([px(x0), px(y0), px(x1) - 1, px(y1) - 1], radius=max(2, n * 0.09) * K, fill=255)
    out.paste(gradient(N, (70, 150, 255), (138, 70, 240)), (0, 0), m)

    # Screen and zones
    a0, b0, a1, b1 = x0 + border, y0 + border, x1 - border, y1 - border
    d.rounded_rectangle([px(a0), px(b0), px(a1) - 1, px(b1) - 1], radius=max(1, n * 0.045) * K, fill=(12, 15, 32, 255))
    cols, rows = (3, 2) if n < 24 else (4, 3) if n < 48 else (6, 4) if n < 128 else (8, 5)
    gap = max(1, round(n * 0.02))
    w, h = a1 - a0 - 2 * gap, b1 - b0 - 2 * gap
    for f in range(rows):
        for q in range(cols):
            u, v = (q + 0.5) / cols, (f + 0.5) / rows
            light = max(0.0, 1 - math.hypot((u - 0.74) * 1.25, v - 0.42) / 0.85) ** 1.5
            color = mix((30, 38, 74), (255, 176, 72), light * 1.7) if light < 0.59 else mix((255, 176, 72), (255, 246, 222), (light - 0.59) * 2.6)
            l = a0 + gap + w * q / cols
            t = b0 + gap + h * f / rows
            r = a0 + gap + w * (q + 1) / cols
            b = b0 + gap + h * (f + 1) / rows
            g = gap / 2 if n >= 24 else 0.5
            d.rounded_rectangle([(l + g) * K, (t + g) * K, (r - g) * K - 1, (b - g) * K - 1], radius=(r - l) * 0.18 * K, fill=color + (255,))
    return out.resize((n, n), Image.LANCZOS)


if __name__ == "__main__":
    t = [16, 20, 24, 32, 40, 48, 64, 128, 256]
    ims = [icon(n) for n in t]
    ims[-1].save(HERE / "app.ico", append_images=ims[:-1], sizes=[(n, n) for n in t])
    icon(128).save(HERE / "app.png")

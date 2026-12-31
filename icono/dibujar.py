"""Dibuja el icono: un monitor con sus zonas Mini LED encendiéndose. Uso: python dibujar.py"""
import math
from pathlib import Path
from PIL import Image, ImageDraw

AQUI = Path(__file__).parent
K = 8  # sobremuestreo


def mezcla(a, b, t):
    t = max(0.0, min(1.0, t))
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def degradado(n, a, b):
    im = Image.new("RGB", (64, 64))
    im.putdata([mezcla(a, b, (x + y) / 126) for y in range(64) for x in range(64)])
    return im.resize((n, n), Image.BICUBIC)


def icono(n):
    """Cada tamaño se dibuja aparte, alineado a sus propios píxeles."""
    N = n * K
    out = Image.new("RGBA", (N, N))
    px = lambda v: round(v) * K  # posiciones en píxeles enteros
    borde = max(1, round(n * 0.055))
    x0, x1 = round(n * 0.04), n - round(n * 0.04)
    y0, y1 = round(n * 0.12), round(n * 0.76)

    # Pie
    d = ImageDraw.Draw(out)
    c, cuello, base = n / 2, max(2, round(n * 0.16)), max(6, round(n * 0.44))
    alto = max(1, round(n * 0.06))
    y2 = y1 + max(1, round(n * 0.08))
    izq = round(c - cuello / 2)
    d.rectangle([px(izq), px(y1), px(n - izq) - 1, px(y2)], fill=(122, 132, 168, 255))
    izq = round(c - base / 2)
    d.rounded_rectangle([px(izq), px(y2), px(n - izq) - 1, px(y2 + alto) - 1], radius=alto * K / 2, fill=(168, 178, 210, 255))

    # Marco
    m = Image.new("L", (N, N))
    ImageDraw.Draw(m).rounded_rectangle([px(x0), px(y0), px(x1) - 1, px(y1) - 1], radius=max(2, n * 0.09) * K, fill=255)
    out.paste(degradado(N, (70, 150, 255), (138, 70, 240)), (0, 0), m)

    # Pantalla y zonas
    a0, b0, a1, b1 = x0 + borde, y0 + borde, x1 - borde, y1 - borde
    d.rounded_rectangle([px(a0), px(b0), px(a1) - 1, px(b1) - 1], radius=max(1, n * 0.045) * K, fill=(12, 15, 32, 255))
    cols, filas = (3, 2) if n < 24 else (4, 3) if n < 48 else (6, 4) if n < 128 else (8, 5)
    hueco = max(1, round(n * 0.02))
    w, h = a1 - a0 - 2 * hueco, b1 - b0 - 2 * hueco
    for f in range(filas):
        for q in range(cols):
            u, v = (q + 0.5) / cols, (f + 0.5) / filas
            luz = max(0.0, 1 - math.hypot((u - 0.74) * 1.25, v - 0.42) / 0.85) ** 1.5
            color = mezcla((30, 38, 74), (255, 176, 72), luz * 1.7) if luz < 0.59 else mezcla((255, 176, 72), (255, 246, 222), (luz - 0.59) * 2.6)
            l = a0 + hueco + w * q / cols
            t = b0 + hueco + h * f / filas
            r = a0 + hueco + w * (q + 1) / cols
            b = b0 + hueco + h * (f + 1) / filas
            g = hueco / 2 if n >= 24 else 0.5
            d.rounded_rectangle([(l + g) * K, (t + g) * K, (r - g) * K - 1, (b - g) * K - 1], radius=(r - l) * 0.18 * K, fill=color + (255,))
    return out.resize((n, n), Image.LANCZOS)


if __name__ == "__main__":
    t = [16, 20, 24, 32, 40, 48, 64, 128, 256]
    ims = [icono(n) for n in t]
    ims[-1].save(AQUI / "app.ico", append_images=ims[:-1], sizes=[(n, n) for n in t])
    icono(128).save(AQUI / "app.png")

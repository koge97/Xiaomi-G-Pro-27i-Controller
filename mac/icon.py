"""The app's icon on a macOS tile. Usage: python mac/icon.py"""
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "icon"))
sys.dont_write_bytecode = True
from draw import gradient, icon

N, SIDE = 1024, 824  # Apple's template: the tile leaves a margin for its shadow
m = (N - SIDE) // 2
mask = Image.new("L", (N * 2, N * 2))
ImageDraw.Draw(mask).rounded_rectangle([m * 2, m * 2, (N - m) * 2 - 1, (N - m) * 2 - 1], radius=185 * 2, fill=255)
mask = mask.resize((N, N), Image.LANCZOS)
out = Image.new("RGBA", (N, N))
shadow = Image.new("RGBA", (N, N), (0, 0, 0, 0))
shadow.paste((0, 0, 0, 80), (0, 12), mask)
out.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(14)))
out.paste(gradient(N, (250, 251, 255), (214, 220, 240)), (0, 0), mask)
size = 620
out.alpha_composite(icon(size), ((N - size) // 2, (N - size) // 2 + 34))
out.save(HERE / "app.icns", sizes=[(n, n) for n in (16, 32, 64, 128, 256, 512, 1024)])
out.resize((256, 256), Image.LANCZOS).save(sys.argv[1]) if len(sys.argv) > 1 else None

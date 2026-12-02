#!/usr/bin/env python3
"""Draws the cocaine app icon and writes assets/cocaine.icns and assets/cocaine.png.

Run after changing the design: python3 scripts/make-icon.py
Needs Pillow. The .icns holds PNG images, which macOS 10.7+ reads.
"""
import io
import math
import struct
from pathlib import Path

from PIL import Image, ImageDraw

S = 1024
SS = 4  # supersampling for smooth edges

BROWN = (111, 78, 55, 255)
BROWN_DARK = (84, 57, 39, 255)
WHITE = (255, 255, 255, 255)


def draw() -> Image.Image:
    n = S * SS
    img = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    u = n / 1024  # design units

    # macOS icon grid: 824px rounded square centred on a 1024 canvas.
    m = 100 * u
    d.rounded_rectangle([m, m, n - m, n - m], radius=185 * u, fill=BROWN)
    d.rounded_rectangle([m, n / 2, n - m, n - m], radius=185 * u, fill=BROWN_DARK)
    d.rectangle([m, n / 2, n - m, n / 2 + 200 * u], fill=BROWN_DARK)

    # Steam.
    w = int(34 * u)
    for x in (400, 512, 624):
        x *= u
        pts = []
        for i in range(41):
            t = i / 40
            y = 210 * u + t * 170 * u
            pts.append((x + math.sin(t * math.pi * 2) * 22 * u, y))
        d.line(pts, fill=WHITE, width=w, joint="curve")
        for p in (pts[0], pts[-1]):
            d.ellipse([p[0] - w / 2, p[1] - w / 2, p[0] + w / 2, p[1] + w / 2], fill=WHITE)

    # Handle: a ring to the right of the cup.
    cx, cy, ro, ri = 735 * u, 560 * u, 105 * u, 60 * u
    d.ellipse([cx - ro, cy - ro, cx + ro, cy + ro], fill=WHITE)
    d.ellipse([cx - ri, cy - ri, cx + ri, cy + ri], fill=BROWN_DARK)

    # Cup body: flat top, rounded bottom.
    left, right, top, bottom = 270 * u, 740 * u, 440 * u, 800 * u
    d.rounded_rectangle([left, top, right, bottom], radius=150 * u, fill=WHITE)
    d.rectangle([left, top, right, top + 160 * u], fill=WHITE)

    # Saucer.
    d.rounded_rectangle([210 * u, 815 * u, 800 * u, 860 * u], radius=22 * u, fill=WHITE)

    return img.resize((S, S), Image.LANCZOS)


def png(img: Image.Image, size: int) -> bytes:
    buf = io.BytesIO()
    img.resize((size, size), Image.LANCZOS).save(buf, "PNG", optimize=True)
    return buf.getvalue()


def main() -> None:
    root = Path(__file__).resolve().parent.parent
    out = root / "assets"
    out.mkdir(exist_ok=True)
    img = draw()
    (out / "cocaine.png").write_bytes(png(img, 512))

    # icns entries with PNG payloads: type -> pixel size.
    entries = [
        (b"icp4", 16), (b"icp5", 32), (b"ic11", 32), (b"icp6", 64), (b"ic12", 64),
        (b"ic07", 128), (b"ic13", 256), (b"ic08", 256), (b"ic14", 512),
        (b"ic09", 512), (b"ic10", 1024),
    ]
    body = b"".join(t + struct.pack(">I", 8 + len(p)) + p for t, p in ((t, png(img, s)) for t, s in entries))
    (out / "cocaine.icns").write_bytes(b"icns" + struct.pack(">I", 8 + len(body)) + body)
    print(f"wrote {out / 'cocaine.icns'} and {out / 'cocaine.png'}")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Draws the cocaine app icon (a soda bottle) and writes assets/cocaine.icns and assets/cocaine.png.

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

BG = (32, 121, 140, 255)
BG_DARK = (22, 92, 108, 255)
BOTTLE = (206, 238, 236, 255)
BOTTLE_SHADE = (176, 218, 216, 255)
CAP = (255, 122, 89, 255)
BAND = (255, 122, 89, 255)
WHITE = (255, 255, 255, 255)


def draw() -> Image.Image:
    n = S * SS
    img = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    u = n / 1024  # design units

    def P(*pts):
        return [(x * u, y * u) for x, y in pts]

    # macOS icon grid: 824px rounded square centred on a 1024 canvas.
    m = 100 * u
    d.rounded_rectangle([m, m, n - m, n - m], radius=185 * u, fill=BG)
    d.rounded_rectangle([m, n * 0.62, n - m, n - m], radius=185 * u, fill=BG_DARK)
    d.rectangle([m, n * 0.62, n - m, n * 0.62 + 200 * u], fill=BG_DARK)

    # Bottle: neck and shoulders, then a straight body with a rounded base.
    shoulder = [(470, 290), (554, 290), (554, 330)]
    for i in range(1, 21):  # curved right shoulder out to the body
        t = i / 20
        shoulder.append((554 + (659 - 554) * math.sin(t * math.pi / 2), 330 + 110 * t))
    left = [(1024 - x, y) for x, y in reversed(shoulder[1:])]
    d.polygon(P(*(shoulder + [(659, 540), (365, 540)] + left)), fill=BOTTLE)
    d.rounded_rectangle(P((365, 430), (659, 870)), radius=70 * u, fill=BOTTLE)
    # Ribbed base.
    for x in (430, 512, 594):
        d.rounded_rectangle(P((x - 14, 800), (x + 14, 870)), radius=14 * u, fill=BOTTLE_SHADE)
    # Neck ring and cap.
    d.rounded_rectangle(P((455, 272), (569, 298)), radius=12 * u, fill=BOTTLE_SHADE)
    d.rounded_rectangle(P((462, 176), (562, 276)), radius=18 * u, fill=CAP)
    for x in range(480, 560, 20):
        d.rectangle(P((x, 196), (x + 6, 262)), fill=(230, 100, 70, 255))
    # Label band with a wave.
    d.rectangle(P((365, 540), (659, 700)), fill=BAND)
    wave = [(x, 620 + 26 * math.sin((x - 365) / 294 * 2 * math.pi)) for x in range(365, 660, 6)]
    d.line(P(*wave), fill=WHITE, width=int(24 * u), joint="curve")
    # Highlight down the left side.
    d.rounded_rectangle(P((395, 470), (423, 520)), radius=14 * u, fill=WHITE)
    d.rounded_rectangle(P((395, 720), (423, 790)), radius=14 * u, fill=WHITE)

    # Fizz: bubbles inside the bottle and escaping above the cap.
    w = max(int(10 * u), 1)
    for cx, cy, r in ((600, 760, 20), (565, 730, 12), (610, 480, 14), (582, 505, 9),
                      (690, 250, 28), (740, 185, 19), (690, 150, 12)):
        d.ellipse(P((cx - r, cy - r), (cx + r, cy + r)), outline=WHITE if cy < 300 else BG, width=w)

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

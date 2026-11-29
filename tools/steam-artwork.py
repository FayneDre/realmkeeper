"""Steam library artwork of the realm shortcuts (ADR 0032).

Draws the RealmKeeper mark (same shapes as app/src-tauri/icons/logo.svg)
and the wordmark (Cinzel + Cinzel Decorative R/K, from node_modules) on
the launcher's dark background, at the sizes Steam uses for a non-Steam
game, into crates/rk-launcher/assets/steam/:

    portrait.png  600x900   grid/<id>p.png      library capsule
    wide.png      920x430   grid/<id>.png       wide capsule (recent games)
    hero.png      1920x620  grid/<id>_hero.png  banner of the game page
    logo.png      1280x400  grid/<id>_logo.png  logo over the banner
    icon.png      256x256   shortcut icon

Run from the repository root after `npm install`:  python tools/steam-artwork.py
Needs Pillow (FreeType); the output is committed, this only regenerates it.
"""

import math
import os

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

OUT = os.path.join("crates", "rk-launcher", "assets", "steam")
FONT = os.path.join("node_modules", "@fontsource-variable", "cinzel", "files", "cinzel-latin-wght-normal.woff2")
CAPS = os.path.join(
    "node_modules", "@fontsource", "cinzel-decorative", "files", "cinzel-decorative-latin-700-normal.woff2"
)

TITLE = (255, 210, 90)  # --title (dark theme)
CAP = (255, 224, 138)  # --wordmark-cap
GLOW = (255, 196, 90)
BACKGROUND = (18, 13, 9)  # #120d09
FRAME = (91, 66, 36)  # --frame
FRAME_LIGHT = (201, 162, 79)  # --frame-light

SS = 4  # supersampling


def hexrgb(value):
    return tuple(int(value[i : i + 2], 16) for i in (1, 3, 5))


def vertical(size, stops, top, bottom):
    """RGBA image of `size` filled with a vertical gradient between the rows `top` and `bottom`."""
    width, height = size
    column = Image.new("RGBA", (1, height))
    for y in range(height):
        t = 0.0 if bottom == top else min(1.0, max(0.0, (y - top) / (bottom - top)))
        for (o0, c0), (o1, c1) in zip(stops, stops[1:]):
            if t <= o1:
                u = 0.0 if o1 == o0 else (t - o0) / (o1 - o0)
                break
        else:
            (o0, c0), (o1, c1), u = stops[-2], stops[-1], 1.0
        column.putpixel((0, y), tuple(round(a + (b - a) * u) for a, b in zip(c0, c1)) + (255,))
    return column.resize((width, height))


def radial(size, center, radius, inner, outer):
    width, height = size
    small = Image.new("RGBA", (max(1, width // 8), max(1, height // 8)))
    cx, cy = center[0] / 8, center[1] / 8
    for y in range(small.height):
        for x in range(small.width):
            t = min(1.0, math.hypot(x - cx, y - cy) / (radius / 8))
            small.putpixel((x, y), tuple(round(a + (b - a) * t) for a, b in zip(inner, outer)) + (255,))
    return small.resize((width, height), Image.BILINEAR)


def paint(base, fill, mask):
    base.alpha_composite(Image.composite(fill, Image.new("RGBA", base.size, (0, 0, 0, 0)), mask))


def logo(size):
    """The mark on a transparent square of `size` pixels."""
    s = size * SS
    k = s / 64
    p = lambda pts: [(x * k, y * k) for x, y in pts]
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))

    outer = p([(32, 2.5), (58, 17.5), (58, 46.5), (32, 61.5), (6, 46.5), (6, 17.5)])
    mask = Image.new("L", (s, s))
    ImageDraw.Draw(mask).polygon(outer, fill=255)
    paint(img, radial((s, s), (32 * k, 0.35 * 59 * k + 2.5 * k), 0.7 * 59 * k, hexrgb("#2a1d10"), hexrgb("#120c07")), mask)

    line = vertical((s, s), [(0, hexrgb("#ffe08a")), (1, hexrgb("#8a5c1a"))], 2.5 * k, 61.5 * k)
    mask = Image.new("L", (s, s))
    ImageDraw.Draw(mask).line(outer + outer[:2], fill=255, width=round(2.4 * k), joint="curve")
    paint(img, line, mask)

    inner = p([(32, 7.5), (53.5, 20), (53.5, 44), (32, 56.5), (10.5, 44), (10.5, 20)])
    mask = Image.new("L", (s, s))
    ImageDraw.Draw(mask).line(inner + inner[:2], fill=round(255 * 0.35), width=max(1, round(k)), joint="curve")
    paint(img, Image.new("RGBA", (s, s), hexrgb("#e0b04f") + (255,)), mask)

    tower = p(
        [(19, 49), (19, 18), (24.2, 18), (24.2, 22.2), (29.4, 22.2), (29.4, 18), (34.6, 18), (34.6, 22.2),
         (39.8, 22.2), (39.8, 18), (45, 18), (45, 49)]
    )
    gold = vertical(
        (s, s), [(0, hexrgb("#fff1b8")), (0.45, hexrgb("#ffd25a")), (1, hexrgb("#a8721f"))], 18 * k, 49 * k
    )
    mask = Image.new("L", (s, s))
    ImageDraw.Draw(mask).polygon(tower, fill=255)
    paint(img, gold, mask)

    # Keyhole: a circle through (32, 29.5) and a foot from y 38 to 47.
    mask = Image.new("L", (s, s))
    draw = ImageDraw.Draw(mask)
    cx, cy, r = 32 * k, 34.1 * k, 4.6 * k
    draw.ellipse([cx - r, cy - r, cx + r, cy + r], fill=255)
    draw.polygon(p([(29.6, 37.6), (34.4, 37.6), (36.3, 47), (27.7, 47)]), fill=255)
    paint(img, Image.new("RGBA", (s, s), hexrgb("#140d07") + (255,)), mask)

    mask = Image.new("L", (s, s))
    w = round(2.4 * k)
    draw = ImageDraw.Draw(mask)
    draw.line(p([(14.5, 49.2), (49.5, 49.2)]), fill=255, width=w)
    for x in (14.5, 49.5):
        draw.ellipse([x * k - w / 2, 49.2 * k - w / 2, x * k + w / 2, 49.2 * k + w / 2], fill=255)
    paint(img, Image.new("RGBA", (s, s), hexrgb("#d9a441") + (255,)), mask)

    return img.resize((size, size), Image.LANCZOS)


def wordmark(height):
    """'RealmKeeper' as in the title bar, `height` = font size in pixels, on transparency."""
    size = height * SS
    font = ImageFont.truetype(FONT, size)
    try:
        font.set_variation_by_axes([600])
    except OSError:
        pass
    caps = ImageFont.truetype(CAPS, round(size * 1.3))
    spacing = size * 0.05
    parts = [("R", caps, CAP), ("ealm", font, TITLE), ("K", caps, CAP), ("eeper", font, TITLE)]
    width = sum(f.getlength(ch) + spacing for text, f, _ in parts for ch in text)
    ascent = caps.getmetrics()[0]
    descent = font.getmetrics()[1]
    pad = size // 2
    img = Image.new("RGBA", (round(width) + 2 * pad, ascent + descent + 2 * pad), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    x, baseline = pad, pad + ascent
    for text, f, color in parts:
        for ch in text:
            draw.text((x, baseline), ch, font=f, fill=color + (255,), anchor="ls")
            x += f.getlength(ch) + spacing
    glow = Image.new("RGBA", img.size, GLOW + (0,))
    glow.putalpha(img.getchannel("A").filter(ImageFilter.GaussianBlur(size * 0.18)).point(lambda a: a * 0.55))
    shadow = Image.new("RGBA", img.size, (0, 0, 0, 0))
    shadow.putalpha(ImageChops.offset(img.getchannel("A"), 0, max(1, size // 24)).point(lambda a: a * 0.8))
    out = Image.new("RGBA", img.size, (0, 0, 0, 0))
    for layer in (glow, shadow, img):
        out.alpha_composite(layer)
    out = out.resize((out.width // SS, out.height // SS), Image.LANCZOS)
    return out.crop(out.getbbox())


def background(size, frame=True):
    """The launcher's dark background: a warm light from the top, a dark bottom, a faint weave."""
    width, height = size
    img = Image.new("RGBA", size, BACKGROUND + (255,))
    top = radial(size, (width / 2, -0.1 * height), max(width, height) * 0.75, (52, 38, 20), BACKGROUND)
    img = Image.blend(img, top, 0.9)
    bottom = radial(size, (width / 2, 1.2 * height), max(width, height) * 0.7, (4, 3, 2), BACKGROUND)
    img = ImageChops.darker(img, bottom)
    weave = Image.new("L", size, 0)
    draw = ImageDraw.Draw(weave)
    for d in range(-height, width, 6):
        draw.line([(d, height), (d + height, 0)], fill=5, width=2)
    img = ImageChops.add(img, Image.merge("RGBA", (weave, weave, weave, Image.new("L", size, 0))))
    if frame:
        draw = ImageDraw.Draw(img)
        m = max(8, min(width, height) // 40)
        draw.rectangle([m, m, width - 1 - m, height - 1 - m], outline=FRAME + (255,), width=2)
        draw.rectangle([m + 5, m + 5, width - 1 - m - 5, height - 1 - m - 5], outline=FRAME_LIGHT + (150,), width=1)
        # Gilded corners, as on the launcher's panels.
        c = m * 3
        for cx, cy, sx, sy in ((m, m, 1, 1), (width - 1 - m, m, -1, 1), (m, height - 1 - m, 1, -1),
                               (width - 1 - m, height - 1 - m, -1, -1)):
            draw.line([(cx, cy + sy * c), (cx, cy), (cx + sx * c, cy)], fill=FRAME_LIGHT + (255,), width=3)
    return img


def place(base, layer, cx, cy):
    base.alpha_composite(layer, (round(cx - layer.width / 2), round(cy - layer.height / 2)))


def main():
    os.makedirs(OUT, exist_ok=True)

    portrait = background((600, 900))
    place(portrait, logo(340), 300, 360)
    place(portrait, wordmark(66), 300, 640)
    portrait.convert("RGB").save(os.path.join(OUT, "portrait.png"), optimize=True)

    wide = background((920, 430))
    mark = logo(270)
    word = wordmark(64)
    gap = 36
    left = (920 - (mark.width + gap + word.width)) / 2
    place(wide, mark, left + mark.width / 2, 215)
    place(wide, word, left + mark.width + gap + word.width / 2, 222)
    wide.convert("RGB").save(os.path.join(OUT, "wide.png"), optimize=True)

    hero = background((1920, 620), frame=False)
    faint = logo(760)
    faint.putalpha(faint.getchannel("A").point(lambda a: a * 0.16))
    place(hero, faint, 1540, 330)
    hero.convert("RGB").save(os.path.join(OUT, "hero.png"), optimize=True)

    banner = Image.new("RGBA", (1280, 400), (0, 0, 0, 0))
    mark = logo(320)
    word = wordmark(112)
    gap = 48
    left = (1280 - (mark.width + gap + word.width)) / 2
    place(banner, mark, left + mark.width / 2, 200)
    place(banner, word, left + mark.width + gap + word.width / 2, 210)
    banner.save(os.path.join(OUT, "logo.png"), optimize=True)

    logo(256).save(os.path.join(OUT, "icon.png"), optimize=True)


if __name__ == "__main__":
    main()

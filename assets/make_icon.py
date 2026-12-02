import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

S = 1024
HERE = Path(__file__).parent


def lerp(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def vertical(size, stops):
    w, h = size
    col = Image.new("RGBA", (1, h))
    px = col.load()
    for y in range(h):
        t = y / max(h - 1, 1)
        for (t0, c0), (t1, c1) in zip(stops, stops[1:]):
            if t0 <= t <= t1:
                px[0, y] = lerp(c0, c1, (t - t0) / max(t1 - t0, 1e-6))
                break
    return col.resize((w, h))


def radial(size, center, radius, color, power=1.6):
    w, h = size
    small = 256
    mask = Image.new("L", (small, small))
    px = mask.load()
    cx, cy = center[0] * small / w, center[1] * small / h
    rx, ry = radius[0] * small / w, radius[1] * small / h
    for y in range(small):
        for x in range(small):
            d = (((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2) ** 0.5
            px[x, y] = round(255 * max(0.0, 1 - d) ** power)
    layer = Image.new("RGBA", size, color)
    layer.putalpha(mask.resize(size, Image.BICUBIC))
    return layer


def rounded(size, box, r):
    m = Image.new("L", size, 0)
    ImageDraw.Draw(m).rounded_rectangle(box, r, fill=255)
    return m


def masked(layer, mask):
    out = layer.copy()
    out.putalpha(ImageChops.multiply(layer.getchannel("A"), mask))
    return out


def bars_mask(size):
    m = Image.new("L", size, 0)
    d = ImageDraw.Draw(m)
    w, gap, base = 118, 46, 700
    heights = [150, 255, 360, 470]
    left = (S - (4 * w + 3 * gap)) // 2
    for i, h in enumerate(heights):
        x = left + i * (w + gap)
        d.rounded_rectangle((x, base - h, x + w, base), 40, fill=255)
    return m, base


def build():
    size = (S, S)
    pad, radius = 56, 210
    body = (pad, pad, S - pad, S - pad)
    shape = rounded(size, body, radius)

    base = vertical(size, [(0.0, (120, 214, 255, 255)), (0.45, (38, 150, 236, 255)), (1.0, (10, 66, 178, 255))])
    base.alpha_composite(radial(size, (S / 2, S * 0.98), (S * 0.62, S * 0.42), (120, 255, 214, 235)))
    base.alpha_composite(radial(size, (S * 0.5, S * 0.55), (S * 0.55, S * 0.5), (90, 200, 255, 90)))
    edge = Image.new("RGBA", size, (6, 40, 120, 0))
    edge.putalpha(ImageChops.subtract(shape, shape.filter(ImageFilter.GaussianBlur(26))).point(lambda v: min(255, v * 2)))
    base.alpha_composite(edge)

    bars, floor = bars_mask(size)
    shadow = Image.new("RGBA", size, (4, 36, 110, 0))
    shadow.putalpha(bars.filter(ImageFilter.GaussianBlur(22)).point(lambda v: v * 0.55))
    base.alpha_composite(shadow, (0, 14))

    reflection_fill = vertical(size, [(0.0, (255, 255, 255, 120)), (1.0, (255, 255, 255, 0))])
    flipped = bars.transpose(Image.FLIP_TOP_BOTTOM)
    shift = 2 * floor - S + 18
    ref_mask = Image.new("L", size, 0)
    ref_mask.paste(flipped, (0, shift))
    fade = Image.new("L", (1, S))
    for y in range(S):
        t = (y - floor - 18) / 200
        fade.putpixel((0, y), round(255 * max(0.0, 1 - t)) if y > floor + 18 else 0)
    fade = fade.resize(size)
    ref = Image.new("RGBA", size, (230, 250, 255, 0))
    ref.putalpha(ImageChops.multiply(ImageChops.multiply(ref_mask, fade), Image.new("L", size, 110)))
    base.alpha_composite(ref)

    band = Image.new("RGBA", size, (200, 240, 255, 0))
    band_mask = Image.new("L", size, 0)
    ImageDraw.Draw(band_mask).rectangle((0, floor + 18, S, S), fill=46)
    band.putalpha(band_mask)
    base.alpha_composite(band)

    gloss_box = (pad + 50, pad + 26, S - pad - 50, int(S * 0.47))
    gloss_mask = rounded(size, gloss_box, 170)
    gloss = vertical(size, [(0.0, (255, 255, 255, 235)), (0.3, (255, 255, 255, 150)), (0.47, (255, 255, 255, 40)), (1.0, (255, 255, 255, 0))])
    base.alpha_composite(masked(gloss, gloss_mask))

    glyph = vertical(size, [(0.0, (255, 255, 255, 255)), (0.6, (246, 252, 255, 255)), (1.0, (214, 240, 255, 255))])
    glyph.putalpha(bars)
    base.alpha_composite(glyph)

    rim = Image.new("RGBA", size, (255, 255, 255, 0))
    inner = rounded(size, (pad + 6, pad + 6, S - pad - 6, S - pad - 6), radius - 6)
    rim_mask = ImageChops.subtract(shape, inner)
    top = vertical(size, [(0.0, (0, 0, 0, 200)), (0.5, (0, 0, 0, 40)), (1.0, (0, 0, 0, 90))]).getchannel("A")
    rim.putalpha(ImageChops.multiply(rim_mask, top))
    base.alpha_composite(rim)

    icon = masked(base, shape)
    drop = Image.new("RGBA", size, (0, 30, 80, 0))
    drop.putalpha(shape.filter(ImageFilter.GaussianBlur(18)).point(lambda v: v * 0.45))
    out = Image.new("RGBA", size, (0, 0, 0, 0))
    out.alpha_composite(drop, (0, 12))
    out.alpha_composite(icon)
    return out


def main():
    img = build()
    target = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE
    img.save(target / "icon_1024.png")
    img.resize((96, 96), Image.LANCZOS).save(target / "logo_96.png")
    sizes = [(s, s) for s in (16, 20, 24, 32, 40, 48, 64, 128, 256)]
    img.save(target / "netsight.ico", sizes=sizes)


if __name__ == "__main__":
    main()

# ============================================================================
#  Fichier généré par Claude (Anthropic) via Claude Code le 09/12/2026.
# ============================================================================

"""Transparent app icons (no black tile): black sun filled in black, off-white corona and rays, thin black
outline around the light so it also shows on a light taskbar. The outline is a dilation of the symbol's
mask, computed at each size so it stays about one pixel thick in small icons.
Usage: python taskbar_icons.py <tools-dir> <brand-svg-dir> <out-dir>
"""
import math, os, re, sys
sys.path.insert(0, sys.argv[1])
from svgraster import render
from PIL import Image, ImageFilter, ImageChops

SVG, OUT = sys.argv[2], sys.argv[3]
os.makedirs(OUT, exist_ok=True)
WHITE, BLACK = (242, 239, 233, 255), (0, 0, 0, 255)


def tight(src, viewbox, name):
    """Copy of a symbol SVG recropped to `viewbox`."""
    s = open(os.path.join(SVG, src), encoding="utf-8").read()
    s = re.sub(r'viewBox="[^"]+"', f'viewBox="{viewbox}"', s, count=1)
    s = re.sub(r' width="\d+" height="\d+"', "", s)
    p = os.path.join(OUT, name)
    open(p, "w", encoding="utf-8").write(s)
    return p


def disc_svg(cx, cy, r, viewbox, name):
    d = f"M{cx - r} {cy}a{r} {r} 0 1 0 {2 * r} 0a{r} {r} 0 1 0 {-2 * r} 0Z"
    p = os.path.join(OUT, name)
    open(p, "w", encoding="utf-8").write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{viewbox}"><path d="{d}"/></svg>')
    return p


# Symbole complet : dessin de 18 à 228 (décalé de 8) ; on garde une marge pour le liseré.
VB_FULL = "12 12 222 222"
full = tight("symbol.svg", VB_FULL, "full.svg")
full_disc = disc_svg(128 + 8 + 5.5, 128 + 8 + 5.5, 64, VB_FULL, "full-disc.svg")
# Petites tailles (16 à 32 px) : symbol-small-rays.svg, la même éclipse avec une couronne plus épaisse
# (soleil noir de rayon 56 décalé de 5) et des rayons plus larges et moins creusés, visibles même à 16 px.
VB_SMALL = "-4 -4 264 264"
small = tight("symbol-small-rays.svg", VB_SMALL, "small.svg")
small_disc = disc_svg(133, 133, 56, VB_SMALL, "small-disc.svg")


def dilate(mask, radius):
    """Grossit le masque de `radius` pixels : union de copies décalées sur un cercle (bien plus rapide
    qu'un MaxFilter de grande taille)."""
    out = mask.copy()
    steps = 24
    for r in (radius / 2, radius):
        for i in range(steps):
            a = 2 * math.pi * i / steps
            dx, dy = int(round(r * math.cos(a))), int(round(r * math.sin(a)))
            out = ImageChops.lighter(out, ImageChops.offset(mask, dx, dy))
    return out


def icon(size, sym, disc):
    ss = 4 if size <= 256 else 2             # suréchantillonnage pour des bords lisses
    big = size * ss
    light = render(sym, big, fg="#fff", bg="#000", ss=1).convert("L")  # masque de la lumière
    sun = render(disc, big, fg="#fff", bg="#000", ss=1).convert("L")   # masque du soleil noir
    # Liseré : ~1 px à l'échelle finale pour les petites icônes, un peu plus pour les grandes.
    px = max(1.0, size / 48)
    outline = dilate(light, px * ss)
    img = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    img.paste(Image.new("RGBA", (big, big), BLACK), mask=outline)
    img.paste(Image.new("RGBA", (big, big), WHITE), mask=light)
    img.paste(Image.new("RGBA", (big, big), BLACK), mask=sun)
    return img.resize((size, size), Image.LANCZOS)


sizes_full = (1024, 512, 256, 128, 64, 48)
sizes_small = (32, 24, 16)
icons = {s: icon(s, full, full_disc) for s in sizes_full}
icons.update({s: icon(s, small, small_disc) for s in sizes_small})
for s, im in icons.items():
    im.save(os.path.join(OUT, f"taskbar-icon-{s}.png"))
ico = [icons[s] for s in (16, 24, 32, 48, 64, 256)]
ico[-1].save(os.path.join(OUT, "icon.ico"), format="ICO", append_images=ico[:-1],
             sizes=[(i.width, i.height) for i in ico])

# Aperçu sur une barre des tâches sombre et claire (couleurs de Windows 11).
prev = Image.new("RGB", (560, 200), "#ddd")
for row, bar in enumerate(("#202020", "#f3f3f3")):
    strip = Image.new("RGB", (540, 80), bar)
    x = 16
    for s in (48, 32, 24, 16):
        strip.paste(icons[s], (x, (80 - s) // 2), icons[s]); x += s + 40
    # icône agrandie ×2 de la taille 32 (écran haute densité)
    big = icons[64]
    strip.paste(big, (x, 8), big)
    prev.paste(strip, (10, 10 + row * 95))
prev.save(os.path.join(OUT, "taskbar-preview.png"))
print("ok", sorted(icons))

# ============================================================================
#  Fichier généré par Claude (Anthropic) via Claude Code le 09/12/2026.
# ============================================================================

# Construit le logo Heretic (éclipse + 7 rayons) en SVG propres : symbole, version petite taille,
# mot « HERETIC » en tracés (police Bodoni Moda, licence OFL), logos horizontal et empilé, icônes.
# Usage : python brand/tools/build_logo.py <BodoniModa.ttf> <dossier-de-sortie>
# Dépendance : pip install fonttools. Police : https://github.com/google/fonts/tree/main/ofl/bodonimoda

"""Builds the Heretic logo kit (S2: eclipse + 7 exponential rays) as clean SVGs.
Usage: python brand.py <font.ttf> <out-dir>
"""
import math, os, sys
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.boundsPen import BoundsPen

FONT, OUT = sys.argv[1], sys.argv[2]
os.makedirs(OUT, exist_ok=True)
C = 128.0
RO, RI, OFF = 80.0, 64.0, 5.5            # couronne : cercle extérieur, soleil noir décalé vers le bas à droite
K, BASE, R0_IN = 3.2, 26.0, 6.0          # rayons : creusement exponentiel, largeur à la base, ancrage dans l'anneau
LIGHT = 225.0                            # direction de la lumière (haut-gauche, repère SVG)
STEP = 360 / 7


def f(v):
    return f"{v:.2f}".rstrip("0").rstrip(".")


def circle(cx, cy, r):
    return f"M{f(cx - r)} {f(cy)}a{f(r)} {f(r)} 0 1 0 {f(2 * r)} 0a{f(r)} {f(r)} 0 1 0 {f(-2 * r)} 0Z"


def light(deg):
    return (1 + math.cos(math.radians(deg - LIGHT))) / 2


def fit_flank(L, h0):
    """Une seule cubique de Bézier qui suit h(s) = h0·(e^-ks − e^-k)/(1 − e^-k) de (0, h0) à (L, 0)."""
    ek = math.exp(-K)
    pts = [(s * L, h0 * (math.exp(-K * s) - ek) / (1 - ek)) for s in (i / 60 for i in range(61))]
    d0 = (L / 60, pts[1][1] - pts[0][1])
    n0 = math.hypot(*d0); d0 = (d0[0] / n0, d0[1] / n0)
    d1 = (L / 60, pts[-1][1] - pts[-2][1])
    n1 = math.hypot(*d1); d1 = (d1[0] / n1, d1[1] / n1)
    best = None
    for a in (L * i / 40 for i in range(1, 40)):
        for b in (L * i / 40 for i in range(1, 40)):
            p1 = (a * d0[0], h0 + a * d0[1])
            p2 = (L - b * d1[0], -b * d1[1])
            err = 0
            for j in range(41):
                t = j / 40; mt = 1 - t
                x = 3 * mt * mt * t * p1[0] + 3 * mt * t * t * p2[0] + t ** 3 * L
                y = mt ** 3 * h0 + 3 * mt * mt * t * p1[1] + 3 * mt * t * t * p2[1]
                # écart à la vraie courbe à la même abscisse
                s = min(max(x / L, 0), 1)
                err = max(err, abs(y - h0 * (math.exp(-K * s) - ek) / (1 - ek)))
            if best is None or err < best[0]:
                best = (err, p1, p2)
    return best[1], best[2]


def ray(angle, length):
    a = math.radians(angle)
    ux, uy = math.cos(a), math.sin(a)
    px, py = -uy, ux
    r0 = RO - R0_IN
    L = R0_IN + length
    h0 = BASE / 2
    p1, p2 = fit_flank(L, h0)
    to = lambda along, across: (C + ux * (r0 + along) + px * across, C + uy * (r0 + along) + py * across)
    b1, c1, c2, tip = to(0, h0), to(*p1), to(*p2), to(L, 0)
    d1, d2, b2 = to(p2[0], -p2[1]), to(p1[0], -p1[1]), to(0, -h0)
    return (f"M{f(b1[0])} {f(b1[1])}C{f(c1[0])} {f(c1[1])} {f(c2[0])} {f(c2[1])} {f(tip[0])} {f(tip[1])}"
            f"C{f(d1[0])} {f(d1[1])} {f(d2[0])} {f(d2[1])} {f(b2[0])} {f(b2[1])}Z")


RAYS = [(LIGHT + i * STEP, 16 + 28 * light(LIGHT + i * STEP)) for i in range(7)]
ring_d = f"{circle(C, C, RO)}{circle(C + OFF, C + OFF, RI)}"
rays_d = "".join(ray(a, l) for a, l in RAYS)


def symbol_paths(dx=0.0, dy=0.0, s=1.0, small=False):
    """Chemins du symbole, déplacés/agrandis (pour les logos composés)."""
    def tr(d):
        import re
        out, nums, cmd = [], [], None
        toks = re.findall(r"[MmCcAaZzLl]|-?\d*\.?\d+", d)
        i = 0
        res = ""
        while i < len(toks):
            t = toks[i]
            if t.isalpha():
                cmd = t; res += t; i += 1
                continue
            if cmd in "MCL":
                x, y = float(toks[i]), float(toks[i + 1]); i += 2
                res += f"{f(x * s + dx)} {f(y * s + dy)} "
            elif cmd == "a":
                rx, ry, rot, fa, fs, x, y = toks[i:i + 7]; i += 7
                res += f"{f(float(rx) * s)} {f(float(ry) * s)} {rot} {fa} {fs} {f(float(x) * s)} {f(float(y) * s)}"
            else:
                raise ValueError(cmd)
        return res.replace(" Z", "Z").replace(" a", "a").replace(" C", "C")
    if small:
        return [("evenodd", tr(f"{circle(C, C, 108)}{circle(C + 8, C + 8, 86)}"))]
    return [("evenodd", tr(ring_d)), ("nonzero", tr(rays_d))]


def svg(w, h, paths, fill="#000", title="Heretic"):
    body = "".join(f'<path fill-rule="{r}" d="{d}"/>' if r == "evenodd" else f'<path d="{d}"/>' for r, d in paths)
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {f(w)} {f(h)}"><title>{title}</title>'
            f'<g fill="{fill}">{body}</g></svg>\n')


# --- mot « HERETIC » en tracés (Bodoni Moda, licence OFL), petites capitales espacées comme la marque du site
font = TTFont(FONT)
axes = {a.axisTag: (a.minValue, a.defaultValue, a.maxValue) for a in font["fvar"].axes}
font = instantiateVariableFont(font, {"wght": 400, "opsz": axes["opsz"][2]})
gs = font.getGlyphSet()
cmap = font.getBestCmap()
upm = font["head"].unitsPerEm
CAP = font["OS/2"].sCapHeight or 700


def wordmark(text, cap_height, tracking_em):
    scale = cap_height / CAP
    x = 0.0
    parts = []
    for i, ch in enumerate(text):
        g = cmap[ord(ch)]
        pen = SVGPathPen(gs)
        # y vers le bas en SVG : on retourne le glyphe, ligne de base à cap_height.
        gs[g].draw(TransformPen(pen, (scale, 0, 0, -scale, x, cap_height)))
        parts.append(pen.getCommands())
        x += gs[g].width * scale
        if i < len(text) - 1:
            x += tracking_em * upm * scale
    # largeur réelle de l'encre (sans l'approche du dernier glyphe)
    bp = BoundsPen(gs)
    gs[cmap[ord(text[-1])]].draw(bp)
    last_adv = gs[cmap[ord(text[-1])]].width * scale
    ink_right = x - last_adv + bp.bounds[2] * scale
    bp0 = BoundsPen(gs); gs[cmap[ord(text[0])]].draw(bp0)
    ink_left = bp0.bounds[0] * scale
    return "".join(parts), ink_left, ink_right


def shift(d, dx, dy):
    import re
    toks = re.findall(r"[A-Za-z]|-?\d*\.?\d+(?:e-?\d+)?", d)
    out, cmd, i, nums = [], None, 0, []
    res = ""
    while i < len(toks):
        t = toks[i]
        if t.isalpha():
            cmd = t; res += t; i += 1
            continue
        if cmd in "MLCQT":
            res += f"{f(float(toks[i]) + dx)} {f(float(toks[i + 1]) + dy)} "; i += 2
        elif cmd == "H":
            res += f"{f(float(t) + dx)} "; i += 1
        elif cmd == "V":
            res += f"{f(float(t) + dy)} "; i += 1
        else:
            raise ValueError(cmd)
    return res.strip()


CAPH = 100.0                     # hauteur des capitales dans le mot seul
word_d, ink_l, ink_r = wordmark("HERETIC", CAPH, 0.22)
word_w = ink_r - ink_l
word_d = shift(word_d, -ink_l, 0)

files = {}
# Symbole seul : décalé de 8 vers le bas à droite pour équilibrer le cadre (les longs rayons sont en haut à gauche).
files["symbol.svg"] = svg(256, 256, symbol_paths(dx=8, dy=8))
files["symbol-small.svg"] = svg(256, 256, symbol_paths(small=True))
files["wordmark.svg"] = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {f(word_w)} {f(CAPH)}">'
                         f'<title>Heretic</title><path d="{word_d}"/></svg>\n')

# Logo horizontal : symbole de 256 de haut, capitales = 0,30 du symbole, écart = 0,22 du symbole.
SYM = 256.0
cap_h = SYM * 0.30
wd, wl, wr = wordmark("HERETIC", cap_h, 0.22)
gap = SYM * 0.06               # le symbole a déjà une marge interne (rayons courts côté droit)
wx = SYM + gap - wl
wy = (SYM - cap_h) / 2 + 8      # aligné sur le centre de l'anneau (le symbole est décalé de 8)
W = SYM + gap + (wr - wl)
files["lockup-horizontal.svg"] = svg(math.ceil(W + 10), SYM, symbol_paths(dx=8, dy=8) + [("nonzero", shift(wd, wx, wy))])

# Logo empilé : symbole au-dessus, mot centré, capitales = 0,26 du symbole.
cap_s = SYM * 0.17
sd, sl, sr = wordmark("HERETIC", cap_s, 0.22)
sw = sr - sl
W2 = max(SYM, sw + 2 * 24)        # 24 de marge de chaque côté du mot
gap2 = SYM * 0.06
files["lockup-stacked.svg"] = svg(math.ceil(W2), math.ceil(SYM + gap2 + cap_s + 10),
                                  symbol_paths(dx=(W2 - SYM) / 2 + 8, dy=8) + [("nonzero", shift(sd, (W2 - sw) / 2 - sl, SYM + gap2))])

# Icônes : carré noir (sans arrondi, comme le site), symbole blanc cassé.
# - app-icon      : symbole complet, pour 48 px et plus (launcher, apple-touch, PWA) ;
# - favicon       : éclipse seule (les rayons disparaissent sous 32 px), pour 16 à 32 px.
TILE = ("nonzero", "M0 0H256V256H0Z")
def tile_svg(paths):
    body = f'<path fill="#000" d="{TILE[1]}"/><g fill="#f2efe9">' + "".join(
        f'<path fill-rule="{r}" d="{d}"/>' if r == "evenodd" else f'<path d="{d}"/>' for r, d in paths) + "</g>"
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256"><title>Heretic</title>{body}</svg>\n'
s_icon = 0.84                     # le symbole occupe ~84 % du carré
files["app-icon.svg"] = tile_svg(symbol_paths(dx=128 - 128 * s_icon + 6, dy=128 - 128 * s_icon + 6, s=s_icon))
s_fav = 0.86
files["favicon.svg"] = tile_svg(symbol_paths(dx=128 - 128 * s_fav, dy=128 - 128 * s_fav, s=s_fav, small=True))

for name, content in files.items():
    open(os.path.join(OUT, name), "w", encoding="utf-8").write(content)
    print(name, len(content), "octets")
print("axes de la police :", axes)

# ============================================================================
#  Fichier généré par Claude (Anthropic) via Claude Code le 09/12/2026.
# ============================================================================

"""Mini rasterizer for the logo SVGs (paths with M/L/H/V/A/Z, absolute or relative; fill + fill-rule).
Inkscape is broken on this machine and there's no browser, so this renders the actual path data with Pillow.
Usage: python svgraster.py out.png size [--bg #fff] [--fg #000] file.svg
"""
import math, re, sys
import xml.etree.ElementTree as ET
from PIL import Image, ImageDraw, ImageChops

TOKEN = re.compile(r"[MmLlHhVvAaZzCcQq]|-?\d*\.?\d+(?:e-?\d+)?")


def arc_points(x1, y1, rx, ry, phi, fa, fs, x2, y2, steps=96):
    # SVG endpoint -> center parameterisation (rx == ry, phi == 0 is enough for these logos)
    if x1 == x2 and y1 == y2:
        return []
    dx, dy = (x1 - x2) / 2, (y1 - y2) / 2
    r = rx
    lam = (dx * dx + dy * dy) / (r * r)
    if lam > 1:
        r *= math.sqrt(lam)
    sq = max(0.0, (r * r * r * r - r * r * dy * dy - r * r * dx * dx) / (r * r * dy * dy + r * r * dx * dx))
    coef = math.sqrt(sq) * (-1 if fa == fs else 1)
    cxp, cyp = coef * dy, -coef * dx
    cx, cy = cxp + (x1 + x2) / 2, cyp + (y1 + y2) / 2
    a1 = math.atan2((y1 - cy) / r, (x1 - cx) / r)
    a2 = math.atan2((y2 - cy) / r, (x2 - cx) / r)
    da = a2 - a1
    if fs and da < 0:
        da += 2 * math.pi
    if not fs and da > 0:
        da -= 2 * math.pi
    return [(cx + r * math.cos(a1 + da * i / steps), cy + r * math.sin(a1 + da * i / steps)) for i in range(1, steps + 1)]


def subpaths(d):
    toks = TOKEN.findall(d)
    i, cmd, x, y, sx, sy = 0, None, 0.0, 0.0, 0.0, 0.0
    cur, out = [], []
    num = lambda: float(toks[i])
    while i < len(toks):
        t = toks[i]
        if re.match(r"[A-Za-z]", t):
            cmd = t
            i += 1
            if cmd in "Zz":
                if cur:
                    out.append(cur)
                cur, x, y = [], sx, sy
                continue
        rel = cmd.islower()
        c = cmd.upper()
        if c == "M":
            nx, ny = float(toks[i]), float(toks[i + 1]); i += 2
            if rel: nx, ny = x + nx, y + ny
            if cur: out.append(cur)
            cur = [(nx, ny)]; x, y, sx, sy = nx, ny, nx, ny
            cmd = "l" if rel else "L"
        elif c == "L":
            nx, ny = float(toks[i]), float(toks[i + 1]); i += 2
            if rel: nx, ny = x + nx, y + ny
            cur.append((nx, ny)); x, y = nx, ny
        elif c == "H":
            nx = float(toks[i]); i += 1
            x = x + nx if rel else nx; cur.append((x, y))
        elif c == "V":
            ny = float(toks[i]); i += 1
            y = y + ny if rel else ny; cur.append((x, y))
        elif c == "A":
            rx, ry, phi, fa, fs, nx, ny = (float(v) for v in toks[i:i + 7]); i += 7
            if rel: nx, ny = x + nx, y + ny
            cur += arc_points(x, y, rx, ry, phi, int(fa), int(fs), nx, ny); x, y = nx, ny
        elif c == "C":
            v = [float(t) for t in toks[i:i + 6]]; i += 6
            if rel: v = [v[0] + x, v[1] + y, v[2] + x, v[3] + y, v[4] + x, v[5] + y]
            for j in range(1, 25):
                t = j / 24; mt = 1 - t
                cur.append((mt**3 * x + 3 * mt * mt * t * v[0] + 3 * mt * t * t * v[2] + t**3 * v[4],
                            mt**3 * y + 3 * mt * mt * t * v[1] + 3 * mt * t * t * v[3] + t**3 * v[5]))
            x, y = v[4], v[5]
        elif c == "Q":
            v = [float(t) for t in toks[i:i + 4]]; i += 4
            if rel: v = [v[0] + x, v[1] + y, v[2] + x, v[3] + y]
            for j in range(1, 17):
                t = j / 16; mt = 1 - t
                cur.append((mt * mt * x + 2 * mt * t * v[0] + t * t * v[2], mt * mt * y + 2 * mt * t * v[1] + t * t * v[3]))
            x, y = v[2], v[3]
        else:
            raise ValueError(f"unsupported command {cmd}")
    if cur:
        out.append(cur)
    return out


def render(svg, size, fg="#000", bg="#fff", ss=4):
    root = ET.parse(svg).getroot()
    vb = [float(v) for v in root.get("viewBox").split()]
    W = size * ss
    scale = W / vb[2]
    H = round(vb[3] * scale)
    img = Image.new("RGB", (W, H), bg)
    parent_fill = {}
    for g in root.iter():
        for child in g:
            parent_fill[child] = child.get("fill") or parent_fill.get(g) or g.get("fill")
    for el in root.iter():
        if not el.tag.endswith("path"):
            continue
        fill = el.get("fill") or parent_fill.get(el) or "#000"
        if fill == "none":
            continue
        color = fg if fill.lower() in ("#000", "#000000", "black", "currentcolor") else fill
        mask = Image.new("1", (W, H), 0)
        evenodd = el.get("fill-rule") == "evenodd"
        for sp in subpaths(el.get("d")):
            pts = [((px - vb[0]) * scale, (py - vb[1]) * scale) for px, py in sp]
            layer = Image.new("1", (W, H), 0)
            ImageDraw.Draw(layer).polygon(pts, fill=1)
            mask = ImageChops.logical_xor(mask, layer) if evenodd else ImageChops.logical_or(mask, layer)
        img.paste(color, mask=mask.convert("L"))
    return img.resize((size, round(H / ss)), Image.LANCZOS)


if __name__ == "__main__":
    args = sys.argv[1:]
    out, size = args[0], int(args[1])
    fg, bg = "#000", "#fff"
    if "--fg" in args: fg = args[args.index("--fg") + 1]
    if "--bg" in args: bg = args[args.index("--bg") + 1]
    render(args[-1], size, fg, bg).save(out)

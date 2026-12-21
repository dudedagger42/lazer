"""Post-process fixups for assets/devices art (run once from repo root).

usage: python tools/device-art/fixups.py [huntsman] [basilisk] [firefly]
Edits <name>.png, <name>-light.png and <name>.json in place.
"""
import json, sys
import numpy as np
import cv2
from PIL import Image

D = "assets/devices/"


def load(n):
    return (np.array(Image.open(D + n + ".png").convert("RGBA")),
            np.array(Image.open(D + n + "-light.png").convert("RGBA")),
            json.load(open(D + n + ".json")))


def save(n, base, light, meta):
    Image.fromarray(base, "RGBA").save(D + n + ".png", optimize=True)
    Image.fromarray(light, "RGBA").save(D + n + "-light.png", optimize=True)
    with open(D + n + ".json", "w") as f:
        json.dump(meta, f)


def huntsman():
    """Pad the left so body margins are symmetric (edge fade clipped left glow)."""
    base, light, meta = load("huntsman")
    a = base[..., 3] > 0
    xs = np.nonzero(a.any(0))[0]
    left, right = xs[0], base.shape[1] - 1 - xs[-1]
    left, right = int(left), int(right)
    pad = right - left
    if pad <= 0:
        return
    h, w = a.shape
    nb = np.zeros((h, w + pad, 4), np.uint8)
    nb[:, pad:] = base
    nl = np.zeros((h, w + pad, 4), np.uint8)
    nl[..., 1] = 255
    nl[..., 3] = 255
    nl[:, pad:] = light
    # left margin glow: keep the original left profile next to the body and
    # continue it into the pad as a ramp down from the old outer column, with
    # the same LED index (A) as that column.
    B, A = nl[..., 2], nl[..., 3]
    ramp = (np.arange(pad) + 1) / (pad + 1)
    B[:, :pad] = (light[:, :1, 2].astype(np.float64) * ramp[None]).astype(np.uint8)
    A[:, :pad] = light[:, :1, 3]
    B[A == 255] = 0
    nl[..., 2], nl[..., 3] = B, A
    for led in meta["leds"]:
        led[1] += pad
        led[3] += pad
    save("huntsman", nb, nl, meta)
    print("huntsman padded", pad)


def smooth_mask(a, k=15, scale=4, sigma=6):
    """close + 4x trace + gaussian contour smoothing -> antialiased coverage."""
    m = cv2.morphologyEx(a.astype(np.uint8) * 255, cv2.MORPH_CLOSE,
                         cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (k, k)))
    h, w = a.shape
    up = cv2.resize(m, (w * scale, h * scale), interpolation=cv2.INTER_LINEAR)
    cs, _ = cv2.findContours((up > 127).astype(np.uint8), cv2.RETR_EXTERNAL,
                             cv2.CHAIN_APPROX_NONE)
    c = max(cs, key=cv2.contourArea)[:, 0, :].astype(np.float64)
    s = sigma * scale
    r = int(3 * s)
    ker = np.exp(-0.5 * (np.arange(-r, r + 1) / s) ** 2)
    ker /= ker.sum()
    sm = np.stack([np.convolve(np.concatenate([c[-r:, i], c[:, i], c[:r, i]]),
                               ker, "valid") for i in range(2)], 1)
    out = np.zeros_like(up)
    cv2.fillPoly(out, [np.round(sm * 1).astype(np.int32)], 255, cv2.LINE_AA)
    return cv2.resize(out, (w, h), interpolation=cv2.INTER_AREA)


def signed_dist(mask):
    m = mask.astype(np.uint8)
    out = cv2.distanceTransform(1 - m, cv2.DIST_L2, 5)
    inn = cv2.distanceTransform(m, cv2.DIST_L2, 5)
    return out - inn


def basilisk():
    base, light, meta = load("basilisk")
    a = base[..., 3]
    cov = smooth_mask(a > 127)
    newm = cov > 127
    added = newm & (a <= 127)
    rgb = np.ascontiguousarray(base[..., :3])
    holes = ((a <= 127) & (cov > 0)).astype(np.uint8) * 255
    rgb = cv2.inpaint(rgb, holes, 5, cv2.INPAINT_TELEA)
    nb = base.copy()
    nb[..., :3] = np.where(holes[..., None] > 0, rgb, base[..., :3])
    nb[..., 3] = cov
    # glow ring: B as function of signed distance, learned from old art
    R, G, B, A = [light[..., i].copy() for i in range(4)]
    ring = A == 2
    sd_old = signed_dist(a > 127)
    bins = np.round(sd_old[ring]).astype(int)
    prof = {}
    for d in np.unique(bins):
        prof[d] = np.median(B[ring][bins == d])
    lo, hi = min(prof), max(prof)
    table = np.array([prof.get(d, 0) for d in range(lo, hi + 1)], np.float64)
    sd = signed_dist(newm)
    di = np.round(sd).astype(int)
    keep = (A == 0) | (A == 1)  # other glow indices untouched
    inr = (di >= lo) & (di <= hi) & ~keep
    nB = np.where(keep, B, 0).astype(np.float64)
    nB[inr] = table[di[inr] - lo]
    nB = cv2.GaussianBlur(nB, (0, 0), 1.0)
    nB = np.where(keep, B, nB)
    nA = np.where(keep, A, np.where(nB > 0, 2, 255))
    nB = np.where(nA == 255, 0, nB)
    # logo light (local index 1): even, smooth strokes
    logo = (G == 1) & (R > 0)
    if logo.any():
        lvl = np.median(R[logo])
        ys, xs = np.nonzero(logo)
        y0, y1 = max(ys.min() - 6, 0), ys.max() + 7
        x0, x1 = max(xs.min() - 6, 0), xs.max() + 7
        crop = (logo[y0:y1, x0:x1]).astype(np.float32)
        s = 4
        up = cv2.resize(crop, None, fx=s, fy=s, interpolation=cv2.INTER_CUBIC)
        up = cv2.GaussianBlur(up, (0, 0), 3.0)
        up = (up > 0.5).astype(np.float32)
        c = cv2.resize(up, (x1 - x0, y1 - y0), interpolation=cv2.INTER_AREA)
        sub = (slice(y0, y1), slice(x0, x1))
        Rs, Gs = R[sub], G[sub]
        free = (Gs == 1) | (Gs == 255) | (Rs == 0)
        Rs[(Gs == 1)] = 0
        Gs[(Gs == 1)] = 255
        on = (c > 0.02) & free
        Rs[on] = np.round(c[on] * lvl).astype(np.uint8)
        Gs[on] = 1
    nl = np.stack([R, G, np.clip(nB, 0, 255).astype(np.uint8),
                   nA.astype(np.uint8)], -1)
    save("basilisk", nb, nl, meta)
    print("basilisk smoothed; added px", int(added.sum()))


def firefly():
    """EXPERIMENTAL, not applied to the committed art (corner joins still
    show seams; see commit message). Straighten the top edge and make top corners mirror the bottom ones by
    shifting each column's top band (base + light) vertically. Notch shoulders
    (x in [NL, NR]) are left as traced."""
    base, light, meta = load("firefly")
    a = base[..., 3] > 127
    h, w = a.shape
    cols = np.nonzero(a.any(0))[0]
    x0, x1 = cols[0], cols[-1]
    bottom = np.array([h - 1 - np.argmax(a[::-1, x]) for x in range(w)])
    top = np.array([np.argmax(a[:, x]) for x in range(w)])
    flat_b = int(np.median(bottom[x0 + 60:x1 - 60]))
    flat_t = 91
    NL, NR = 425, 700
    band = 140
    nb, nl = base.copy(), light.copy()
    for x in range(x0, x1 + 1):
        if NL <= x <= NR:
            continue
        want = flat_t + (flat_b - bottom[x])
        d = int(want - top[x])
        if d == 0:
            continue
        for img, src in ((nb, base), (nl, light)):
            col = src[:band, x].copy()
            idx = np.clip(np.arange(band) - d, 0, band - 1)
            img[:band, x] = col[idx]
    # flat stretch: copy the top band of one clean reference column so the
    # rim and glow are perfectly straight; keep each column's own LED indices.
    def mode(v):
        v = v[v != 255]
        return np.bincount(v).argmax() if v.size else 255
    for lo, hi, ref in ((x0 + 30, NL - 10, 300), (NR + 10, x1 - 30, 900)):
        rb, rl = nb[:band, ref].copy(), nl[:band, ref].copy()
        for x in range(lo, hi + 1):
            g = mode(nl[:band, x, 1][nl[:band, x, 0] > 0])
            al = mode(nl[:band, x, 3][nl[:band, x, 2] > 0])
            nb[:band, x, 3] = rb[:, 3]
            col = rl.copy()
            col[:, 1] = np.where(col[:, 0] > 0, g, col[:, 1])
            col[:, 3] = np.where(col[:, 2] > 0, al, col[:, 3])
            nl[:band, x] = col
    save("firefly", nb, nl, meta)
    print("firefly top straightened")


if __name__ == "__main__":
    for n in sys.argv[1:] or ["huntsman", "basilisk"]:
        globals()[n]()

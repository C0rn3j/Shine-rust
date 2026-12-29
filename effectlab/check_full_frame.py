"""Compare EffectLab live RGB frames, including weapon, excluding console glyphs."""
import argparse
import hashlib
import json
from pathlib import Path

from PIL import Image, ImageChops

YELLOW = (255, 255, 0)
WHITE = (255, 255, 255)
CYAN = (0, 255, 255)
TIMEOUT_LINES = [(4, 7, 403, 19, YELLOW), (4, 23, 70, 32, YELLOW), (4, 37, 184, 47, WHITE)]
TIMEOUT_HASH = "b6d52e8b788e514d306a3b09f98c6d9e2a62d64a6f25fbb1e3d35c6659e168b2"
GREETING_LINES = [(4, 8, 126, 18, WHITE), (4, 22, 66, 33, CYAN), (4, 37, 403, 49, YELLOW)]
GREETING_MAT44_HASH = "533774277d2fc8d35a2539f3a5b3e65942c99c482d4872a6e8d87591338a423d"
GREETING_SPARKS01_HASH = "a372d0a981d6e2a7412b571a6ad9b738bbedb6afdcdbfdab0406b888f5177f19"
PLAYERS05_EXTRA_LINES = [(4, 51, 172, 64, WHITE)]
PLAYERS05_EXTRA_HASH = "f3573550d8deb42cf9ee008ba76285bb3fe09188cc6dfdd70c209840ed33101e"


def image(path):
    with Image.open(path) as src:
        if src.size != (640, 480):
            raise ValueError(f"{path}: expected 640x480")
        return src.convert("RGB")


def glyphs(ref, lines):
    mask = {}
    bits = bytearray()
    for left, top, right, bottom, color in lines:
        for y in range(top, bottom):
            for x in range(left, right):
                matches = ref.getpixel((x, y)) == color
                bits.append(matches)
                if matches:
                    mask[x, y] = color
    return mask, hashlib.sha256(bits).hexdigest()


def crop_box(key):
    if key.startswith(("Water", "Liquids", "Pools")):
        return (180, 269, 380, 286)
    if key.startswith(("Floors", "Heat", "Acid")):
        return (176, 350, 360, 464)
    return (200, 52, 440, 290)


def console_masks(root):
    # Derive fixed text from OG alone. Validate every bit, including spaces.
    verified = {}
    mat44 = root / "Materials44/captures/live20.png"
    if mat44.exists():
        ref = image(mat44)
        mask, digest = glyphs(ref, TIMEOUT_LINES)
        if digest == TIMEOUT_HASH:
            verified["timeout"] = mask
        # The server greeting overlaps white signage in Materials44. Sparks01
        # has a clear background behind "Version 7.00 Server". Require both
        # known controls and mask only the clean glyphs, never the sign.
        control = root / "Sparks01/captures/live20.png"
        if control.exists() and glyphs(ref, GREETING_LINES)[1] == GREETING_MAT44_HASH:
            gmask, gdigest = glyphs(image(control), GREETING_LINES)
            if gdigest == GREETING_SPARKS01_HASH:
                verified["greeting"] = gmask
    if not verified:
        raise ValueError("Unexpected Materials44 console glyphs; inspect OG before masking")
    return verified


def console_mask(root):
    masks = console_masks(root)
    return masks.get("timeout") or masks["greeting"]


def _resolve_frame_mask(og, key, mask_or_masks):
    if isinstance(mask_or_masks, dict) and all(isinstance(k, tuple) for k in mask_or_masks):
        for xy, color in mask_or_masks.items():
            if og.getpixel(xy) != color:
                raise ValueError(f"{key}: unexpected OG console at {xy}")
        return mask_or_masks, "single"
    candidates = mask_or_masks.items() if isinstance(mask_or_masks, dict) else enumerate(mask_or_masks)
    for label, candidate in candidates:
        if all(og.getpixel(xy) == color for xy, color in candidate.items()):
            return candidate, str(label)
    raise ValueError(f"{key}: OG console did not match any verified mask")


def bay_metrics(root, key, mask, *, sheets=False, sheets_on_diff=False):
    folder = root / key / "captures"
    if json.loads((folder / "report.json").read_text())["start"] != key:
        raise ValueError(f"{key}: wrong spawn")
    box = crop_box(key)
    counts = []
    worst_crop = 0
    max_delta = 0
    frame_stats = []
    for backend in ("legacy", "modern"):
        for frame in ("live20.png", "live23.png"):
            og = image(folder / frame)
            native = image(folder / backend / frame)
            delta = ImageChops.difference(og, native)
            frame_mask, _ = _resolve_frame_mask(og, f"{key} {frame}", mask)
            if key == "Players05":
                # OG's fourth console line: "LabBot spáchal sebevrazdu".
                # A different message or background white pixel invalidates
                # the bitmap; leave the whole line in the score in that case.
                extra, digest = glyphs(og, PLAYERS05_EXTRA_LINES)
                if digest == PLAYERS05_EXTRA_HASH:
                    frame_mask = frame_mask | extra
            for xy in frame_mask:
                delta.putpixel(xy, (0, 0, 0))
            red, green, blue = delta.split()
            peak = ImageChops.lighter(red, ImageChops.lighter(green, blue))
            hist = peak.histogram()
            count = sum(hist[1:])
            counts.append(count)
            worst_crop = max(worst_crop, sum(peak.crop(box).histogram()[1:]))
            if count:
                fmax = max(i for i, v in enumerate(hist) if v)
                max_delta = max(max_delta, fmax)
                frame_stats.append((f"{backend[0].upper()}{frame[4:6]}", count,
                                    sum(hist[2:]), sum(hist[4:]), fmax, peak.getbbox()))
            if sheets or (sheets_on_diff and count):
                sheet = Image.new("RGB", (1280, 960))
                sheet.paste(og, (0, 0))
                sheet.paste(native, (640, 0))
                sheet.paste(delta.point(lambda n: min(255, n * 16)), (0, 480))
                sheet.paste(peak.point(lambda n: 255 if n else 0), (640, 480))
                sheet.save(folder / backend / f"compare-{frame}")
    return dict(
        counts=counts,
        crop=worst_crop,
        max_delta=max_delta,
        backend_mismatch=(counts[0], counts[1]) != (counts[2], counts[3]),
        frame_stats=frame_stats,
    )


def check_bay(root, key, mask, *, sheets=False, sheets_on_diff=False):
    return bay_metrics(root, key, mask, sheets=sheets, sheets_on_diff=sheets_on_diff)["counts"]


def discover_bays(root):
    found = sorted(p.parent.parent.name for p in root.glob("*/captures/report.json"))
    shots_path = Path(__file__).resolve().parents[1] / "target/effectlab/shots.json"
    if shots_path.exists():
        order = {k: i for i, k in enumerate(json.loads(shots_path.read_text()))}
        found.sort(key=lambda k: (order.get(k, len(order)), k))
    return found


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="suite.py output including Materials44")
    parser.add_argument("bays", nargs="*", default=None)
    parser.add_argument("--all", action="store_true", help="Score every completed bay under root")
    parser.add_argument("--crops", action="store_true", help="Print worst exhibit crop count per bay")
    parser.add_argument("--stats", action="store_true", help="Print max delta, >1/>3 counts, and diff bbox on failures")
    parser.add_argument("--sheets", action="store_true", help="Save OG, Native, 16× RGB difference and changed pixels per frame and backend")
    parser.add_argument("--sheets-on-diff", action="store_true", help="Save comparison sheets only for non-zero frames")
    parser.add_argument("--console-reference", type=Path, help="Suite containing verified OG controls for the selected bays' console message")
    args = parser.parse_args()
    if args.all and args.bays:
        parser.error("Use either --all or explicit bay IDs, not both")
    bays = discover_bays(args.root) if args.all else (args.bays or ["Materials44"])
    masks = console_masks(args.console_reference or args.root)
    exact = 0
    differing = 0
    mismatches = 0
    for key in bays:
        metrics = bay_metrics(args.root, key, masks, sheets=args.sheets, sheets_on_diff=args.sheets_on_diff)
        counts = metrics["counts"]
        line = f"{key}: Legacy {counts[0]}/{counts[1]} · Modern {counts[2]}/{counts[3]}"
        if args.crops:
            line += f" · {metrics['crop']}"
        if args.stats and metrics["frame_stats"]:
            details = "; ".join(
                f"{tag}: n={n} >1={g1} >3={g3} max={mx} box={bb}"
                for tag, n, g1, g3, mx, bb in metrics["frame_stats"]
            )
            line += f"  [{details}]"
        print(line)
        if any(counts):
            differing += 1
        else:
            exact += 1
        if metrics["backend_mismatch"]:
            mismatches += 1
    if len(bays) > 1:
        print(f"Summary: {exact}/{len(bays)} exact, {differing} differing, {mismatches} backend mismatches")
    raise SystemExit(int(differing > 0))

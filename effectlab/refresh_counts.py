"""Refresh checklist rows from a verified suite, or verify shots.json parity."""
import argparse
import json
from pathlib import Path
import re

from check_full_frame import bay_metrics, console_masks
from summarize import rows


def crop_count(folder, key):
    from PIL import ImageChops
    from check_full_frame import crop_box, image

    box = crop_box(key)
    worst = 0
    for frame in ("live20.png", "live23.png"):
        original = image(folder / frame).crop(box)
        for backend in ("legacy", "modern"):
            native = image(folder / backend / frame).crop(box)
            r, g, b = ImageChops.difference(original, native).split()
            peak = ImageChops.lighter(r, ImageChops.lighter(g, b))
            worst = max(worst, peak.width * peak.height - peak.histogram()[0])
    return worst


def refresh(root, text, *, enhanced=False, console_reference=None):
    masks = console_masks(console_reference or root)
    suffix = r" \(enhanced\)" if enhanced else ""
    for key in sorted({row[0] for row in rows(root)}):
        pattern = rf"^- \[[ x]\] ({re.escape(key)} .+? — )\d+/\d+ · \d+/\d+ · \d+{suffix}$"
        if enhanced and not re.search(pattern, text, flags=re.M):
            continue
        metrics = bay_metrics(root, key, masks)
        counts = metrics["counts"]
        crop = metrics["crop"]
        mark = " " if (any(counts) or crop) else "x"
        values = "{}/{} · {}/{}".format(*counts)
        tail = " (enhanced)" if enhanced else ""
        text, changed = re.subn(pattern, rf"- [{mark}] \g<1>{values} · {crop}{tail}", text, flags=re.M)
        if changed != 1:
            raise ValueError(f"{key}: expected one numeric checklist row, got {changed}")
    return text


def verify_shots(shots_path, text):
    shots = json.loads(Path(shots_path).read_text())
    sf_idx = text.find("### Single-frame matches")
    rc_idx = text.find("## Reading the checklist")
    std_rows = {}
    enh_rows = []
    errors = []
    for m in re.finditer(r"^- \[([ x])\] ([A-Za-z0-9_]+) `([^`]+)`(.*)$", text, flags=re.M):
        pos = m.start()
        if sf_idx != -1 and rc_idx != -1 and sf_idx <= pos < rc_idx:
            continue
        mark, bid, name, rest = m.groups()
        if "(enhanced)" in rest:
            enh_rows.append((mark, bid, name, rest))
            cm = re.search(r"— (\d+)/(\d+) · (\d+)/(\d+) · (\d+) \(enhanced\)$", rest)
            if not cm:
                errors.append(f"Malformed enhanced row: {bid} {rest!r}")
            else:
                expected = "x" if all(int(n) == 0 for n in cm.groups()) else " "
                if mark != expected:
                    errors.append(f"Enhanced checkbox mismatch: {bid} [{mark}] vs [{expected}]")
            continue
        if bid in std_rows:
            errors.append(f"Duplicate bay ID in document: {bid}")
        std_rows[bid] = (mark, name, rest)
        if "— missing asset" in rest:
            if mark != " ":
                errors.append(f"Missing row should be unchecked: {bid}")
            if bid in shots and not shots[bid].get("missing"):
                errors.append(f"Bay marked missing in doc is not missing in shots.json: {bid}")
        else:
            cm = re.search(r"— (\d+)/(\d+) · (\d+)/(\d+) · (\d+)$", rest)
            if not cm:
                errors.append(f"Malformed standard row: {bid} {rest!r}")
            else:
                expected = "x" if all(int(n) == 0 for n in cm.groups()) else " "
                if mark != expected:
                    errors.append(f"Checkbox mismatch: {bid} [{mark}] vs [{expected}]")
    extra = sorted(set(std_rows) - set(shots))
    missing = sorted(set(shots) - set(std_rows))
    if extra:
        errors.append(f"Extra bay IDs in doc not in shots.json: {extra}")
    if missing:
        errors.append(f"Missing bay IDs from shots.json not in doc: {missing}")
    for bid in sorted(set(std_rows) & set(shots)):
        _, md_name, _ = std_rows[bid]
        s_name = shots[bid]["name"]
        if md_name != s_name:
            errors.append(f"Name mismatch for {bid}: doc={md_name!r} vs shots.json={s_name!r}")
    return errors, len(std_rows), len(enh_rows)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("suite", type=Path, nargs="?")
    parser.add_argument("document", type=Path)
    parser.add_argument("--enhanced", action="store_true", help="Refresh '(enhanced)' rows instead of standard rows")
    parser.add_argument("--console-reference", type=Path, help="Suite containing verified OG console controls")
    parser.add_argument("--verify-shots", type=Path, help="Verify 1:1 (bay_id, name) and checkbox parity against shots.json")
    args = parser.parse_args()
    if args.verify_shots:
        errors, std_count, enh_count = verify_shots(args.verify_shots, args.document.read_text())
        if errors:
            raise SystemExit("\n".join(errors))
        print(f"Verified {std_count} standard/missing rows and {enh_count} enhanced rows against {args.verify_shots}")
    else:
        if args.suite is None:
            parser.error("suite directory is required unless --verify-shots is specified")
        args.document.write_text(
            refresh(args.suite, args.document.read_text(),
                    enhanced=args.enhanced, console_reference=args.console_reference)
        )

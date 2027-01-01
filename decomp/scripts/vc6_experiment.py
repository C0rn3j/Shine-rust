#!/usr/bin/env python3
"""Compare SP4 traces or test a bounded set of C++ source hypotheses."""
import argparse
from collections import Counter
import hashlib
import itertools
import json
import math
from pathlib import Path
import tempfile

import auto_search
import try_match as tm
import vc6_trace as vc
from verify_rendogl import read_coff


def decisions(events, label=None):
    """Keep repeated attempts separate, even across label sweeps and functions."""
    out = {}
    seen = Counter()
    fn = 0
    current = key = None
    for event in events:
        kind = event["event"]
        if kind == "function":
            fn += 1
            current = key = None
        elif kind == "order":
            current = event["label"]
            key = None
        elif kind == "pair":
            prefix = (fn, current, event["candidate"])
            seen[prefix] += 1
            key = (*prefix, seen[prefix])
            out[key] = dict(anchor=event["anchor"], score=None, survivor=None)
        elif kind == "size" and key:
            out[key]["score"] = event["score"]
        elif kind == "merge" and key:
            out[key].update(survivor=event["survivor"], credit=event["credit"],
                            start=event["start_after"], target=event["target_after"])
        elif kind in ("snapshot", "write"):
            raise ValueError("use ordinary merge traces for comparison (omit --model-label and --watch)")
    if label is not None:
        out = {k: v for k, v in out.items() if k[1] == label}
    return out


def changes(base, other):
    result = []
    for key in dict.fromkeys([*base, *other]):
        old, new = base.get(key), other.get(key)
        if old == new:
            continue
        # Ignore churn among rejected pairs that never reached the size test.
        if not any(d and (d["score"] is not None or d["survivor"] is not None) for d in (old, new)):
            continue
        result.append(dict(key=key, before=old, after=new))
    return result


def describe(d):
    if d is None:
        return "absent"
    score = "-" if d["score"] is None else d["score"]
    if d["survivor"] is None:
        return f'reject vs {d["anchor"]} score={score}'
    swap = f' swap {d["anchor"]}' if d["anchor"] != d["survivor"] else ""
    return (f'keep {d["survivor"]}{swap} score={score} credit={d["credit"]} '
            f'after={d["start"]}->{d["target"]}')


def compact(diff, limit):
    lines = []
    # Show direct comparisons before unmatched tuples when a layout changes.
    ordered = sorted(diff, key=lambda item: item["before"] is None or item["after"] is None)
    if diff and all(item["before"] is None or item["after"] is None for item in diff):
        lines.append("  Only added/removed attempts; check tuple numbering.")
    for item in ordered[:limit]:
        fn, label, candidate, attempt = item["key"]
        lines.append(f'  F{fn} L{label} candidate {candidate} #{attempt}: '
                     f'{describe(item["before"])} => {describe(item["after"])}')
    if len(diff) > limit:
        lines.append(f"  {len(diff) - limit} more changes")
    return "\n".join(lines)


def compare(args):
    def load(path):
        with path.open() as f:
            return decisions(map(json.loads, f), args.label)

    base = load(args.baseline)
    if not base:
        raise ValueError("no baseline pairs for this selection")
    for path in args.traces:
        other = load(path)
        if not other:
            raise ValueError(f"{path}: no pairs for this selection")
        diff = changes(base, other)
        print(f"{path}: {len(diff)} changed decisions")
        if diff:
            print(compact(diff, args.limit))


def generate(paths, ledge, cap):
    """First template defaults are the baseline. Bound expansion before rendering."""
    count = 0
    for path in paths:
        if ledge:
            options = ((label, text) for label, text, _ in vc.variants([path], True))
            count += 4
        else:
            axes, render, clean = auto_search._parse_template_axes(path.read_text())
            count += math.prod(len(axis.choices) for axis in axes)
            names = [axis.name for axis in axes]
            options = ((f"{path}:{i}", render(clean, dict(zip(names, values))))
                       for i, values in enumerate(itertools.product(*(axis.choices for axis in axes))))
        if count > cap:
            raise ValueError(f"more than {cap} combinations; narrow the axes or raise --max-cases")
        yield from options


def codegen(path, symbol):
    """Group only identical function bytes and ordered COFF relocation targets."""
    raw = tm.diff_func.parse_obj_functions(path)[0][symbol]
    sections, symbols = read_coff(path)
    (section, start), = [(sec, off) for name, sec, off in symbols.values() if name == symbol and sec > 0]
    relocs = tuple((off - start, kind, symbols[idx][0]) for off, idx, kind in sections[section][1]
                   if start <= off < start + len(raw))
    return raw, relocs


def branch(raw, va, offset):
    for insn in tm.disassemble_bytes(raw, va):
        if insn.offset == offset and insn.mnemonic.startswith(("j", "loop")) and insn.operands.startswith("0x"):
            dest = int(insn.operands, 16) - va
            if 0 <= dest < len(raw):
                return f"{insn.mnemonic} +0x{dest:x}"
    return None


def shortlist(rows, top, goal):
    """Trace the baseline plus the best distinct alternatives, prioritizing the branch goal."""
    base = rows[0]
    if base.get("error"):
        raise ValueError(f'baseline failed: {base["error"][:300]}')
    unique = {base["code"]: 0}
    ranked = []
    base["status"] = "baseline"
    for i, row in enumerate(rows[1:], 1):
        if row.get("error"):
            row["status"] = "error"
        elif row["code"] in unique:
            row.update(status="duplicate", duplicate_of=unique[row["code"]])
        else:
            unique[row["code"]] = i
            row["status"] = "outside shortlist"
            ranked.append(i)
    def priority(i):
        row = rows[i]
        improved = row["diffs"] < base["diffs"]
        return (not improved, row["diffs"] if improved else 0, row.get("branch") != goal,
                row["diffs"], abs(row["delta"]), i)

    ranked.sort(key=priority)
    for rank, i in enumerate(ranked, 1):
        rows[i]["rank"] = rank
        if rank <= top:
            rows[i]["status"] = "selected"
    return [0, *ranked[:top]]


def outcome(row, baseline):
    if not row["diffs"]:
        return "masked match"
    if row["diffs"] < baseline["diffs"]:
        return "improved"
    return "rejected"


def compile_cases(cases, spec, includes, root):
    settings = dict(compiler="msvc6.4", flags=vc.FLAGS, runner="wibo", include_dirs=includes)
    batch = [(key, text) for key, (_, text) in cases.items()]
    results = tm.eval_variants(batch, spec, work_dir=root, **settings)
    by_key = {r.label: r for r in results}
    # One syntax error can make CL return failure for the entire batch.
    # Retry in a fresh directory so a previous object cannot mask an error.
    failed = [(key, text) for key, text in batch if by_key[key].error]
    if len(failed) > 1:
        retry = tm.eval_variants(failed, spec, work_dir=root / "retry", batch_size=1, **settings)
        by_key.update((r.label, r) for r in retry)
    return by_key


def run(args):
    if hashlib.sha256((vc.BIN / "c2.dll").read_bytes()).hexdigest() != vc.C2_HASH:
        raise ValueError("tracing requires the bundled SP4 c2.dll")
    spec = tm.resolve_target(args.target, va=args.va)
    goal = None
    if args.branch is not None:
        goal = branch(tm.load_target_bytes(spec), spec.va, args.branch)
        if goal is None:
            raise ValueError("--branch must identify a direct local jump in the original")
    cases = {}
    generated = 0
    for name, text in generate(args.sources, args.ledge, args.max_cases):
        generated += 1
        cases.setdefault(hashlib.sha256(text.encode()).hexdigest(), (name, text))
    includes = list(dict.fromkeys(p.resolve().parent for p in args.sources))
    args.out.mkdir(parents=True)
    with tempfile.TemporaryDirectory() as tmp:
        results = compile_cases(cases, spec, includes, Path(tmp))
        rows = []
        targets = {}
        for key, (name, _) in cases.items():
            r = results[key]
            row = dict(source=name, sha256=key, diffs=r.masked_diffs, delta=r.len_delta, error=r.error)
            rows.append(row)
            if r.error:
                continue
            raw, relocs = codegen(Path(r.obj_path), r.symbol)
            code = hashlib.sha256(raw + repr(relocs).encode()).hexdigest()
            row["code"] = code
            if goal is not None:
                if code not in targets:
                    targets[code] = branch(raw, spec.va, args.branch)
                row["branch"] = targets[code]
        report = args.out / "ranking.json"
        report.write_text(json.dumps(rows, indent=2) + "\n")
        selected = shortlist(rows, args.top, goal)
        overlay = tm._build_include_overlay(Path(tmp) / "trace-headers", None, args.target, includes)
        best = rows[0]["diffs"]
        for i, row in enumerate(rows):
            if "rank" in row:
                row["outcome"] = outcome(row, rows[0])
                if row["diffs"] < best:
                    (args.out / f"{i}.cpp").write_text(cases[row["sha256"]][1])
        report.write_text(json.dumps(rows, indent=2) + "\n")
        for index in selected:
            row = rows[index]
            key = row["sha256"]
            r = results[key]
            src = args.out / f"{index}.cpp"
            src.write_text(cases[key][1])
            obj = Path(tmp) / f"traced{index}.obj"
            events = vc.trace(src, obj, [overlay], args.min_tuples, -1)
            src.with_suffix(".jsonl").write_text("".join(json.dumps(e) + "\n" for e in events))
            if codegen(obj, r.symbol) != codegen(Path(r.obj_path), r.symbol):
                raise ValueError(f"case {index}: traced code differs from ranked object")
            vc.check_credits(events)
            observed = decisions(events, args.label)
            if not index:
                baseline = observed
                if args.label is not None and not baseline:
                    raise ValueError("baseline has no pairs for --label")
                continue
            row["changes"] = changes(baseline, observed)
            row["status"] = "traced"
            row["pairs"] = len(observed)
        report.write_text(json.dumps(rows, indent=2) + "\n")
        counts = Counter(r["status"] for r in rows)
        print(f"{spec.name}: baseline {best} masked differences" +
              (f", +0x{args.branch:x} goal {goal}, got {rows[0]['branch']}" if goal else ""))
        print(f"{generated} generated, {len(rows)-counts['error']} compiled, {counts['error']} compile errors, "
              f"{len(rows)-counts['error']-counts['duplicate']} distinct bodies, "
              f"traced {len(selected)-1} alternatives, "
              f"{sum('rank' in r and r['diffs'] < best for r in rows)} improved")
        for i in selected[1:]:
            row = rows[i]
            branch_text = (row.get("branch") or "no local branch") if goal else ""
            count = len(row["changes"])
            print(f'#{i} {row["outcome"]}: {row["diffs"]} diffs, {row["delta"]:+d} B, '
                  f'{count} changed decision{"s" if count != 1 else ""}' + (f', {branch_text}' if goal else ""))
            if row["changes"]:
                print(compact(row["changes"], args.limit))
        print(f"Details: {report}")
        if len(rows) > 1 and counts["error"] == len(rows)-1:
            raise ValueError("all alternatives failed to compile")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(required=True)
    diff = sub.add_parser("compare", help="compare saved .jsonl merge traces")
    diff.add_argument("baseline", type=Path)
    diff.add_argument("traces", type=Path, nargs="+")
    diff.set_defaults(action=compare)
    exp = sub.add_parser("run", help="compile sources or auto_search templates and compare shortlisted traces")
    exp.add_argument("sources", type=Path, nargs="+", help="first source's default choices are the baseline")
    exp.add_argument("--target", default="ShineEng")
    exp.add_argument("--va", required=True, type=lambda s: int(s, 0))
    exp.add_argument("--branch", type=lambda s: int(s, 0), help="prioritize the original local jump at this offset")
    exp.add_argument("--ledge", action="store_true", help="generate the four ledge variants instead of template axes")
    exp.add_argument("--top", type=int, default=3, help="maximum distinct alternatives to trace")
    exp.add_argument("--max-cases", type=int, default=256)
    exp.add_argument("--min-tuples", type=int, default=1)
    exp.add_argument("--out", type=Path, required=True)
    exp.set_defaults(action=run)
    for cmd in (exp, diff):
        cmd.add_argument("--limit", type=int, default=4, help="maximum changes printed per comparison")
        cmd.add_argument("--label", type=int, help="restrict comparison to one C2 label")
    args = parser.parse_args()
    if args.limit < 1 or (args.action == run and min(args.top, args.max_cases, args.min_tuples) < 1):
        parser.error("limits must be positive")
    try:
        args.action(args)
    except (ValueError, RuntimeError, OSError) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()

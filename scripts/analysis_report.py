#!/usr/bin/env python3
"""Render Ghidra analysis snapshots independently of Rust implementation status."""
import argparse
from collections import defaultdict
import csv
import json
from pathlib import Path
import tempfile

from ghidra_mcp import PROGRAMS
from re_tracking import COLUMNS, summary, tracking

VIRTUAL_CALLS = Path(__file__).resolve().parents[1] / "progress/verified-virtual-calls.csv"


def compact(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False)


def write_rows(path, columns, rows):
    with path.open("w", encoding="utf-8", newline="") as stream:
        writer = csv.writer(stream, lineterminator="\n")
        keys = columns.split()
        writer.writerow(keys)
        for row in rows:
            writer.writerow(compact(v) if isinstance(v, (list, dict)) else v
                            for v in (row.get(k) for k in keys))


def quality(functions, audit, signatures):
    entries = {f["address"] for f in functions}
    if set(audit["decompiled_entries"]) != entries or len(entries) != len(audit["decompiled_entries"]):
        raise ValueError("Incomplete decompiler audit or inconsistent snapshot")
    flags = defaultdict(set)
    dependencies = {}
    for r in signatures["findings"]:
        if r["key"] in entries:
            flags[r["key"]].add(r["kind"])
    for r in audit["findings"]:
        if r["va"] not in entries:
            continue
        flags[r["va"]].add(r["reason"])
        if r["reason"] == "register-or-stack":
            dependencies[r["va"]] = r["evidence"]
    for f in sorted(functions, key=lambda x: x["address"]):
        va = f["address"]
        yield dict(f, issues="|".join(sorted(flags[va])), dependencies=dependencies.get(va),
                   decompiled="decompile-failed" not in flags[va])


def classes(analysis):
    records = {r["va"]: dict(r) for r in analysis["class_records"]}
    for r in records.values():
        r["symbol"] = r.pop("name", None)
        r["referenced_by"] = sorted(set(r["referenced_by"]))
    seen = set()
    for edge in analysis["registrations"]:
        seen.add(edge["va"])
        r = records.get(edge["va"], {})
        yield {**r, **edge, "type": r.get("type", "registration")}
    for fac in analysis.get("factories", ()):
        seen.add(fac["va"])
        r = records.get(fac["va"], {})
        merged = {**r, **fac, "type": r.get("type", "factory_registration")}
        merged["factory_name"] = fac.get("name")
        yield merged
    yield from (r for va, r in records.items() if va not in seen)


def annotate_virtual_calls(name, calls, slots, reviewed):
    sites = {(r["caller"], r["va"]): r for r in calls}
    targets = {(r["table"], r["offset"]): r["target"] for r in slots}
    for row in reviewed:
        if row["program"] != name:
            continue
        site = sites.get((row["caller"], row["site"]))
        offset = int(row["offset"])
        if (not site or site["kind"] not in ("indirect", "virtual")
                or not site["operand"].lower().endswith(f"+ {offset:#x}]")
                or targets.get((row["table"], offset)) != row["target"]):
            raise ValueError(f"Stale reviewed virtual call: {row}")
        site["kind"] = "virtual"
        site.setdefault("reviewed_targets", []).append(
            dict(table=row["table"], offset=offset, target=row["target"]))


def callgraph(path, program, calls):
    # One line per call site for reviewable diffs. Names and signatures live in the function CSV.
    with path.open("w", encoding="utf-8") as stream:
        stream.write('{"program":' + compact(program) + ',"calls":[\n')
        for index, row in enumerate(sorted(calls, key=lambda x: (x["caller"], x["va"]))):
            if index:
                stream.write(",\n")
            stream.write(compact({k: row[k] for k in (
                "caller", "va", "kind", "target", "operand", "call_references",
                "reviewed_targets") if k in row}))
        stream.write("\n]}\n")


def render(name, source, output):
    def load(kind):
        data = json.loads((source / f"{name}-{kind}.json").read_text(encoding="utf-8"))
        if data["program"]["sha256"].lower() != PROGRAMS[name]:
            raise ValueError(f"{name}: mismatched {kind} SHA-256")
        return data

    inventory = load("inventory")
    analysis = load("analysis")
    if inventory["program"]["image_base"] != analysis["program"]["image_base"]:
        raise ValueError(f"{name}: image base changed")
    functions = inventory["functions"]
    slots = sorted(analysis["vtable_candidates"], key=lambda r: (r["table"], r["offset"]))
    by_slot = {r["va"]: r for r in slots}
    callbacks = sorted(analysis["code_pointers"], key=lambda r: r["va"])
    for r in callbacks:
        slot = by_slot.get(r["va"])
        if slot:
            r.update(table=slot["table"], offset=slot["offset"])
    aliases = sorted(analysis["typedefs"], key=lambda r: r["path"])
    for alias in aliases:
        if "uses" in alias:
            alias["uses"].sort(key=lambda r: (r["va"], r["name"], r["storage"]))
    write_rows(output / f"{name}-vtables.csv",
               "table name offset va rva target function signature thunk", slots)
    write_rows(output / f"{name}-classes.csv",
               "va rva type symbol name parent site name_address static_parent_word static_creator_word referenced_by factory_name registry creator class_id flags hierarchy_node",
               sorted(classes(analysis), key=lambda r: (r["va"], r.get("site", ""))))
    write_rows(output / f"{name}-callbacks.csv",
               "va rva source label table offset target function thunk", callbacks)
    write_rows(output / f"{name}-typedefs.csv",
               "path target size pointee component_offset uses", aliases)
    audit = load("audit")
    checks = list(quality(functions, audit, load("validation")))
    write_rows(output / f"{name}-function-quality.csv",
               "address rva name body_size calling_convention thunk decompiled issues dependencies",
               checks)
    tracked = list(tracking(name, checks, audit))
    write_rows(output / f"{name}-re.csv", COLUMNS, tracked)
    print(f"{name} RE: {compact(summary(tracked))}")
    with VIRTUAL_CALLS.open(encoding="utf-8") as stream:
        annotate_virtual_calls(name, analysis["calls"], slots, csv.DictReader(stream))
    callgraph(output / f"{name}-callgraph.json", inventory["program"], analysis["calls"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(dir=args.output) as tmp:
        for name in PROGRAMS:
            render(name, args.source, Path(tmp))
        for path in Path(tmp).iterdir():
            path.replace(args.output / path.name)


if __name__ == "__main__":
    main()

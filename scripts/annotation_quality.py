#!/usr/bin/env python3
"""Compare read-only Ghidra snapshots with a committed progress baseline."""
import argparse
from collections import Counter
import csv
import io
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

from analysis_report import PROGRAMS, VIRTUAL_CALLS, annotate_virtual_calls, write_rows
from re_tracking import evidence

REPO = Path(__file__).resolve().parents[1]


def git(*args):
    return subprocess.check_output(["git", *args], cwd=REPO).decode("utf-8")


def baseline(name, revision):
    files = set(git("ls-tree", "-r", "--name-only", revision, "progress").splitlines())
    initial = not any(path == f"progress/{name}.csv" or path.startswith(f"progress/{name}-")
                      for path in files)
    def rows(suffix):
        path = f"progress/{name}{suffix}.csv"
        if path not in files:
            if suffix in ("-annotations", "-function-quality", "-typedefs"):
                return None
            if initial:
                return []
            raise ValueError(f"Missing baseline {revision}:{path}")
        return list(csv.DictReader(io.StringIO(git("show", f"{revision}:{path}"))))
    return {k: rows(s) for k, s in (("functions", ""), ("globals", "-globals"),
            ("structs", "-structs"), ("enums", "-enums"), ("annotations", "-annotations"),
            ("quality", "-function-quality"), ("typedefs", "-typedefs"))}


def changes(old, current):
    """Names at a stable address/offset, and offsets of surviving named fields."""
    obsolete = set()
    drift = []
    def rename(before, after):
        if before and before != after:
            if "::" not in before and after and after.endswith("::" + before):
                return
            obsolete.add(before)
            if "::" in before and before.split("::")[-1] != (after or "").split("::")[-1]:
                obsolete.add(before.split("::")[-1])

    for group in ("functions", "globals"):
        names = {r["address"]: r["name"] for r in current[group]}
        for r in old[group]:
            rename(r["name"], names.get(r["address"]))
    structs = {s["path"]: s for s in current["structs"]}
    for s in old["structs"]:
        path = s["path"]
        if path not in structs:
            obsolete.add(path.split("/")[-1])
            drift.append(dict(kind="removed-structure", key=path))
            continue
        now = structs[path]
        for prop in ("alignment", "packed"):
            if prop in s and str(s[prop]) != str(now[prop]):
                drift.append(dict(kind="structure-" + prop, key=path, before=s[prop], after=now[prop]))
        if int(s["size"]) != now["size"]:
            drift.append(dict(kind="structure-size", key=path, before=int(s["size"]), after=now["size"]))
        named = {c["name"]: c for c in now["fields"] if c.get("name")}
        previous = json.loads(s["fields"])
        def unnamed(fields):
            return [{k: c.get(k) for k in ("offset", "length", "type", "bit_offset", "bit_size")}
                    for c in fields if not c.get("name")]
        if unnamed(previous) != unnamed(now["fields"]):
            drift.append(dict(kind="unnamed-fields", key=path,
                              before=unnamed(previous), after=unnamed(now["fields"])))
        old_fields = {c.get("name") for c in previous}
        for field in sorted(named.keys() - old_fields):
            drift.append(dict(kind="added-field", key=path + "." + field, after=named[field]["offset"]))
        for c in previous:
            field = c.get("name")
            if not field:
                continue
            key = path + "." + field
            if field not in named:
                obsolete.add(field)
                drift.append(dict(kind="removed-field", key=key, before=c["offset"]))
                continue
            new = named[field]
            for prop in ("offset", "length", "bit_offset", "bit_size"):
                if c.get(prop) != new.get(prop):
                    drift.append(dict(kind="field-" + prop, key=key, before=c.get(prop), after=new.get(prop)))
            if c["type"] != new["type"]:
                kind = "array-type" if "[" in (c["type"] + new["type"]) else "field-type"
                drift.append(dict(kind=kind, key=key, before=c["type"], after=new["type"]))
    enums = {e["path"]: e["values"] for e in current["enums"]}
    for e in old["enums"]:
        if e["path"] not in enums:
            obsolete.add(e["path"].split("/")[-1])
        else:
            obsolete.update(set(json.loads(e["values"])) - set(enums[e["path"]]))
    return drift, obsolete


def downstream(old, inventory, analysis, drift):
    """Follow embedded records transitively. A pointer field ends layout propagation."""
    roots = {r["key"] if r["kind"].startswith(("structure-", "removed-structure", "unnamed-"))
             else r["key"].rsplit(".", 1)[0] for r in drift}
    aliases = {r["path"]: r for r in analysis["typedefs"]}
    if old.get("typedefs") is not None:
        for row in old["typedefs"]:
            alias = aliases.get(row["path"], {})
            if any(row[k] != str(alias.get(k, "")) for k in ("target", "size", "component_offset")):
                roots.add(row["path"])
    affected = set(roots)
    edges = set()
    def link(owner, field, target):
        base = re.sub(r"(?:\s*\*\d*|\[\d*\])+$", "", target)
        edges.add((base, owner, field, "*" in target[len(base):]))
    for s in inventory["structs"]:
        for field in s["fields"]:
            link(s["path"], field.get("name") or f"+{field['offset']}", field["type"])
    for alias in aliases.values():
        link(alias["path"], "typedef", alias["target"])
    while True:
        added = {owner for base, owner, _, pointer in edges if base in affected and not pointer}
        if added <= affected:
            break
        affected.update(added)
    # Pointer aliases still expose the changed type to their users.
    exposed = affected.copy()
    while True:
        added = {owner for base, owner, _, _ in edges if base in exposed and owner in aliases}
        if added <= exposed:
            break
        exposed.update(added)
    def references(text):
        return re.sub(r"(?:\s*\*\d*|\[\d*\])+$", "", text) in exposed
    before = {r["address"]: r for r in old["functions"]}
    conventions = {r["address"]: r["calling_convention"] for r in old.get("quality") or []}
    functions = {}
    for f in inventory["functions"]:
        va = f["address"]
        prior = before.pop(va, None)
        params = ", ".join(f"{p['type']} {p['name']}" for p in f["parameters"])
        reasons = []
        if prior is None:
            reasons.append("added")
        else:
            if prior["return"] != f["return_type"] or prior["params"] != params:
                reasons.append("prototype")
            if va in conventions and conventions[va] != f["calling_convention"]:
                reasons.append("calling-convention")
        if references(f["return_type"]) or any(references(p["type"]) for p in f["parameters"]):
            reasons.append("type-dependency")
        if reasons:
            functions[va] = reasons
    for va in before:
        functions[va] = ["removed"]
    for path in exposed & aliases.keys():
        for use in aliases[path].get("uses", []):
            reasons = functions.setdefault(use["va"], [])
            if "typedef-use" not in reasons:
                reasons.append("typedef-use")
    callers = []
    for call in analysis["calls"]:
        targets = set(call.get("call_references", []))
        if "target" in call:
            targets.add(call["target"])
        targets.update(t["target"] for t in call.get("reviewed_targets", []))
        for target in sorted(targets & functions.keys()):
            callers.append(dict(caller=call["caller"], site=call["va"], kind=call["kind"], target=target))
    return dict(changed_types=sorted(roots), functions=functions,
                callers=sorted(callers, key=lambda x: (x["site"], x["target"])),
                dependencies=[dict(type=t, owner=o, field=f, pointer=p)
                              for t, o, f, p in sorted(edges) if t in exposed],
                globals=sorted(g["address"] for g in inventory["globals"] if references(g["type"])))


def findings(validation, audit):
    result = {(r["kind"], r["key"], r["detail"]) for r in validation["findings"]}
    for r in audit["findings"]:
        if r["reason"] in {"decompiler-warning", "decompile-failed", "structure-access",
                           "array-access", "pointer-stride", "register-or-stack", "shared-stack-slot"}:
            result.add((r["reason"], r["va"], r.get("evidence") or ""))
    for r in audit["placeholder_fields"]:
        result.add(("placeholder-field", r["field"], f"{r['count']} sites; examples {r['examples']}"))
    return result


def repository_lines():
    files = git("ls-files", "-z", "--cached", "--others", "--exclude-standard",
                "--", "*.rs", "*.md", "*.py", "*.java", "*.sh", "*.toml",
                "progress/*.json", "progress/*.csv").split("\0")
    for path in sorted(set(files)):
        if not path or any(path == f"progress/{name}.csv" or path.startswith(f"progress/{name}-")
                           for name in PROGRAMS):
            continue  # Generated mirrors of the live metadata.
        source = REPO / path
        if source.is_symlink() or not source.is_file():
            continue
        with source.open(encoding="utf-8", errors="replace") as stream:
            for n, line in enumerate(stream, 1):
                yield {"kind": "repository", "key": f"{path}:{n}", "text": line}


def stale(names, records):
    if not names:
        return
    pattern = re.compile(r"(?<!\w)(?:" + "|".join(map(re.escape, sorted(names, key=lambda x: (-len(x), x)))) + r")(?!\w)")
    for row in records:
        seen = set()
        for match in pattern.finditer(row["text"]):
            if match[0] in seen:
                continue
            seen.add(match[0])
            yield dict(name=match[0], kind=row["kind"], key=row["key"],
                       excerpt=row["text"][max(0, match.start()-48):match.end()+48].strip())


def compare(name, source, output, revision, extra):
    def load(kind, dll=name):
        data = json.loads((source / f"{dll}-{kind}.json").read_text(encoding="utf-8"))
        if data["program"]["sha256"].lower() != PROGRAMS[dll]:
            raise ValueError(f"{dll}: mismatched {kind} SHA-256")
        return data

    old = baseline(name, revision)
    inventory = load("inventory")
    drift, names = changes(old, inventory)
    analysis = load("analysis")
    with VIRTUAL_CALLS.open(encoding="utf-8") as stream:
        annotate_virtual_calls(name, analysis["calls"], analysis["vtable_candidates"], csv.DictReader(stream))
    impact = downstream(old, inventory, analysis, drift)
    inferred = names.copy()
    names.update(extra)
    hits = []
    if names:
        for dll in PROGRAMS:
            search = names if dll == name else inferred
            if search:
                hits.extend(dict(hit, program=dll) for hit in stale(search, load("texts", dll)["annotations"]))
        hits.extend(stale(names, repository_lines()))
    current = findings(load("validation"), load("audit"))
    for va, reviews in evidence(name, {f["address"]: f for f in inventory["functions"]}).items():
        for key, text in reviews.items():
            if text is None:
                current.add(("stale-re-evidence", va, key))
    initial = old["annotations"] is None
    prior = current if initial else {(r["kind"], r["key"], r["detail"]) for r in old["annotations"]}
    def rows(items):
        return [dict(kind=k, key=a, detail=d) for k, a, d in sorted(items)]
    write_rows(output / f"{name}-annotations.csv", "kind key detail", rows(current))
    return dict(program=name, sha256=PROGRAMS[name], base=revision, initial_baseline=initial,
                totals=Counter(x[0] for x in current), new=rows(current-prior),
                resolved=rows(prior-current), layout=drift, old_names=sorted(names), stale=hits,
                downstream=impact)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("source", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("reports", type=Path)
    p.add_argument("--base", default=os.environ.get("PROGRESS_BASE_REF", "HEAD"))
    p.add_argument("--old", action="append", default=[])
    p.add_argument("--fail-on-new", action="store_true")
    args = p.parse_args()
    revision = git("rev-parse", "--verify", "--end-of-options", args.base + "^{commit}").strip()
    failed = False
    with tempfile.TemporaryDirectory(dir=args.output) as tmp:
        for name in PROGRAMS:
            report = compare(name, args.source, Path(tmp), revision, args.old)
            dest = args.reports / f"{name}-annotation-review.json"
            with tempfile.NamedTemporaryFile(mode="w", dir=args.reports, delete=False) as stream:
                json.dump(report, stream, indent=2, sort_keys=True)
                stream.write("\n")
            Path(stream.name).replace(dest)
            counts = {k: len(report[k]) for k in ("new", "resolved", "layout", "stale")}
            failed |= any(counts[k] for k in ("new", "layout", "stale"))
            counts["affected_functions"] = len(report["downstream"]["functions"])
            counts["call_sites"] = len(report["downstream"]["callers"])
            print(dest, "initial baseline" if report["initial_baseline"] else revision[:10], counts)
        for path in Path(tmp).iterdir():
            path.replace(args.output / path.name)
    if failed and args.fail_on_new:
        raise SystemExit(1)


if __name__ == "__main__":
    main()

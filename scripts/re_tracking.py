"""Classify function review candidates and record independent RE milestones."""
from collections import Counter, defaultdict
import csv
from pathlib import Path
import re
from ghidra_mcp import PROGRAMS

EVIDENCE = Path(__file__).resolve().parents[1] / "progress/re-evidence.csv"
MILESTONES = ("identified", "boundary_verified", "abi_verified", "parameters_typed",
              "return_verified", "locals_annotated", "behavior_understood", "runtime_verified")
COLUMNS = ("address name category thunk slot_reuse priority issues " +
           " ".join(MILESTONES) + " slot_evidence evidence")

# Restrict role inference to conventions seen in this project. A game callback
# registered with atexit can contain arbitrary game code.
SLOT = re.compile(
    r"\b(?:stack|argument|parameter)[ -]slots?\b[^.;\n]{0,32}\b(?:reus\w*|originally holding)\b"
    r"|\breus\w*\b[^.;\n]{0,25}\b(?:stack|argument|parameter)[ -]slots?\b"
    r"|&key_stack_slot\b", re.I)


def category(f):
    name = f["name"]
    for role in ("Catch", "Unwind"):
        if name.lower() == role.lower() + "@" + f["address"].lower():
            return role.lower()
    if re.fullmatch(r"Handle\w+Exception", name):
        return "exception-handler"
    if name.startswith("MSVCRT.DLL::"):
        return "crt-import"
    if name in {"CrtStackProbe", "MsvcStackProbeAlloca", "__chkstk", "_alloca_probe"}:
        return "stack-probe"
    if re.fullmatch(r"__(?:all|aull)(?:mul|div|rem|shr|shl|dvrm)", name):
        return "arithmetic-helper"
    if name == "CheckArrayUnwindException":
        return "crt-helper"
    if re.match(r"^(?:Crt|Msvc)(?:Array|ConstructArray|DestructArray|Dll|AtExit|RegisterOnExit)", name):
        return "crt-helper"
    if re.fullmatch(r"RegisterExitCallback_[0-9a-fA-F]{8}", name):
        return "exit-registration"
    return "thunk" if f.get("thunk") else "unclassified"


def priority(issues, role, slots):
    if (issues & {"decompile-failed", "incoming-flags", "mixed-ret", "fallthrough",
                  "comment-convention", "comment-arguments", "comment-return"} or
            {"no-references", "register-or-stack"} <= issues):
        return "high"
    if not issues and not slots:
        return "none"
    if role != "unclassified" and not slots and issues <= {
            "undefined-return", "generic-parameter", "register-or-stack", "decompiler-warning"}:
        return "context"
    return "review"


def evidence(name, functions, path=EVIDENCE):
    result = defaultdict(dict)
    with path.open(encoding="utf-8", newline="") as stream:
        for row in csv.DictReader(stream):
            if row["program"] not in PROGRAMS or None in row:
                raise ValueError(f"Invalid RE evidence row: {row}")
            if row["program"] != name:
                continue
            va, key = row["address"], row["milestone"]
            if key not in MILESTONES or key in result[va] or not (row["evidence"] or "").strip():
                raise ValueError(f"{name}:{va}: invalid or duplicate RE evidence for {key}")
            if va in functions and functions[va]["name"] == row["name"]:
                result[va][key] = row["evidence"]
            else:
                result[va][key] = None
    return result


def tracking(name, functions, audit, path=EVIDENCE):
    indexed = {f["address"]: f for f in functions}
    reviewed = evidence(name, indexed, path)
    shared = defaultdict(set)
    for r in audit["findings"]:
        if r["reason"] == "shared-stack-slot":
            shared[r["va"]].add(r["evidence"])
    for va, f in sorted(indexed.items()):
        role = category(f)
        notes = sorted({m.group() for field in ("comment", "entry_pre_comment")
                        for m in SLOT.finditer(f.get(field) or "")})
        slots = "documented" if notes else "candidate" if shared[va] else "unknown"
        checks = {k: "verified" if reviewed[va].get(k) else "unknown" for k in MILESTONES}
        if ("identified" not in reviewed[va] and role not in {"catch", "unwind"}
                and not re.fullmatch(r"(?:thunk_)*FUN_[0-9a-fA-F]+", f["name"].split("::")[-1])):
            checks["identified"] = "named"
        issues = set(filter(None, f["issues"].split("|")))
        yield dict(f, **checks, category=role, slot_reuse=slots,
                   slot_evidence=notes + sorted(shared[va]),
                   evidence={k: v for k, v in reviewed[va].items() if v},
                   priority=priority(issues, role, notes or shared[va]))


def summary(rows):
    return dict(functions=len(rows),
                categories=Counter(r["category"] for r in rows),
                priorities=Counter(r["priority"] for r in rows),
                slot_reuse=Counter(r["slot_reuse"] for r in rows),
                milestones={k: Counter(r[k] for r in rows) for k in MILESTONES})

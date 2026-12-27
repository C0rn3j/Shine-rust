#!/usr/bin/env python3
"""Scoped diff and merge helper for progress/*.csv exports.

Selects addresses, structs, and enums by stable key, computes transitive
dependent rows across the exported per-DLL CSV tables, previews scoped deltas,
and merges only selected rows into the target progress directory while
preserving unrelated working-tree changes. Detects concurrent edits against an
optional git base revision (default: HEAD).
"""

from __future__ import annotations

import argparse
import csv
import io
import json
import re
import subprocess
import sys
from dataclasses import dataclass, field
from pathlib import Path
from typing import Callable, Dict, Iterable, List, Optional, Sequence, Set, Tuple


HEX_ADDR_RE = re.compile(r"\b(?:0x)?([0-9a-fA-F]{8})\b")

# Stable primary keys for each per-DLL CSV suffix.
TABLE_SPECS: Dict[str, Tuple[str, ...]] = {
    "": ("address",),
    "-structs": ("path",),
    "-enums": ("path",),
    "-globals": ("address",),
    "-annotations": ("kind", "key", "detail"),
    "-vtables": ("table", "offset"),
    "-callbacks": ("va", "source", "table", "offset", "target"),
    "-classes": ("va", "type"),
    "-typedefs": ("path",),
    "-function-quality": ("address",),
    "-re": ("address",),
}


def norm_addr(value: str) -> str:
    text = (value or "").strip().lower()
    if text.startswith("0x"):
        text = text[2:]
    return text.zfill(8) if text and all(c in "0123456789abcdef" for c in text) else text


def norm_type_path(value: str) -> str:
    text = (value or "").strip()
    if not text:
        return ""
    if not text.startswith("/"):
        text = f"/ghidra-mcp/{text}"
    return text


def row_key(suffix: str, row: Dict[str, str]) -> Tuple[str, ...]:
    cols = TABLE_SPECS[suffix]
    parts: List[str] = []
    for col in cols:
        val = row.get(col, "")
        if col in ("address", "va", "table", "target"):
            val = norm_addr(val)
        elif col == "path":
            val = val.strip()
        parts.append(val)
    return tuple(parts)


def read_csv_rows(path: Path) -> Tuple[List[str], List[Dict[str, str]]]:
    if not path.exists():
        return [], []
    with path.open("r", encoding="utf-8", newline="") as handle:
        reader = csv.DictReader(handle)
        return list(reader.fieldnames or []), list(reader)


def parse_csv_text(text: str) -> Tuple[List[str], List[Dict[str, str]]]:
    if not text:
        return [], []
    reader = csv.DictReader(io.StringIO(text))
    return list(reader.fieldnames or []), list(reader)


def write_csv_rows(path: Path, fieldnames: Sequence[str], rows: Sequence[Dict[str, str]]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", encoding="utf-8", newline="") as handle:
        writer = csv.DictWriter(handle, fieldnames=fieldnames, lineterminator="\n")
        writer.writeheader()
        for row in rows:
            writer.writerow({col: row.get(col, "") for col in fieldnames})


def index_rows(suffix: str, rows: Sequence[Dict[str, str]]) -> Dict[Tuple[str, ...], Dict[str, str]]:
    return {row_key(suffix, row): row for row in rows}


def git_show_csv(repo_root: Path, rev: str, rel_path: str) -> Optional[Dict[Tuple[str, ...], Dict[str, str]]]:
    try:
        proc = subprocess.run(
            ["git", "-C", str(repo_root), "show", f"{rev}:{rel_path}"],
            check=False,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
    except OSError:
        return None
    if proc.returncode != 0:
        return None
    return proc.stdout  # type: ignore[return-value]


def load_git_base_index(
    repo_root: Path, target_dir: Path, dll: str, suffix: str, rev: str
) -> Optional[Dict[Tuple[str, ...], Dict[str, str]]]:
    csv_path = (target_dir / f"{dll}{suffix}.csv").resolve()
    try:
        rel = csv_path.relative_to(repo_root.resolve()).as_posix()
    except ValueError:
        return None
    text = git_show_csv(repo_root, rev, rel)
    if text is None:
        return None
    _, rows = parse_csv_text(text)
    return index_rows(suffix, rows)


def _extract_type_tokens(text: str) -> Set[str]:
    found: Set[str] = set()
    for match in re.finditer(r"(/ghidra-mcp/[A-Za-z0-9_]+)", text or ""):
        found.add(match.group(1))
    return found


def _extract_addrs(text: str) -> Set[str]:
    return {m.group(1).lower() for m in HEX_ADDR_RE.finditer(text or "")}


def _short_type_name(path: str) -> str:
    return path.rsplit("/", 1)[-1]


def _annotation_matches_selection(
    row: Dict[str, str], addrs: Set[str], type_paths: Set[str]
) -> bool:
    key = row.get("key", "")
    detail = row.get("detail", "")
    if norm_addr(key) in addrs:
        return True
    if _extract_addrs(key) & addrs:
        return True
    for tp in type_paths:
        if tp in key or tp in detail:
            return True
    return False


@dataclass
class Selection:
    addresses: Set[str] = field(default_factory=set)
    structs: Set[str] = field(default_factory=set)
    enums: Set[str] = field(default_factory=set)
    globals_: Set[str] = field(default_factory=set)
    tables: Set[str] = field(default_factory=set)
    typedefs: Set[str] = field(default_factory=set)
    class_vas: Set[str] = field(default_factory=set)


@dataclass
class TableDelta:
    suffix: str
    filename: str
    fieldnames: List[str]
    added: List[Tuple[Tuple[str, ...], Dict[str, str]]] = field(default_factory=list)
    modified: List[Tuple[Tuple[str, ...], Dict[str, str], Dict[str, str]]] = field(default_factory=list)
    removed: List[Tuple[Tuple[str, ...], Dict[str, str]]] = field(default_factory=list)
    conflicts: List[Tuple[str, Tuple[str, ...]]] = field(default_factory=list)
    out_of_scope_changes: int = 0

    @property
    def has_changes(self) -> bool:
        return bool(self.added or self.modified or self.removed)


def compute_closure(
    dll: str,
    fresh_dir: Path,
    target_dir: Path,
    seed_addrs: Iterable[str],
    seed_structs: Iterable[str],
    seed_enums: Iterable[str],
    include_dependents: bool = True,
) -> Selection:
    sel = Selection(
        addresses={norm_addr(a) for a in seed_addrs if a.strip()},
        structs={norm_type_path(s) for s in seed_structs if s.strip()},
        enums={norm_type_path(e) for e in seed_enums if e.strip()},
    )
    sel.globals_.update(sel.addresses)

    if not include_dependents:
        return sel

    # Merge rows from both fresh and target so removed/renamed references are caught.
    def merged_rows(suffix: str) -> List[Dict[str, str]]:
        seen: Dict[Tuple[str, ...], Dict[str, str]] = {}
        for directory in (target_dir, fresh_dir):
            _, rows = read_csv_rows(directory / f"{dll}{suffix}.csv")
            for row in rows:
                seen[row_key(suffix, row)] = row
        return list(seen.values())

    structs_rows = merged_rows("-structs")
    funcs_rows = merged_rows("")
    globals_rows = merged_rows("-globals")
    vtables_rows = merged_rows("-vtables")
    callbacks_rows = merged_rows("-callbacks")
    typedefs_rows = merged_rows("-typedefs")
    classes_rows = merged_rows("-classes")

    # Pre-index struct dependencies: type_path -> set of structs referencing it.
    struct_users: Dict[str, Set[str]] = {}
    for srow in structs_rows:
        sp = srow.get("path", "").strip()
        if not sp:
            continue
        for token in _extract_type_tokens(srow.get("fields", "")):
            struct_users.setdefault(token, set()).add(sp)

    # Fixed-point expansion for structs/enums -> dependent structs, typedefs, globals, functions, vtables, callbacks.
    changed = True
    while changed:
        changed = False
        all_types = sel.structs | sel.enums

        for tp in list(all_types):
            for user in struct_users.get(tp, ()):
                if user not in sel.structs:
                    sel.structs.add(user)
                    changed = True

        for trow in typedefs_rows:
            tp = trow.get("path", "").strip()
            pointee = trow.get("pointee", "").strip()
            target = trow.get("target", "").strip()
            if (pointee in all_types or target in all_types) and tp not in sel.typedefs:
                sel.typedefs.add(tp)
                changed = True

        for grow in globals_rows:
            ga = norm_addr(grow.get("address", ""))
            gtypes = _extract_type_tokens(grow.get("type", ""))
            if (gtypes & all_types) and ga not in sel.globals_:
                sel.globals_.add(ga)
                sel.addresses.add(ga)
                changed = True

        for frow in funcs_rows:
            fa = norm_addr(frow.get("address", ""))
            ftypes = _extract_type_tokens(frow.get("return", "")) | _extract_type_tokens(frow.get("params", ""))
            if (ftypes & all_types) and fa not in sel.addresses:
                sel.addresses.add(fa)
                changed = True

        for vrow in vtables_rows:
            taddr = norm_addr(vrow.get("table", ""))
            target = norm_addr(vrow.get("target", ""))
            vsig_types = _extract_type_tokens(vrow.get("signature", ""))
            if (target in sel.addresses or (vsig_types & all_types)) and taddr not in sel.tables:
                sel.tables.add(taddr)
                changed = True
            if (taddr in sel.tables or (vsig_types & all_types)) and target and target not in sel.addresses:
                pass  # Keep vtable slots scoped without exploding to every shared stub target.

        for cbrow in callbacks_rows:
            va = norm_addr(cbrow.get("va", ""))
            target = norm_addr(cbrow.get("target", ""))
            table = norm_addr(cbrow.get("table", ""))
            if (va in sel.addresses or target in sel.addresses or table in sel.tables):
                if va:
                    sel.globals_.add(va)

        for crow in classes_rows:
            va = norm_addr(crow.get("va", ""))
            cname = crow.get("name", "").strip()
            short_names = {_short_type_name(t).lower() for t in sel.structs}
            if (va in sel.addresses or (cname and cname.replace("_", "").lower() in {n.replace("_", "") for n in short_names})):
                if va not in sel.class_vas:
                    sel.class_vas.add(va)
                    changed = True

    return sel


def _row_in_scope(suffix: str, row: Dict[str, str], sel: Selection) -> bool:
    if suffix in ("", "-function-quality", "-re"):
        return norm_addr(row.get("address", "")) in sel.addresses
    if suffix == "-structs":
        return row.get("path", "").strip() in sel.structs
    if suffix == "-enums":
        return row.get("path", "").strip() in sel.enums
    if suffix == "-globals":
        return norm_addr(row.get("address", "")) in sel.globals_
    if suffix == "-typedefs":
        return row.get("path", "").strip() in sel.typedefs
    if suffix == "-vtables":
        return (
            norm_addr(row.get("table", "")) in sel.tables
            or norm_addr(row.get("target", "")) in sel.addresses
        )
    if suffix == "-callbacks":
        return (
            norm_addr(row.get("va", "")) in sel.addresses
            or norm_addr(row.get("target", "")) in sel.addresses
            or norm_addr(row.get("table", "")) in sel.tables
        )
    if suffix == "-classes":
        return norm_addr(row.get("va", "")) in sel.class_vas
    if suffix == "-annotations":
        return _annotation_matches_selection(row, sel.addresses | sel.globals_, sel.structs | sel.enums | sel.typedefs)
    return False


def diff_tables(
    dll: str,
    fresh_dir: Path,
    target_dir: Path,
    sel: Selection,
    repo_root: Optional[Path] = None,
    base_rev: Optional[str] = "HEAD",
) -> List[TableDelta]:
    deltas: List[TableDelta] = []
    for suffix in TABLE_SPECS:
        filename = f"{dll}{suffix}.csv"
        fresh_fields, fresh_rows = read_csv_rows(fresh_dir / filename)
        target_fields, target_rows = read_csv_rows(target_dir / filename)
        if not fresh_fields and not target_fields:
            continue
        fieldnames = fresh_fields or target_fields
        fresh_map = index_rows(suffix, fresh_rows)
        target_map = index_rows(suffix, target_rows)
        base_map = (
            load_git_base_index(repo_root, target_dir, dll, suffix, base_rev)
            if (repo_root is not None and base_rev)
            else None
        )

        delta = TableDelta(suffix=suffix, filename=filename, fieldnames=fieldnames)
        all_keys = sorted(set(fresh_map) | set(target_map))
        for key in all_keys:
            f_row = fresh_map.get(key)
            t_row = target_map.get(key)
            if f_row == t_row:
                continue
            in_scope = (f_row is not None and _row_in_scope(suffix, f_row, sel)) or (
                t_row is not None and _row_in_scope(suffix, t_row, sel)
            )
            if not in_scope:
                delta.out_of_scope_changes += 1
                continue

            if base_map is not None:
                b_row = base_map.get(key)
                if t_row != b_row and f_row != t_row:
                    delta.conflicts.append(("concurrent-target-edit", key))

            if t_row is None and f_row is not None:
                delta.added.append((key, f_row))
            elif f_row is None and t_row is not None:
                delta.removed.append((key, t_row))
            elif f_row is not None and t_row is not None:
                delta.modified.append((key, t_row, f_row))
        deltas.append(delta)
    return deltas


def _sort_key_for_row(suffix: str, row: Dict[str, str]) -> Tuple[str, ...]:
    return row_key(suffix, row)


def apply_deltas(
    dll: str,
    target_dir: Path,
    deltas: Sequence[TableDelta],
    force: bool = False,
) -> List[str]:
    conflicts = [(d.filename, kind, key) for d in deltas for kind, key in d.conflicts]
    if conflicts and not force:
        details = "; ".join(f"{fn}:{kind}:{key}" for fn, kind, key in conflicts[:10])
        raise RuntimeError(
            f"Refusing to apply scoped diff due to {len(conflicts)} concurrent edit(s): {details}"
        )

    written: List[str] = []
    for delta in deltas:
        if not delta.has_changes:
            continue
        target_path = target_dir / delta.filename
        _, existing_rows = read_csv_rows(target_path)
        existing_map = index_rows(delta.suffix, existing_rows)

        for key, _ in delta.removed:
            existing_map.pop(key, None)
        for key, _, f_row in delta.modified:
            existing_map[key] = f_row
        for key, f_row in delta.added:
            existing_map[key] = f_row

        # Preserve original row order where possible, appending newly added rows sorted.
        merged: List[Dict[str, str]] = []
        emitted: Set[Tuple[str, ...]] = set()
        for row in existing_rows:
            k = row_key(delta.suffix, row)
            if k in existing_map and k not in emitted:
                merged.append(existing_map[k])
                emitted.add(k)
        for k in sorted(set(existing_map) - emitted):
            merged.append(existing_map[k])

        write_csv_rows(target_path, delta.fieldnames, merged)
        written.append(delta.filename)
    return written


def _changed_fields(before: Dict[str, str], after: Dict[str, str]) -> List[str]:
    return [k for k in sorted(set(before) | set(after)) if before.get(k, "") != after.get(k, "")]


def format_report(dll: str, sel: Selection, deltas: Sequence[TableDelta]) -> str:
    lines = [
        f"Scoped export diff for {dll}:",
        (
            f"  selected: addresses={len(sel.addresses)} structs={len(sel.structs)} "
            f"enums={len(sel.enums)} globals={len(sel.globals_)} "
            f"vtables={len(sel.tables)} typedefs={len(sel.typedefs)} classes={len(sel.class_vas)}"
        ),
    ]
    for delta in deltas:
        if not delta.has_changes and not delta.out_of_scope_changes and not delta.conflicts:
            continue
        lines.append(
            f"  {delta.filename}: +{len(delta.added)} ~{len(delta.modified)} -{len(delta.removed)}"
            f" (out-of-scope={delta.out_of_scope_changes}, conflicts={len(delta.conflicts)})"
        )
        for key, _ in delta.added[:10]:
            lines.append(f"    + {key}")
        for key, before, after in delta.modified[:10]:
            lines.append(f"    ~ {key} fields={_changed_fields(before, after)}")
        for key, _ in delta.removed[:10]:
            lines.append(f"    - {key}")
        for kind, key in delta.conflicts[:10]:
            lines.append(f"    ! {kind}: {key}")
    return "\n".join(lines)


def build_json_report(dll: str, sel: Selection, deltas: Sequence[TableDelta]) -> Dict[str, object]:
    return {
        "dll": dll,
        "selection": {
            "addresses": sorted(sel.addresses),
            "structs": sorted(sel.structs),
            "enums": sorted(sel.enums),
            "globals": sorted(sel.globals_),
            "vtables": sorted(sel.tables),
            "typedefs": sorted(sel.typedefs),
            "classes": sorted(sel.class_vas),
        },
        "tables": [
            {
                "filename": d.filename,
                "added": [list(k) for k, _ in d.added],
                "modified": [
                    {"key": list(k), "fields": _changed_fields(b, a)}
                    for k, b, a in d.modified
                ],
                "removed": [list(k) for k, _ in d.removed],
                "out_of_scope_changes": d.out_of_scope_changes,
                "conflicts": [{"kind": kind, "key": list(k)} for kind, k in d.conflicts],
            }
            for d in deltas
            if d.has_changes or d.out_of_scope_changes or d.conflicts
        ],
    }


def main(argv: Optional[Sequence[str]] = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dll", required=True, choices=["ShineEng", "RendOGL", "ShineMap_v50", "ShineMap_v51", "ShineRadiant"])
    parser.add_argument("--fresh-dir", required=True, type=Path, help="Directory holding freshly exported CSVs.")
    parser.add_argument("--target-dir", default=Path("progress"), type=Path, help="Target progress directory (default: progress).")
    parser.add_argument("--address", nargs="*", default=[], help="Function or global VAs to select (with or without 0x).")
    parser.add_argument("--struct", nargs="*", default=[], help="Struct paths or names under /ghidra-mcp/.")
    parser.add_argument("--enum", nargs="*", default=[], help="Enum paths or names under /ghidra-mcp/.")
    parser.add_argument("--no-dependents", action="store_true", help="Do not expand transitive dependent rows.")
    parser.add_argument("--base", default="HEAD", help="Git revision for concurrent-edit detection (empty to disable).")
    parser.add_argument("--repo-root", default=Path("."), type=Path, help="Git repository root.")
    parser.add_argument("--preview", action="store_true", help="Preview scoped diff without modifying target CSVs.")
    parser.add_argument("--apply", action="store_true", help="Merge only selected/dependent rows into target CSVs.")
    parser.add_argument("--force", action="store_true", help="Allow applying despite concurrent edits to selected keys.")
    parser.add_argument("--json", action="store_true", help="Emit machine-readable JSON summary.")
    args = parser.parse_args(argv)

    if not args.address and not args.struct and not args.enum:
        parser.error("Provide at least one selector: --address, --struct, or --enum.")
    if args.apply and args.preview:
        parser.error("Pass either --preview or --apply, not both.")

    base_rev = args.base.strip() or None
    sel = compute_closure(
        args.dll,
        args.fresh_dir,
        args.target_dir,
        args.address,
        args.struct,
        args.enum,
        include_dependents=not args.no_dependents,
    )
    deltas = diff_tables(
        args.dll,
        args.fresh_dir,
        args.target_dir,
        sel,
        repo_root=args.repo_root if base_rev else None,
        base_rev=base_rev,
    )

    if args.apply:
        written = apply_deltas(args.dll, args.target_dir, deltas, force=args.force)
        if args.json:
            payload = build_json_report(args.dll, sel, deltas)
            payload["written"] = written
            print(json.dumps(payload, indent=2))
        else:
            print(format_report(args.dll, sel, deltas))
            print(f"Applied scoped updates to: {', '.join(written) if written else '(no changes)'}")
    else:
        if args.json:
            print(json.dumps(build_json_report(args.dll, sel, deltas), indent=2))
        else:
            print(format_report(args.dll, sel, deltas))
    return 0


if __name__ == "__main__":
    sys.exit(main())

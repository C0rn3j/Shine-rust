#!/usr/bin/env python3
"""Join a Ghidra inventory to the independently maintained progress manifest."""
import argparse
from collections import Counter
import csv
import hashlib
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
IMPLEMENTATION = {"candidate", "guard_only", "intentional_bypass", "fully_implemented"}
VERIFICATION = {"unverified", "oracle_sampled", "guard_tested", "installation_tested"}
DEPLOYMENT = {"test_only", "native_scaffold", "partial_call_sites", "vtable_slots", "in_function_guard", "fully_replaced"}
MANIFESTS = (ROOT / "progress/shineeng.json", ROOT / "progress/opengl.json",
             ROOT / "progress/d3d8.json", ROOT / "progress/shinemap_v50.json",
             ROOT / "progress/shinemap_v51.json", ROOT / "progress/shineradiant.json")


def fail(message):
    raise ValueError(message)


def load(path):
    with path.open(encoding="utf-8") as file:
        return json.load(file)


def select_manifest(inventory, paths=MANIFESTS):
    """Select by binary identity, never by a potentially ambiguous filename."""
    digest = inventory["program"]["sha256"].lower()
    matches = [path for path in paths if load(path)["sha256"].lower() == digest]
    if len(matches) != 1:
        fail(f"expected exactly one manifest for inventory SHA-256 {digest}, found {len(matches)}")
    return matches[0]


def check_ref(ref):
    path, separator, symbol = ref.partition("::")
    file = (ROOT / path).resolve()
    if not file.is_relative_to(ROOT) or not file.is_file():
        fail(f"missing or invalid evidence/source path: {ref}")
    if separator:
        parts = symbol.split("::")
        if not all(re.fullmatch(r"[A-Za-z_][A-Za-z_0-9]*", part) for part in parts):
            fail(f"invalid symbol reference: {ref}")
        text = file.read_text(encoding="utf-8")
        for owner in parts[:-1]:
            if not re.search(r"\b(?:struct|enum|trait|type|class)\s+" + re.escape(owner) + r"\b", text):
                fail(f"symbol not found in source: {ref}")
        if not re.search(r"\b(?:fn|def|const|static|struct|enum|trait|type|class)\s+" + re.escape(parts[-1]) + r"\b", text):
            fail(f"symbol not found in source: {ref}")


def generate(inventory, manifest, dll):
    if inventory.get("schema") != 1 or manifest.get("schema") != 1:
        fail("unsupported schema")
    program = inventory["program"]
    expected = manifest["sha256"].lower()
    if program["sha256"].lower() != expected:
        fail("inventory and manifest DLL hashes differ")
    if dll and hashlib.sha256(dll.read_bytes()).hexdigest() != expected:
        fail("DLL file hash does not match manifest")
    entries = manifest["functions"]
    normalized = {}
    for rva, entry in entries.items():
        key = int(rva, 16)
        if key in normalized or key < 0:
            fail(f"duplicate or invalid RVA: {rva}")
        normalized[key] = entry
        for field, values in (("implementation", IMPLEMENTATION),
                              ("verification", VERIFICATION), ("deployment", DEPLOYMENT)):
            if entry.get(field) not in values:
                fail(f"{rva}: invalid {field}")
        if not entry.get("rust") or not entry.get("evidence"):
            fail(f"{rva}: rust and evidence references are required")
        for ref in entry["rust"] + entry["evidence"]:
            check_ref(ref)
        for site in entry.get("call_sites", []):
            if int(site, 16) < 0:
                fail(f"{rva}: invalid call site")
        if entry["deployment"] == "partial_call_sites" and not entry.get("call_sites"):
            fail(f"{rva}: partial call-site deployment requires call_sites")
        if entry["deployment"] == "vtable_slots":
            slots = entry.get("vtable_slots")
            if not isinstance(slots, list) or not slots:
                fail(f"{rva}: vtable deployment requires vtable_slots")
            for slot in slots:
                if not isinstance(slot, str) or not re.fullmatch(r"0x[0-9a-f]+", slot):
                    fail(f"{rva}: invalid vtable slot RVA")
        if entry["deployment"] == "fully_replaced" and entry["implementation"] != "fully_implemented":
            fail(f"{rva}: fully replaced requires fully implemented")

    seen = set()
    rows = []
    for function in inventory["functions"]:
        rva = function.get("rva")
        key = int(rva, 16) if rva is not None else None
        entry = normalized.get(key)
        if key is not None:
            if key in seen:
                fail(f"duplicate inventory RVA: {rva}")
            seen.add(key)
        rows.append({**function, "progress": entry or {
            "implementation": "unknown", "verification": "unknown", "deployment": "unknown"}})
    missing = normalized.keys() - seen
    if missing:
        fail("manifest RVAs missing from Ghidra inventory: " +
             ", ".join(hex(item) for item in sorted(missing)))
    structs = manifest.get("structs", {})
    struct_paths = {s["path"] for s in inventory["structs"]}
    if structs.keys() - struct_paths:
        fail("manifest struct paths missing from inventory: " + ", ".join(structs.keys() - struct_paths))
    for path, entry in structs.items():
        for ref in entry.get("rust", []) + entry.get("evidence", []):
            check_ref(ref)
    struct_rows = [{**s, "progress": structs.get(s["path"], {"status": "unknown"})}
                   for s in inventory["structs"]]
    return {"schema": 1, "program": program, "functions": rows, "structs": struct_rows,
            "enums": inventory.get("enums", []), "globals": inventory.get("globals", [])}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("inventory", type=Path, help="JSON exported from Ghidra")
    parser.add_argument("--manifest", type=Path, help="override hash-based manifest selection")
    parser.add_argument("--dll", type=Path, help="also verify actual binary SHA-256")
    parser.add_argument("--json", type=Path, help="write joined full inventory as JSON")
    parser.add_argument("--csv", type=Path, help="write function summary as CSV")
    parser.add_argument("--structs-csv", type=Path, help="write struct inventory as CSV")
    parser.add_argument("--enums-csv", type=Path, help="write enum inventory as CSV")
    parser.add_argument("--globals-csv", type=Path, help="write globals inventory as CSV")
    args = parser.parse_args()
    try:
        inventory = load(args.inventory)
        manifest_path = args.manifest or select_manifest(inventory)
        result = generate(inventory, load(manifest_path), args.dll)
        if args.json:
            with args.json.open("w", encoding="utf-8") as file:
                json.dump(result, file, indent=2, ensure_ascii=False)
                file.write("\n")
        if args.csv:
            with args.csv.open("w", encoding="utf-8", newline="") as file:
                writer = csv.DictWriter(file, lineterminator="\n", fieldnames=[
                    "address", "rva", "name", "return", "params", "comment",
                    "implementation", "verification", "deployment",
                    "rust", "call_sites", "switch"
                ])
                writer.writeheader()
                for row in result["functions"]:
                    p = row["progress"]
                    writer.writerow({
                        "address": row["address"],
                        "rva": row["rva"],
                        "name": row["name"],
                        "return": row.get("return_type", ""),
                        "params": ", ".join(
                            f"{param['type']} {param['name']}"
                            for param in row.get("parameters", [])
                        ),
                        "comment": "\n\n".join(dict.fromkeys(
                            text for text in (row.get("comment"), row.get("entry_pre_comment"))
                            if text
                        )).replace("\\", "\\\\").replace("\r", "\\r").replace("\n", "\\n"),
                        **{k: p.get(k, "") for k in (
                            "implementation", "verification", "deployment", "switch"
                        )},
                        "rust": "; ".join(p.get("rust", [])),
                        "call_sites": "; ".join(p.get("call_sites", []))
                    })
        if args.structs_csv:
            with args.structs_csv.open("w", encoding="utf-8", newline="") as file:
                writer = csv.DictWriter(file, lineterminator="\n", fieldnames=["path", "size", "alignment", "packed",
                    "description", "fields", "status", "rust", "evidence", "notes"])
                writer.writeheader()
                for row in sorted(result["structs"], key=lambda item: item["path"]):
                    p = row["progress"]
                    writer.writerow({**{k: row.get(k, "") for k in
                                        ("path", "size", "alignment", "packed", "description")},
                        "fields": json.dumps(row.get("fields", []), ensure_ascii=False),
                        "status": p.get("status", "unknown"), "rust": "; ".join(p.get("rust", [])),
                        "evidence": "; ".join(p.get("evidence", [])), "notes": p.get("notes", "")})
        if args.enums_csv:
            with args.enums_csv.open("w", encoding="utf-8", newline="") as file:
                writer = csv.DictWriter(file, lineterminator="\n", fieldnames=[
                    "path", "size", "description", "values"
                ])
                writer.writeheader()
                for row in sorted(result.get("enums", []), key=lambda item: item["path"]):
                    writer.writerow({
                        "path": row.get("path", ""),
                        "size": row.get("size", ""),
                        "description": row.get("description", "") or "",
                        "values": json.dumps(row.get("values", {}), ensure_ascii=False),
                    })
        if args.globals_csv:
            with args.globals_csv.open("w", encoding="utf-8", newline="") as file:
                writer = csv.DictWriter(file, lineterminator="\n", fieldnames=[
                    "address", "rva", "name", "type", "size", "xref_count", "comment"
                ])
                writer.writeheader()
                for row in sorted(result.get("globals", []), key=lambda item: item["address"]):
                    comment = (row.get("comment") or "").replace("\\", "\\\\").replace("\r", "\\r").replace("\n", "\\n")
                    writer.writerow({
                        "address": row.get("address", ""),
                        "rva": row.get("rva", ""),
                        "name": row.get("name", ""),
                        "type": row.get("type", ""),
                        "size": row.get("size", ""),
                        "xref_count": row.get("xref_count", 0),
                        "comment": comment,
                    })
        print(f"Program: {result['program']['name']} SHA-256 {result['program']['sha256']}")
        print(f"Functions: {len(result['functions'])}; structs: {len(result['structs'])}; enums: {len(result.get('enums', []))}")
        for axis in ("implementation", "verification", "deployment"):
            counts = Counter(f["progress"][axis] for f in result["functions"])
            print(f"{axis}: " + ", ".join(f"{key}={value}" for key, value in sorted(counts.items())))
        print("Unmapped means unknown, not proven unimplemented. Counts include Ghidra thunks and library code.")
    except (ValueError, KeyError, OSError, TypeError) as error:
        print(f"progress report: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

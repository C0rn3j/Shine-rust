#!/usr/bin/env python3
"""Offline inspector for Shine Data/BotMaps/<map>_rmp.map waypoint graphs.

Supports BFS shortest path vs. OG SearchWaypointPathRecursive (0x100d1f10) DFS comparison,
nearest-refpoint reachability diagnostics, component analysis, and an all-maps island audit.
"""

from __future__ import annotations

import argparse
import math
import re
import sys
from collections import deque
from pathlib import Path
from typing import Dict, List, Optional, Set, Tuple


REPO_ROOT = Path(__file__).resolve().parent.parent
DEFAULT_DATA_DIR = REPO_ROOT.parent / "NMG" / "HTT" / "Data"
KV_RE = re.compile(r'"([^"]+)"\s+"([^"]*)"')


def find_botmaps_dir(data_dir: Path) -> Path:
    for entry in data_dir.iterdir():
        if entry.is_dir() and entry.name.lower() == "botmaps":
            return entry
    return data_dir / "BotMaps"


def find_rmp_file(botmaps_dir: Path, map_name: str) -> Optional[Path]:
    want = f"{map_name.lower()}_rmp.map"
    for p in botmaps_dir.iterdir():
        if p.is_file() and p.name.lower() == want:
            return p
    return None


def parse_rmp(path: Path) -> Tuple[List[Dict], Dict[int, int]]:
    text = path.read_text(encoding="utf-8", errors="replace")
    nodes: List[Dict] = []
    id_to_idx: Dict[int, int] = {}
    cur: Optional[Dict[str, str]] = None
    for line in text.splitlines():
        s = line.strip()
        if s == "{":
            cur = {}
        elif s == "}":
            if cur and cur.get("classname") == "refpoint" and "num" in cur and "origin" in cur:
                oid = int(cur["num"])
                origin = tuple(float(x) for x in cur["origin"].split()[:3])
                cnt = int(cur.get("nofneis", "0"))
                raw_neis = [int(x) for x in cur.get("referenceneis", "").split()[:cnt]]
                idx = len(nodes)
                id_to_idx[oid] = idx
                nodes.append(
                    {
                        "idx": idx,
                        "id": oid,
                        "origin": origin,
                        "raw_neis": raw_neis,
                        "neis": [],
                        "has_breakaway": int(cur.get("hasabreakaway", "0")) != 0,
                        "poitype": int(cur.get("poitype", "0")),
                        "extra": {
                            k: v
                            for k, v in cur.items()
                            if any(tag in k.lower() for tag in ("mgm", "move", "tele", "jump", "ground"))
                        },
                    }
                )
            cur = None
        elif cur is not None and s.startswith('"'):
            m = KV_RE.match(s)
            if m:
                cur[m.group(1)] = m.group(2)

    for n in nodes:
        n["neis"] = [id_to_idx[x] for x in n["raw_neis"] if x in id_to_idx]
    return nodes, id_to_idx


def d3(a: Tuple[float, float, float], b: Tuple[float, float, float]) -> float:
    return math.sqrt((a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2 + (a[2] - b[2]) ** 2)


def resolve_node(spec: str, nodes: List[Dict], id_to_idx: Dict[int, int]) -> Tuple[int, Optional[Tuple[float, float, float]]]:
    if spec.startswith("#"):
        oid = int(spec[1:])
        if oid not in id_to_idx:
            raise ValueError(f"Refpoint #{oid} not found")
        idx = id_to_idx[oid]
        return idx, nodes[idx]["origin"]
    parts = [float(x) for x in spec.split(",")]
    if len(parts) != 3:
        raise ValueError(f"Expected x,y,z or #id, got {spec!r}")
    pt = (parts[0], parts[1], parts[2])
    idx = min(range(len(nodes)), key=lambda i: d3(nodes[i]["origin"], pt))
    return idx, pt


def bfs_path(nodes: List[Dict], start: int, goal: int) -> List[int]:
    q = deque([start])
    prev: Dict[int, Optional[int]] = {start: None}
    while q:
        u = q.popleft()
        if u == goal:
            break
        for v in nodes[u]["neis"]:
            if v not in prev:
                prev[v] = u
                q.append(v)
    if goal not in prev:
        return []
    path: List[int] = []
    x: Optional[int] = goal
    while x is not None:
        path.append(x)
        x = prev[x]
    path.reverse()
    return path


def reverse_bfs_dists(nodes: List[Dict], goal: int) -> Dict[int, int]:
    rev: List[List[int]] = [[] for _ in nodes]
    for u, n in enumerate(nodes):
        for v in n["neis"]:
            rev[v].append(u)
    dists: Dict[int, int] = {goal: 0}
    q = deque([goal])
    while q:
        u = q.popleft()
        for v in rev[u]:
            if v not in dists:
                dists[v] = dists[u] + 1
                q.append(v)
    return dists


def og_dfs_path(
    nodes: List[Dict],
    start: int,
    goal: int,
    reverse_neis: bool = False,
    allow_lateral: bool = False,
    max_depth: int = 0x40,
    max_expansions: int = 0x2001,
) -> Tuple[List[int], int]:
    hops: Dict[int, int] = {start: 0}
    pred: Dict[int, Optional[int]] = {start: None}
    exp = [0]
    best_h = [max_depth + 1]
    best_p: List[List[int]] = [[]]

    def dfs(curr: int, depth: int, lateral_used: int) -> None:
        if depth >= max_depth or exp[0] >= max_expansions:
            return
        exp[0] += 1
        if curr == goal:
            if hops[curr] < best_h[0]:
                best_h[0] = hops[curr]
                p: List[int] = []
                u: Optional[int] = curr
                seen_guard: Set[int] = set()
                while u is not None and u not in seen_guard and len(p) <= max_depth:
                    seen_guard.add(u)
                    p.append(u)
                    u = pred.get(u)
                p.reverse()
                best_p[0] = p
            return
        if hops[curr] >= max_depth:
            return
        neis = list(reversed(nodes[curr]["neis"])) if reverse_neis else nodes[curr]["neis"]
        for nxt in neis:
            nh = hops[curr] + 1
            if nxt not in hops or nh < hops[nxt]:
                hops[nxt] = nh
                pred[nxt] = curr
                dfs(nxt, depth + 1, 0)
            elif (
                allow_lateral
                and lateral_used < 1
                and hops[nxt] == hops[curr]
                and pred.get(curr) is not None
                and nxt != pred[curr]
                and nxt != pred.get(pred[curr])
            ):
                pred[nxt] = curr
                dfs(nxt, depth + 1, lateral_used + 1)

    dfs(start, 0, 0)
    return best_p[0], exp[0]


def weakly_connected_components(nodes: List[Dict]) -> List[List[int]]:
    adj: List[Set[int]] = [set() for _ in nodes]
    for u, n in enumerate(nodes):
        for v in n["neis"]:
            adj[u].add(v)
            adj[v].add(u)
    visited: Set[int] = set()
    comps: List[List[int]] = []
    for i in range(len(nodes)):
        if i in visited:
            continue
        comp: List[int] = []
        q = deque([i])
        visited.add(i)
        while q:
            u = q.popleft()
            comp.append(u)
            for v in adj[u]:
                if v not in visited:
                    visited.add(v)
                    q.append(v)
        comps.append(comp)
    comps.sort(key=len, reverse=True)
    return comps


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--data", type=Path, default=DEFAULT_DATA_DIR)
    parser.add_argument("--map", help="Map name without _rmp.map suffix (e.g. af, tmm_dom)")
    parser.add_argument("--from", dest="src", help="Start point x,y,z or #refpoint_id")
    parser.add_argument("--to", dest="dst", help="Goal point x,y,z or #refpoint_id")
    parser.add_argument("--reverse", action="store_true", help="Reverse neighbor iteration order in OG DFS")
    parser.add_argument("--lateral", action="store_true", help="Enable nUnk6<1 lateral tie-break branch in OG DFS")
    parser.add_argument("--nearest", type=int, default=5, help="Show top N nearest start refpoints with reachability (default: 5)")
    parser.add_argument("--components", action="store_true", help="List weakly connected components of the map")
    parser.add_argument("--audit-all", action="store_true", help="Audit all *_rmp.map files for disconnected islands and dead-ends")
    args = parser.parse_args()

    botmaps_dir = find_botmaps_dir(args.data)
    if not botmaps_dir.is_dir():
        print(f"ERROR: BotMaps directory not found at {botmaps_dir}", file=sys.stderr)
        return 2

    if args.audit_all:
        rmps = sorted(p for p in botmaps_dir.iterdir() if p.is_file() and p.name.lower().endswith("_rmp.map"))
        print(f"{'Map':<18} | {'Nodes':>5} | {'MainComp':>8} | {'Islands':>7} | {'DeadEnds':>8} | Small island sizes")
        print("-" * 82)
        for p in rmps:
            nodes, _ = parse_rmp(p)
            comps = weakly_connected_components(nodes)
            main_sz = len(comps[0]) if comps else 0
            islands = comps[1:]
            dead_ends = sum(1 for n in nodes if not n["neis"])
            sizes_str = ", ".join(str(len(c)) for c in islands[:8]) + ("..." if len(islands) > 8 else "")
            stem = p.name[:-8]
            print(f"{stem:<18} | {len(nodes):>5} | {main_sz:>8} | {len(islands):>7} | {dead_ends:>8} | {sizes_str or '-'}")
        return 0

    if not args.map:
        parser.error("Provide --map <name> or --audit-all")

    rmp_path = find_rmp_file(botmaps_dir, args.map)
    if rmp_path is None:
        print(f"ERROR: {args.map}_rmp.map not found in {botmaps_dir}", file=sys.stderr)
        return 2

    nodes, id_to_idx = parse_rmp(rmp_path)
    print(f"Loaded {rmp_path.name}: {len(nodes)} refpoints")

    if args.components:
        comps = weakly_connected_components(nodes)
        print(f"Weakly connected components: {len(comps)}")
        for ci, comp in enumerate(comps[:15]):
            sample_ids = [nodes[i]["id"] for i in comp[:8]]
            print(f"  comp[{ci}]: {len(comp)} nodes, sample IDs={sample_ids}")

    if args.src and args.dst:
        s_idx, s_pt = resolve_node(args.src, nodes, id_to_idx)
        g_idx, g_pt = resolve_node(args.dst, nodes, id_to_idx)
        print(f"Start: #{nodes[s_idx]['id']} {nodes[s_idx]['origin']} (neis={len(nodes[s_idx]['neis'])})")
        print(f"Goal : #{nodes[g_idx]['id']} {nodes[g_idx]['origin']} (neis={len(nodes[g_idx]['neis'])})")

        rev_d = reverse_bfs_dists(nodes, g_idx)
        print(f"Reachable to goal #{nodes[g_idx]['id']}: {len(rev_d)} / {len(nodes)} nodes")
        if s_pt is not None and args.nearest > 0:
            print(f"Nearest {args.nearest} refpoints to start:")
            for i in sorted(range(len(nodes)), key=lambda k: d3(nodes[k]["origin"], s_pt))[: args.nearest]:
                hops_g = rev_d.get(i, "UNREACH")
                print(
                    f"  #{nodes[i]['id']:<4d} d={d3(nodes[i]['origin'], s_pt):5.1f} "
                    f"pos={nodes[i]['origin']} neis={len(nodes[i]['neis'])} hops_to_goal={hops_g}"
                )

        p_bfs = bfs_path(nodes, s_idx, g_idx)
        if p_bfs:
            print(f"BFS shortest: {len(p_bfs) - 1} hops -> {[nodes[i]['id'] for i in p_bfs[:14]]}{'...' if len(p_bfs) > 14 else ''}")
        else:
            print("BFS shortest: UNREACHABLE")

        p_dfs, exps = og_dfs_path(nodes, s_idx, g_idx, reverse_neis=args.reverse, allow_lateral=args.lateral)
        if p_dfs:
            print(
                f"OG DFS (rev={args.reverse}, lat={args.lateral}): {len(p_dfs) - 1} hops (exp={exps}) -> "
                f"{[nodes[i]['id'] for i in p_dfs[:14]]}{'...' if len(p_dfs) > 14 else ''}"
            )
        else:
            print(f"OG DFS (rev={args.reverse}, lat={args.lateral}): NO PATH (exp={exps})")

    return 0


if __name__ == "__main__":
    raise SystemExit(main())

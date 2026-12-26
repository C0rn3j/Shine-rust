# Projectile physics testing handoff

Run from `shine-rust/`. Keep `../Bin/ShineEng.dll` and the extracted
`../NMG/HTT/Data` available. Saved references require the matching engine
hash. Wine and MinGW are only needed for fresh original-engine captures.

## Physics regression check

Expected: **592 passing comparisons** (585 established cases and seven
lethal bot runs), plus **six passing input replays**. Keep the default
position and velocity tolerances of 0.01. The final two runs use recorded
spawn, movement inputs and arrival-braking decisions to isolate movement
physics. They cannot establish autonomous AI parity.

Run this Bash block in a fresh shell. It stops on the first failure and
leaves reports in the printed directory.

```bash
set -e
out=$(mktemp -d)
echo "$out"
cargo build --release --bin ShineNative
cargo test --lib
python3 scripts/test-compare-projectiles.py

check() {
    local ref=$1 scenario=$2 rates=$3
    shift 3
    python3 scripts/compare-projectiles.py \
        --reference "tests/projectiles/$ref" \
        --scenarios "tests/projectiles/$scenario.txt" \
        --rates "$rates" --out "$out/$ref" "$@"
}
regular=20,60,120
moving=20,30,60,72,120,125,144
steps=10,20,30,40,60,100,120
check reference enter 10,20,30,60,120,240
for s in fire targets; do check "$s-reference" "$s" "$regular"; done
for s in moving sonic; do check "$s-reference" "$s" "$moving"; done
check churn-reference churn "$moving" --churn
check continuous-reference churn "$moving" --churn --continuous
for s in landing rotating steering; do check "$s-reference" "$s" "$steps"; done
check refinery-reference refinery "$regular" --map Refinery
for s in waypoints cycles; do check "$s-reference" "$s" "$steps" --map Refinery; done
check bot-gib-reference bot-gib 20,30,40,60,72,100,120
for s in bot-rocket bot-sonic; do check "$s-reference" "$s" "$regular" --bot-inputs; done
```

Inspect `report.json` in the failing directory. Separate launch and contact
errors from `target.first_difference` and Sonic `cloud_schedule`. Compare
`og-HZ.hits.csv` with `native-HZ.hits.csv` for actor state. A cloud sample
index counts dispatches; use its server time to locate movement commands.
The [protocol](PROJECTILE-TESTING.md) covers individual suites and file formats.

## Separate AI investigation

Run without `--bot-inputs` to test native decisions. **Both commands currently
exit nonzero**: three target failures per weapon, with matching contacts and
Sonic dispatch times. These are the same six scenarios as the input replays.
Use a separate shell so a failure in the first run does not skip the second.

```bash
out=$(mktemp -d)
echo "$out"
for s in bot-rocket bot-sonic; do
    python3 scripts/compare-projectiles.py --scenarios "tests/projectiles/$s.txt" \
        --reference "tests/projectiles/$s-reference" --rates 20,60,120 \
        --out "$out/$s" || echo "Inspect $out/$s/report.json"
done
```

For fresh traces, build `cargo build --release --bin Shine --target i686-pc-windows-gnu`,
remove the `--reference` line from the loop **and retain `--rates 20,60,120`**
(also the default). Use a new output root. Run Wine captures sequentially.
The default two captures check repeatability. Inspect `og-HZ.controls.txt`
for objective and path transitions and `og-HZ.bot-moves.txt` for braking,
axes and movement. For native decisions, prefix a single run with
`SHINE_AI_TRACE=1` and inspect `[AI_TRACE]` on stderr. Add
`SHINE_AI_LEGACY_OG_BUGS=1` to simulate the verified OG `ShineEng.dll` AI bugs
during parity comparisons (off by default; see [AI-BEHAVIOR-RE.md](AI-BEHAVIOR-RE.md)).

The autonomous harness (`src/frontend/map_view/projectile_target.rs` and
`projectile.rs`) now spawns the same 2-bot DM roster as OG (`Baster t=1 s=0 n=Shooter`,
`LR300 t=2 s=0 n=Target`) for surviving-bot autonomous trials (`steering == 4`
without `--bot-inputs`), steps both bots + pickups from `t = 1.0` to `spawn_time`
with dedicated-server omission args (`[1e6; 3]`, `0.0` HP) instead of a fake
500-HP human player, sets `shot.owner_bot = Some(0)`, restores `pre_launch_safe`
on Sonic cloud `frame == 1`, and passes `SHINE_AI_DETERMINISTIC=const:16383`
from `scripts/compare-projectiles.py` (alongside `--legacy-og-bugs`).

That eliminates the artificial `OB_Fighting` trigger at `1.20s` (the rocket
target now enters `OB_Walk` `nav=0/29` at `1.20s`, with matching contacts and
Sonic dispatch times; `bot-rocket` fails at ticks `4/7/12` with final error
`1220.97u / 224.11u / 107.44u` across 20/60/120 Hz). For `bot-sonic`, the
autonomous target's `pre_launch_safe` is saved from its real `t = 1.0..spawn_time`
spawn `(832, 704, -232)` while the scenario poses the target at `(-160, 64, 33)`,
so `frame == 1` snaps back to `(832, 704, -232)` (`first_difference` at ticks
`9/21/40`, `position_error ~1210u`). `--legacy-og-bugs` produces identical
results on both openings. Objective selection, pre-impact history, Sonic
pre-launch pose alignment, and navigation remain separate AI work.

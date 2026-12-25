# Refinery crane

From the repository root, after building `ShineNative` in release mode:

```sh
python3 scripts/compare-projectiles.py --map Refinery \
  --scenarios tests/projectiles/refinery.txt \
  --reference tests/projectiles/refinery-reference --out /tmp/opencode/refinery-replay
```

Use a fresh output directory. Omit `--reference` to capture twice with
the dedicated Wine launcher and verify repeatability before comparing.

The grenade travels up into the descending `func_train` with sideways
velocity. At 20 Hz the original first bounce is at z=207.9875 with
velocity (20.8, 0, -514.9534). The next bounce hits stationary ground.
The rocket launches after grenade removal and explodes at z=118.9875.
Both launches exercise the first train leg. Overlap pushes, rotating
brushes, waypoint transitions and passengers are outside this fixture.

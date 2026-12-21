# AI Freeze & Oscillation Sweep Checklist

Generated from `all_maps_bots_do_not_freeze_or_oscillate` (`SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib all_maps_bots_do_not_freeze_or_oscillate -- --ignored --nocapture`) after commits `d7ebe77`, `fb7bcc9`, `2a716e8`, `9653bc1`, `f9702d6`, `c517999`, `a068b05`.

## Previously Fixed (verified gone in last soak)
- [x] `tmm_ctf` / `af` / `mining` CTF ramp freeze & `BaseDefender` stale target (`fb7bcc9`, `2a716e8`)
- [x] `af` `Cat` `CTF_Carrier_GetWeapon` 1200u oscillation (`d7ebe77`)
- [x] `af` `Cat` `t=12..18` standing underneath stair waypoint `dz=221u` (`f9702d6`, `c517999`)
- [x] `dem_dom (DOM) bot=3` tall ladder freeze at `(624,-700,-625)` -> `wp=(628,-712,-478.5)` (`a068b05`)
- [x] `Requiem (TDM) bot=0` 22 target flips (`9653bc1`..`a068b05`)
- [x] `prayer (TDM) bot=4`, `rng (DOM) bot=0`, `tmm_dom (DOM) bot=4`, `scf (CTF) bot=1`

## Remaining 21 Cases to Investigate & Fix (OG parity)

### Group 1: Empty Path (`wp=None`)
- [ ] `tmm_dom (DOM) bot=0` — `19.9s` at `(541,-938,-113)`, `tgt=(-200,560,-64)`, `wp=None`, `stuck=0.00`

### Group 2: Vertical / Lift / Ladder Cluster
- [ ] `Orcstone (TDM) bot=2` — `27.6s` at `(75,-388,511)`, `tgt=(0,800,187.9)`, `wp=(42.4,-376.5,29.2)`, `stuck=0.00`
- [ ] `Orcstone (TDM) bot=3` — `27.5s` at `(-123,-399,511)`, `tgt=(0,800,187.9)`, `wp=(-112.1,-394.8,542.0)`, `stuck=0.00`
- [ ] `Orcstone (TDM) bot=4` — `17.5s` at `(-66,-405,-1)`, `tgt=(0,800,187.9)`, `wp=(-18.9,-415.1,29.1)`, `stuck=0.00`
- [ ] `dl (CTF) bot=1` — `19.1s` at `(209,-2028,-129)`, `tgt=(223.3,-2049.8,-65.7)`, `wp=(223.3,-2049.8,-65.7)`, `stuck=0.00`
- [ ] `kraft (TDM) bot=1` — `7.2s` at `(535,175,-121)`, `tgt=(0,-944,-448)`, `wp=(531.2,156.8,-90.0)`, `stuck=0.00`
- [x] `dem (TDM) bot=4` — `4.3s` at `(70,-455,-625)`, `wp=(67.1,-446.0,-593.9)` (fixed by lift-exit advance in `advance_nav_path_cursor`)
- [x] `dem_dom (DOM) bot=4` — `4.3s` at `(70,-455,-625)`, `wp=(67.1,-446.0,-593.9)` (fixed by lift-exit advance in `advance_nav_path_cursor`)

### Group 3: Far `wp` / Combat Standoff / Unclassified (`stuck=0.00`)
- [ ] `Cross (TDM) bot=2` — `25.9s` at `(853,-170,-1)`, `wp=(604.6,-179.3,31.9)`
- [ ] `Locust (CTF) bot=3` — `7.5s` at `(-1248,350,383)`, `wp=(-1133.8,360.3,407.4)`
- [ ] `Requiem (TDM) bot=2` — `23.7s` at `(219,1257,-129)`, `wp=(250.7,735.7,29.1)`
- [ ] `Site667 (TDM) bot=3` — `5.5s` at `(884,624,-1)`, `wp=(823.4,437.9,33.8)`
- [ ] `blade (TDM) bot=1` — `17.7s` at `(145,-425,15)`, `wp=(116.9,-435.8,46.0)`
- [ ] `blade (TDM) bot=3` — `18.1s` at `(-12,-432,15)`, `wp=(186.3,-367.9,46.0)`
- [ ] `enter (TDM) bot=3` — `5.2s` at `(222,-1453,3)`, `wp=(228.3,-1793.8,34.0)`
- [ ] `enter (TDM) bot=4` — `5.1s` at `(223,-1134,3)`, `wp=(227.8,-923.1,34.0)`
- [ ] `rng (DOM) bot=2` — `7.2s` at `(-3433,-246,-1)`, `wp=(-3599.2,-302.1,-214.6)`
- [ ] `ruiner (TDM) bot=2` — `26.1s` at `(20,-83,-369)`, `wp=(163.0,38.2,-362.7)`
- [ ] `ruiner (TDM) bot=3` — `26.6s` at `(-208,-68,-241)`, `wp=(-35.4,-128.2,-209.0)`
- [ ] `trial (TDM) bot=1` — `7.2s` at `(1700,295,-238)`, `wp=(823.4,519.3,-210.0)`
- [ ] `trial (TDM) bot=4` — `7.9s` at `(1125,1384,-241)`, `wp=(1393.1,1019.2,-204.8)`


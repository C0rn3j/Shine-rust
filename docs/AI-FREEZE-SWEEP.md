# AI Freeze & Oscillation Sweep Checklist

Generated from `all_maps_bots_do_not_freeze_or_oscillate` (`SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib all_maps_bots_do_not_freeze_or_oscillate -- --ignored --nocapture`).

## Fixed & Verified Gone in Soak
- [x] `tmm_ctf` / `af` / `mining` CTF ramp freeze & `BaseDefender` stale target (`fb7bcc9`, `2a716e8`)
- [x] `af` `Cat` `CTF_Carrier_GetWeapon` 1200u oscillation (`d7ebe77`)
- [x] `af` `Cat` `t=12..18` standing underneath stair waypoint `dz=221u` (`f9702d6`, `c517999`)
- [x] `dem_dom (DOM) bot=3` tall ladder freeze at `(624,-700,-625)` -> `wp=(628,-712,-478.5)` (`a068b05`)
- [x] `Requiem (TDM) bot=0` 22 target flips (`9653bc1`..`a068b05`)
- [x] `prayer (TDM) bot=4`, `rng (DOM) bot=0`, `tmm_dom (DOM) bot=4`, `scf (CTF) bot=1` (first pass)
- [x] `Cross (TDM) bot=2` (`25.9s`, fixed by OG `FightingEvas` forward/back blend `0x100bcc60`)
- [x] `Orcstone (TDM) bot=2` (`27.6s`, fixed by OG `FightingEvas` blend)
- [x] `Orcstone (TDM) bot=3` (`27.5s`, fixed by OG `FightingEvas` blend)
- [x] `Requiem (TDM) bot=2` (`23.7s`, fixed by OG `FightingEvas` blend)
- [x] `Site667 (TDM) bot=3` (`5.5s`, fixed by OG `FightingEvas` blend)
- [x] `dl (CTF) bot=1` (`19.1s`, fixed by OG `FightingEvas` blend)
- [x] `enter (TDM) bot=3` (`5.2s`, fixed by OG `FightingEvas` blend)
- [x] `enter (TDM) bot=4` (`5.1s`, fixed by OG `FightingEvas` blend)
- [x] `kraft (TDM) bot=1` (`7.2s`, fixed by lift-exit advance + OG `FightingEvas` blend)
- [x] `trial (TDM) bot=1` (`7.2s`, fixed by OG `FightingEvas` blend)
- [x] `trial (TDM) bot=4` (`7.9s`, fixed by OG `FightingEvas` blend)

## Remaining 18 Cases (latest soak after OG `FightingEvas` blend)

### Empty Path (`wp=None`)
- [ ] `tmm_dom (DOM) bot=0` — `16.6s` at `(-95,-587,-113)`, `tgt=(-200,560,-64)`, `wp=None`, `stuck=0.00`
- [ ] `tmm_dom (DOM) bot=2` — `17.6s` at `(-249,-536,-113)`, `tgt=(-200,560,-64)`, `wp=None`, `stuck=0.00`
- [ ] `leonova (TDM) bot=0` — `7.4s` at `(-1049,960,-2801)`, `tgt=(-2080,960,-2521.2)`, `wp=None`, `stuck=0.00`

### Lift / Vertical Cluster
- [ ] `dem (TDM) bot=4` — `18.6s` at `(73,-463,-625)`, `wp=(67.1,-446.0,-593.9)`, `next=(3.0,-784.3,-210.0)`, `lift=true` (holding on stationary node; nearest lift is `236u` away — `waypoint_on_lift` false match)
- [ ] `dem_dom (DOM) bot=4` — `18.6s` at `(73,-463,-625)`, `wp=(67.1,-446.0,-593.9)` (same cause as `dem bot=4`)
- [x] `Guards (CTF) bot=2` — `6.3s` at `(-2692,385,255)` (**false positive**: real Lift 0 moving up/down `512u`, rode cleanly)
- [ ] `Orcstone (TDM) bot=4` — `6.0s` at `(-42,-400,5)`, `wp=(-18.9,-415.1,29.1)`, `stuck=0.00`
- [x] `rng (DOM) bot=4` — `4.8s` at `(-3751,-9,511)` (**false positive**: real Lift 1 moving down `514u`, exited cleanly at `321 u/s`)
- [ ] `run_ctf (CTF) bot=0` — `9.1s` at `(-2573,-2,-1)`, `wp=(-2597.7,-2.0,30.4)`, `stuck=0.00`

### Combat / Far `wp` / Other
- [ ] `Locust (CTF) bot=3` — `13.4s` at `(-1011,395,395)`, `wp=(-1152.4,574.9,414.0)`
- [ ] `blade (TDM) bot=1` — `13.6s` at `(75,-233,-43)`, `wp=(339.6,-270.0,46.0)`
- [ ] `blade (TDM) bot=3` — `14.2s` at `(32,-300,-80)`, `wp=(100.9,408.9,46.0)`
- [ ] `ruiner (TDM) bot=2` — `26.7s` at `(-111,15,-305)`, `wp=(-35.4,-128.2,-209.0)`
- [ ] `ruiner (TDM) bot=3` — `27.4s` at `(-215,176,-241)`, `wp=(-265.8,6.2,-209.0)`
- [ ] `scf (CTF) bot=1` — `5.4s` at `(-388,1214,183)`, `wp=(-667.0,1639.4,222.0)`
- [ ] `tmm_dom (DOM) bot=1` — `17.1s` at `(-107,-555,-113)`, `wp=(377.9,-951.5,92.8)`
- [ ] `tmm_dom (DOM) bot=4` — `17.2s` at `(-256,-504,-113)`, `wp=(-353.1,-428.2,-82.0)`

### Target Oscillation
- [ ] `leonova (TDM) bot=3` — `79` nav target flips in `30s`

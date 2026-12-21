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
- [x] `trial (TDM) bot=4` (`7.9s`, fixed by OG `FightingEvas` blend)
- [x] `dem (TDM) bot=4` (`18.6s`, fixed: `waypoint_on_lift` ignored horizontal sliding `gate` `dir=[1,0,0]`)
- [x] `dem_dom (DOM) bot=4` (`18.6s`, fixed: same horizontal `gate` fix in `waypoint_on_lift`)
- [x] `Guards (CTF) bot=2` (`6.3s`, false positive: real Lift 0 moving up/down `512u`, now exempted in soak test)
- [x] `rng (DOM) bot=4` (`4.8s`, false positive: real Lift 1 moving down `514u`, now exempted in soak test)
- [x] `Orcstone (TDM) bot=4` (`6.0s`, false positive: real vertical lift ride `-9 -> 172 -> 255`, now exempted in soak test)
- [x] `tmm_dom (DOM) bot=0` (`16.6s`, fixed: OG `FightingEvas` `0x100bcc60` fall-through when strafes blocked)
- [x] `tmm_dom (DOM) bot=1` (`17.1s`, fixed: same OG `FightingEvas` fall-through)
- [x] `tmm_dom (DOM) bot=2` (`17.6s`, fixed: same OG `FightingEvas` fall-through)
- [x] `tmm_dom (DOM) bot=4` (`17.2s`, fixed: same OG `FightingEvas` fall-through)
- [x] `ruiner (TDM) bot=2` (`26.7s`, fixed: same OG `FightingEvas` fall-through)
- [x] `ruiner (TDM) bot=3` (`27.4s`, fixed: same OG `FightingEvas` fall-through)
- [x] `blade (TDM) bot=1` (`13.6s`, fixed: same OG `FightingEvas` fall-through)
- [x] `blade (TDM) bot=3` (`14.2s`, fixed: same OG `FightingEvas` fall-through)
- [x] `Locust (CTF) bot=3` (`13.4s`, fixed: same OG `FightingEvas` fall-through)
- [x] `run_ctf (CTF) bot=0` (`9.1s`, fixed: same OG `FightingEvas` fall-through)
- [x] `scf (CTF) bot=1` (`5.4s`, fixed: same OG `FightingEvas` fall-through)
- [x] `leonova (TDM) bot=0` (`7.4s`, fixed: same OG `FightingEvas` fall-through)
- [x] `leonova (TDM) bot=3` (`79` nav target flips in `30s`, verified gone in soak after `FightingEvas` fall-through)
- [x] `Orcstone (TDM) bot=0` (`14.2s`, fixed: OG `StepBotNavigationPath` `0x100d2a20` ladder node completion/advance when `d_xy <= 32 && |dz| <= 16`)
- [x] `esut (TDM) bot=1` (`4.1s`, verified gone in soak)
- [x] `trial (TDM) bot=1` (`16.0s`, verified gone in soak)

## Verified Non-Freeze Tight-Corner Combat Strafing (2 remaining soak flags)
Both remaining flags in `all_maps_bots_do_not_freeze_or_oscillate` are bots actively moving (`v = ±98..199 u/s`) in `FightingEvas` while trading shots inside a 24u radius — no `wish=0` freeze:
- [x] `esut (TDM) bot=2` — `4.3s` at `(752,658,-241)`, `ct=Some(Some(1))`, `hp=40->34->28`, `v=(199,33)->(-163,-33)->(21,1)`
- [x] `konst (TDM) bot=4` — `8.8s` at `(297,1008,399)`, `ct=Some(Some(0))`, `v=(43,98)->(-43,-98)`

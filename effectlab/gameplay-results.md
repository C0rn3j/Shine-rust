# EffectLab gameplay observations

Default v51 SLV SHA-256:
`13a4d0b600ab1bd18282d16155e07f5c7b6f4796f77470c80a777a894a712fe1`
(labelled Flags11 build, including Sparks and Sprays).
Measured by [the native integration tests](../tests/effectlab.rs), with
texture uploads stubbed out. Positions are Z-up. Timed steps use 0.05 s.

| Probe | Native observation |
|---|---|
| Aisle | A 32-unit-wide box travels from −14960 to 14960 along Y=64 without a hit. |
| Interactive01/02/05 | The door blocks the ray at fraction 0.52492. One second touching the button clears it. Eight seconds away restores the block. One second in the trigger clears it again. |
| Interactive03 | The lift carries feet from Z=12 to Z=92. |
| Interactive04 | A 100-damage ray removes the breakable; the ray intersects again after 6 s. |
| Physics01 | Ladder contents `0x20000001`; player ladder check succeeds. |
| Physics02 | Player mask `0x10003` stops at fraction 0.69872. Mask `1` passes through. |
| Physics03 | Contents `0x18000020`; player water level 3. |
| Physics04 | Pad velocity approximately `(0, −69.46, 393.92)`. |
| Gameplay01/02 | With 50 health and empty ammo, the pickup calls return +25 health and weapon index 2 with 10 rounds. |
| Gameplay03/04 | Trigger at X=14608 resolves destination `(14784, 180, 48)`. |
| Gameplay05 and Flags11 | Respawn selection returns `(14960, 180, 48)` for team 1 and `(−3344, 40, 32)` for DM. |

These are API-level observations. The tests do not simulate the entire
death sequence, actual teleport travel, underwater movement or firing the
collected weapon. Original-game captures are idle spawn observations only;
interactive outcomes in that engine remain unmeasured.

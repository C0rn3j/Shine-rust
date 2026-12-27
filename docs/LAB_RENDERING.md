# EffectLab rendering: OG vs ShineNative

**86 of 233 tested bays matched across both saved frames.** Five more bays
lack assets. The exhibit crop matched in 109 bays on both backends at both times.

Wall texture sequences use the recorded material clock and divide in double
precision before selecting a frame. Animation01, Animation03, Animation12–14,
Fire05 and Fire06 match on both saved and fresh captures. Compared with
`8aeab2fd`, 19 bays improved and no sampled frame regressed.

All 15 flag bays, Materials52–54 and Animation05–06 match. When expanding
rectangular textures to squares, the original image library truncates the
interpolation weight to 14 fractional bits before mixing the channels.

The glove uses the affine inverse from RendOGL's `0x20002230` and rounds
joint and seam transforms once per output coordinate. Keeping the averaged
seam Z coordinate in higher precision through the inverse transform cleared
the remaining glove differences in 31 more bays.

Modern now clamps lightmap coordinates before a projected texture lookup.
This cleared the last pixel in Materials08, 12, 17, 23, 24 and Physics01,
including the background at `(188, 9)` between console glyphs.

Keeping the lightmap normalization scale in double precision cleared the
frame 20 differences in Lighting02 and Lighting03. Both also matched on a
fresh capture.

Flags15 matches both saved frames and a fresh capture. The GE128 cutout
threshold now falls halfway between byte values 127 and 128, and wave
displacement stays in double precision until each coordinate is stored.

### Single-frame matches

These four additional bays matched on both backends for one saved frame.
Their other frame still differs, so the bays remain open below.

- [x] Frame 20: Animation02.
- [x] Frame 23: Materials19, Materials45 and Gameplay01.

Only one pixel differs on frame 20 in Materials19 (Modern) and Materials45
(Legacy). Animation02 differs by one Legacy pixel on saved frame 23,
though a fresh capture matched. The other backend matches both frames in each bay.

## Reading the checklist

Each row is one bay in [generator order](../effectlab/generate.py). Repeated
materials have separate rows because the geometry or viewing conditions differ.
Check a bay only when **both Native backends match OG pixel for pixel on both
frames**, excluding the OG console glyphs. A pixel counts once if any RGB
channel differs, even by one level. Alpha is ignored.

**Legacy 20/23 · Modern 20/23 · worst exhibit crop** gives the changed pixel
counts for live frames 20 and 23, then the largest crop count across those
four comparisons. A final `0` means the sampled region matched every time.
The full view also includes the pistol, adjacent exhibits and signs. A mismatch
there alone can keep a bay open. The crop helps locate differences; it cannot
prove that a moving or invisible effect ran.

Crop coordinates are `(left, top, right, bottom)` from the upper left, with
right and bottom excluded:

* Floors, Heat, Acid: `(176, 350, 360, 464)` on the floor.
* Water, Liquids, Pools: `(180, 269, 380, 286)` across the liquid surface.
* Other rooms: `(200, 52, 440, 290)` in the center of the bay.

## Capture and reproduction

OG references from revision `47ddd70b` at 640×480, gamma 1, medium preset, software GL
(Mesa llvmpipe). The staged Windows launcher ran the selected `Bin/ShineEng.dll`
and `Bin/RendOGL.dll` under Wine with a 50 ms step and deterministic RNG.
[compare.py](../effectlab/compare.py) replayed the OG camera, projection,
renderer clocks and weapon trace from frame 0 on Linux Native. Each run moved
the DM start to the bay. Atmosphere01 and 02 used separate single-sky maps.
The installed packs lack `T99/SKY03_UP` and `T99/SKY01_UP`; these views
cover the horizon. Two spawn frames do not cover the delayed lightning,
rear views, interactions or full animation cycles.

Follow the [EffectLab setup](../effectlab/README.md#map-comparisons), build
`ShineNative` and the i686 Windows `Shine` launcher in release mode, then run
from `shine-rust/` with a fresh output directory:

```sh
python3 effectlab/suite.py target/lab-check Materials01 Materials08 Materials09 Materials17 Materials44 Mirrors05 Physics01 Lighting02 Lighting03 Flags15
python3 effectlab/check_full_frame.py target/lab-check Materials01 Materials08 Materials09 Materials17 Materials44 Mirrors05 Physics01 Lighting02 Lighting03 Flags15
```

**Timing matters.** The checklist compares Native with the original saved
camera and clock traces. A fresh OG run reproduced the Materials01 match.
For Materials44, live20 scene time shifted from 2.038208 to 2.038330 seconds
and live23 from 2.1883545 to 2.1884766. Both backends now match both
frames on that alternate trace as well. To compare builds at identical times, keep the first
suite directory and replay it with
`python3 effectlab/suite.py target/lab-replay Materials01 Materials44 --reference target/lab-check`.

Pass every enabled key in `target/effectlab/shots.json` to run the full list.
The suite defaults to a smaller sample. This sweep used separate staged
data copies and serialized OG launches to avoid network port conflicts.
The suite's `report.json` counts include the console.
[check_full_frame.py](../effectlab/check_full_frame.py) defaults to Materials44.
Pass additional bay IDs after the directory to check those views instead.
Include Materials44 in the capture set: the checker identifies the 1,053 yellow
and 385 white pixels of the three console messages in its OG frame 20 and
verifies their layout before comparing. The mask leaves the pixels between
letters intact. Any other difference, including on the gun, fails the check.

### Static cutout regression

The separate depth-equal lightmap pass fixes one-level RGB differences in
the shaded bottom rows of T12 grates. Matching the Modern vertex shader's
multiply-add order to fixed-function GL on llvmpipe removed the last pistol
pixel difference on Materials44. All 233 bays were replayed against the
saved OG traces after the weapon lighting and glove changes.
Use a fresh directory to check the
39 available panels (Materials51 lacks its texture):

```sh
python3 effectlab/suite.py target/grates Materials{12..50}
python3 effectlab/check_cutouts.py target/grates
```

This test checks the exhibit crop only. The checklist still uses the full
view with just the console glyphs excluded.

## Materials

- [x] Materials01 `RedCTFFlagN01` — 0/0 · 0/0 · 0
- [ ] Materials02 `BlueCTFFlagN01` — 7598/7588 · 7598/7588 · 0
- [ ] Materials03 `RedBaseN01` — 23502/23417 · 23502/23417 · 16881
- [ ] Materials04 `BlueBaseN01` — 21779/21697 · 21779/21697 · 13487
- [ ] Materials05 `FlowN01` — 6016/5995 · 6016/5995 · 0
- [x] Materials06 `FlowN02` — 0/0 · 0/0 · 0
- [x] Materials07 `T00/CLIP` — 0/0 · 0/0 · 0
- [x] Materials08 `T00/PORTAL` — 0/0 · 0/0 · 0
- [x] Materials09 `T00/CLGAUGE` — 0/0 · 0/0 · 0
- [ ] Materials10 `ArowN01` — missing asset
- [ ] Materials11 `Nomark01` — missing asset
- [x] Materials12 `T12/HOLE01A2` — 0/0 · 0/0 · 0
- [x] Materials13 `T12/HOLE01A3` — 0/0 · 0/0 · 0
- [x] Materials14 `T12/HOLE01A4` — 0/0 · 0/0 · 0
- [x] Materials15 `T12/HOLE01A5` — 0/0 · 0/0 · 0
- [x] Materials16 `T12/HOLE01A6` — 0/0 · 0/0 · 0
- [x] Materials17 `T12/HOLE01A7` — 0/0 · 0/0 · 0
- [x] Materials18 `T12/HOLE01A8` — 0/0 · 0/0 · 0
- [ ] Materials19 `T12/HOLE01A9` — 0/0 · 1/0 · 0
- [x] Materials20 `T12/HOLE01AA` — 0/0 · 0/0 · 0
- [x] Materials21 `T12/HOLE01AB` — 0/0 · 0/0 · 0
- [x] Materials22 `T12/HOLE02N1` — 0/0 · 0/0 · 0
- [x] Materials23 `T12/HOLE02N2` — 0/0 · 0/0 · 0
- [x] Materials24 `T12/HOLE02N3` — 0/0 · 0/0 · 0
- [x] Materials25 `T12/HOLE02N4` — 0/0 · 0/0 · 0
- [x] Materials26 `T12/HOLE02N5` — 0/0 · 0/0 · 0
- [x] Materials27 `T12/HOLE02N6` — 0/0 · 0/0 · 0
- [x] Materials28 `T12/HOLE03Y0` — 0/0 · 0/0 · 0
- [x] Materials29 `T12/HOLE03Y1` — 0/0 · 0/0 · 0
- [x] Materials30 `T12/HOLE03Y2` — 0/0 · 0/0 · 0
- [x] Materials31 `T12/HOLE03Y3` — 0/0 · 0/0 · 0
- [x] Materials32 `T12/HOLE04G0` — 0/0 · 0/0 · 0
- [x] Materials33 `T12/HOLE04G1` — 0/0 · 0/0 · 0
- [x] Materials34 `T12/HOLE04G2` — 0/0 · 0/0 · 0
- [x] Materials35 `T12/HOLE04G3` — 0/0 · 0/0 · 0
- [x] Materials36 `T12/HOLE05Y0` — 0/0 · 0/0 · 0
- [x] Materials37 `T12/HOLE05Y1` — 0/0 · 0/0 · 0
- [x] Materials38 `T12/HOLE05Y2` — 0/0 · 0/0 · 0
- [x] Materials39 `T12/HOLE05Y3` — 0/0 · 0/0 · 0
- [x] Materials40 `T12/HOLE05Y4` — 0/0 · 0/0 · 0
- [x] Materials41 `T12/HOLE05Y5` — 0/0 · 0/0 · 0
- [x] Materials42 `T12/HOLE05Y6` — 0/0 · 0/0 · 0
- [x] Materials43 `T12/HOLE06G0` — 0/0 · 0/0 · 0
- [x] Materials44 `T12/HOLE06G1` — 0/0 · 0/0 · 0
- [ ] Materials45 `T12/HOLE06G2` — 1/0 · 0/0 · 0
- [x] Materials46 `T12/HOLE06G4` — 0/0 · 0/0 · 0
- [x] Materials47 `T12/HOLE06G5` — 0/0 · 0/0 · 0
- [x] Materials48 `T12/HOLE06G6` — 0/0 · 0/0 · 0
- [x] Materials49 `T12/HOLE06G7` — 0/0 · 0/0 · 0
- [x] Materials50 `T12/HOLE06G8` — 0/0 · 0/0 · 0
- [ ] Materials51 `T12/HOLE06Y3` — missing asset
- [x] Materials52 `EnvN01` — 0/0 · 0/0 · 0
- [x] Materials53 `EnvN02` — 0/0 · 0/0 · 0
- [x] Materials54 `EnvN03` — 0/0 · 0/0 · 0
- [x] Materials55 `EnvN04` — 0/0 · 0/0 · 0
- [x] Materials56 `EnvN05` — 0/0 · 0/0 · 0

## Flags

- [x] Flags01 `FlagPink` — 0/0 · 0/0 · 0
- [x] Flags02 `FlagPurple` — 0/0 · 0/0 · 0
- [x] Flags03 `FlagBlue` — 0/0 · 0/0 · 0
- [x] Flags04 `FlagGreen` — 0/0 · 0/0 · 0
- [x] Flags05 `FlagYellow` — 0/0 · 0/0 · 0
- [x] Flags06 `FlagPinkDirt` — 0/0 · 0/0 · 0
- [x] Flags07 `FlagPurpleDirt` — 0/0 · 0/0 · 0
- [x] Flags08 `FlagBlueDirt` — 0/0 · 0/0 · 0
- [x] Flags09 `FlagGreenDirt` — 0/0 · 0/0 · 0
- [x] Flags10 `FlagYellowDirt` — 0/0 · 0/0 · 0
- [x] Flags11 `FlagPinkDirtHole` — 0/0 · 0/0 · 0
- [x] Flags12 `FlagPurpleDirtHole` — 0/0 · 0/0 · 0
- [x] Flags13 `FlagBlueDirtHole` — 0/0 · 0/0 · 0
- [x] Flags14 `FlagGreenDirtHole` — 0/0 · 0/0 · 0
- [x] Flags15 `FlagYellowDirtHole` — 0/0 · 0/0 · 0

## Animation

- [x] Animation01 `MorphN01` — 0/0 · 0/0 · 0
- [ ] Animation02 `MorphN02` — 0/1 · 0/0 · 0
- [x] Animation03 `MorphN03` — 0/0 · 0/0 · 0
- [x] Animation04 `MorphN04` — 0/0 · 0/0 · 0
- [x] Animation05 `MorphN05` — 0/0 · 0/0 · 0
- [x] Animation06 `MorphN06` — 0/0 · 0/0 · 0
- [ ] Animation07 `MorphN07` — 91/96 · 91/96 · 0
- [ ] Animation08 `OverFlareN01` — 1756/1934 · 1756/1934 · 1902
- [ ] Animation09 `OverFlareN02` — 1444/1432 · 1444/1432 · 0
- [ ] Animation10 `OverFlareN03` — missing asset
- [ ] Animation11 `OverFlareN04` — missing asset
- [x] Animation12 `JumpArowN01` — 0/0 · 0/0 · 0
- [x] Animation13 `JumpArowN02` — 0/0 · 0/0 · 0
- [x] Animation14 `JumpArowN03` — 0/0 · 0/0 · 0
- [ ] Animation15 `JumpArowN04` — 4448/4339 · 4448/4339 · 0
- [ ] Animation16 `ScrollN01` — 35946/35929 · 35946/35929 · 9673
- [ ] Animation17 `ScrollN02` — 87403/87463 · 87403/87463 · 55920
- [ ] Animation18 `ScrollN03` — 97364/97277 · 97364/97277 · 49370
- [ ] Animation19 `ScrollN04` — 67111/66591 · 67111/66591 · 35340
- [ ] Animation20 `FA01N01` — 55646/53563 · 55646/53563 · 14965
- [ ] Animation21 `FA01N02` — 57563/56820 · 57563/56820 · 42631
- [ ] Animation22 `FA01N03` — 36687/37323 · 36687/37323 · 12542
- [ ] Animation23 `FA01N04` — 25206/23803 · 25206/23803 · 12834
- [ ] Animation24 `FA01N05` — 27589/26551 · 27589/26551 · 13800
- [ ] Animation25 `FA01N06` — 26567/27788 · 26567/27788 · 20419

## Water

- [ ] Water01 `Water01Blue01` — 119470/119383 · 119440/119360 · 3366
- [ ] Water02 `Water01Blue08` — 91213/88420 · 91187/88408 · 2538
- [ ] Water03 `Water02Green01` — 89858/87574 · 89707/87552 · 3203
- [ ] Water04 `PoolN01` — 3020/3346 · 2944/3305 · 86

## Fire

- [x] Fire01 `FireN01` — 0/0 · 0/0 · 0
- [ ] Fire02 `FireN02` — 10735/10628 · 10735/10628 · 0
- [ ] Fire03 `FireN03` — 24961/24748 · 24961/24748 · 23234
- [ ] Fire04 `FireN04` — 10839/10902 · 10839/10902 · 0
- [x] Fire05 `FireN05` — 0/0 · 0/0 · 0
- [x] Fire06 `FireN06` — 0/0 · 0/0 · 0
- [ ] Fire07 `FireN07` — 1705/1625 · 1705/1625 · 0
- [ ] Fire08 `FireN08` — 29064/28006 · 29064/28006 · 20489
- [ ] Fire09 `FireN09` — 35839/37230 · 35839/37230 · 8752
- [ ] Fire10 `FireBlue` — 30654/30888 · 30654/30888 · 21043
- [ ] Fire11 `HotMetalN01` — 54438/52326 · 54438/52326 · 16482
- [ ] Fire12 `TeslaN01` — 83049/84882 · 83049/84882 · 55920
- [ ] Fire13 `Tesla1` — 71992/59402 · 71992/59402 · 28911
- [ ] Fire14 `Tesla2` — 62858/46660 · 62858/46660 · 30054
- [ ] Fire15 `Tesla3` — 73374/88400 · 73374/88400 · 41222
- [ ] Fire16 `Tesla4` — 92168/77270 · 92168/77270 · 40789
- [ ] Fire17 `LightingN01` — 69782/68645 · 69782/68645 · 48240

## Lighting

- [ ] Lighting01 `LampFlareN01` — 1473/1489 · 1473/1488 · 1488
- [x] Lighting02 `colored` — 0/0 · 0/0 · 0
- [x] Lighting03 `style` — 0/0 · 0/0 · 0

## Mirrors

- [x] Mirrors01 `PortalN01` — 0/0 · 0/0 · 0
- [ ] Mirrors02 `TlN01` — 3/2 · 3/2 · 0
- [x] Mirrors03 `TlN02` — 0/0 · 0/0 · 0
- [x] Mirrors04 `TlN03` — 0/0 · 0/0 · 0
- [x] Mirrors05 `TlN04` — 0/0 · 0/0 · 0
- [x] Mirrors06 `TlN05` — 0/0 · 0/0 · 0
- [x] Mirrors07 `TlN07` — 0/0 · 0/0 · 0
- [x] Mirrors08 `TlN08` — 0/0 · 0/0 · 0
- [ ] Mirrors09 `MirrorN01` — 23435/23375 · 23435/23375 · 683
- [ ] Mirrors10 `MirrorN02` — 52074/52202 · 52074/52202 · 48885
- [ ] Mirrors11 `MirrorN03` — 23342/23328 · 23342/23328 · 683

## Atmosphere

- [ ] Atmosphere01 `NightBlueLi` — 66874/67196 · 66874/67196 · 53043
- [ ] Atmosphere02 `DayBlue` — 73383/73724 · 73383/73723 · 55963
- [ ] Atmosphere03 `FogN01` — 92847/92922 · 92847/92922 · 0
- [ ] Atmosphere04 `FogN02` — 175466/175353 · 175466/175353 · 57120
- [ ] Atmosphere05 `FogN03` — 39135/40003 · 42447/42292 · 0
- [ ] Atmosphere06 `FogN04` — 43870/43643 · 28968/24699 · 6428
- [ ] Atmosphere07 `FogN05` — 178839/178732 · 4885/4608 · 57120
- [ ] Atmosphere08 `FogN06` — 33388/33448 · 10748/10849 · 0
- [ ] Atmosphere09 `FogN07` — 22972/22967 · 22972/22967 · 216
- [ ] Atmosphere10 `FogN08` — 154872/154905 · 154871/154905 · 22432
- [ ] Atmosphere11 `FogN09` — 179971/179834 · 179971/179834 · 57120
- [ ] Atmosphere12 `FogN10` — 50382/50356 · 49444/49585 · 1
- [ ] Atmosphere13 `FogN11` — 18018/18113 · 16576/17035 · 3891
- [ ] Atmosphere14 `FogN12` — 35167/34955 · 34756/31933 · 267
- [ ] Atmosphere15 `FogN13` — 205337/205118 · 205337/205111 · 57120
- [ ] Atmosphere16 `FogN50` — 218148/213556 · 217469/213460 · 57111
- [ ] Atmosphere17 `FogN51` — 176567/176146 · 28803/28156 · 57120
- [ ] Atmosphere18 `FogN52` — 34115/33928 · 33070/33050 · 0

## Particles

- [ ] Particles01 `SparkN01` — 64/78 · 64/78 · 78
- [ ] Particles02 `SparkN02` — 56/70 · 56/70 · 70
- [ ] Particles03 `SparkN03` — 3834/3339 · 3834/3338 · 42
- [ ] Particles04 `RainN01` — 19290/18009 · 19290/18009 · 10898
- [ ] Particles05 `SmokeN01` — 4409/4321 · 4409/4321 · 659
- [ ] Particles06 `BubbleN01` — 27169/30282 · 27169/30282 · 11538
- [ ] Particles07 `SnowN01` — 43176/49016 · 43176/49016 · 8484
- [ ] Particles08 `SnowN02` — 37589/40037 · 37589/40037 · 12581

## Interactive

- [ ] Interactive01 `button` — 5710/6794 · 5710/6794 · 4650
- [ ] Interactive02 `door` — 4326/4347 · 4326/4347 · 0
- [ ] Interactive03 `lift` — 26266/26470 · 26266/26470 · 0
- [ ] Interactive04 `breakable` — 4326/4348 · 4326/4347 · 0
- [x] Interactive05 `trigger` — 0/0 · 0/0 · 0

## Physics

- [x] Physics01 `ladder` — 0/0 · 0/0 · 0
- [ ] Physics02 `playerclip` — 37922/38010 · 37364/37515 · 0
- [ ] Physics03 `swim` — 249137/249550 · 248688/249216 · 55309
- [ ] Physics04 `jump` — 37873/36677 · 37556/36117 · 0

## Gameplay

- [ ] Gameplay01 `item_health` — 282/0 · 282/0 · 0
- [ ] Gameplay02 `weapon_shotgun` — 5082/5227 · 5082/5227 · 2610
- [ ] Gameplay03 `teleport` — 388/1326 · 388/1326 · 0
- [x] Gameplay04 `destination` — 0/0 · 0/0 · 0
- [x] Gameplay05 `spawn` — 0/0 · 0/0 · 0

## Floors

- [ ] Floors01 `Hell05_purple` — 50364/54460 · 50364/54460 · 17741
- [ ] Floors02 `LavaRed01` — 45359/43287 · 45219/43269 · 13114
- [ ] Floors03 `FireCtfBlueN01` — 46284/49465 · 46284/49465 · 13044
- [ ] Floors04 `FireCtfRedN01` — 39195/44595 · 39195/44595 · 13923

## Heat

- [ ] Heat01 `Hell11` — 64941/65437 · 64941/65437 · 20950
- [ ] Heat02 `Hell13` — 10129/10674 · 10129/10674 · 105
- [ ] Heat03 `Hell03` — 14358/15348 · 14358/15348 · 6943
- [ ] Heat04 `Hell10` — 11485/11445 · 11485/11445 · 171
- [ ] Heat05 `HellBlue01` — 72464/72703 · 72464/72703 · 20937
- [ ] Heat06 `HellGreen01` — 73546/74822 · 73546/74822 · 20701
- [ ] Heat07 `HellOrange01` — 72769/74654 · 72769/74654 · 20237
- [ ] Heat08 `HellRed01` — 75192/75537 · 75195/75541 · 20868
- [ ] Heat09 `LavaGreen01` — 74273/74408 · 74207/74439 · 20700
- [ ] Heat10 `LavaRed04` — 65029/67646 · 64644/67281 · 18888
- [ ] Heat11 `Green_Slime01` — 59206/59785 · 59353/60109 · 18321

## Liquids

- [ ] Liquids01 `Water01Blue02` — 121169/120961 · 121164/120975 · 3385
- [ ] Liquids02 `Water01Blue03` — 80826/125628 · 80812/125631 · 3377
- [ ] Liquids03 `Water01Blue06` — 117643/116528 · 117628/116513 · 3272
- [ ] Liquids04 `Water02Green04` — 125620/125256 · 125615/125253 · 3368
- [ ] Liquids05 `Water02Green05` — 102125/125306 · 101904/125292 · 3396
- [ ] Liquids06 `Water03Yellow01` — 105001/106592 · 104591/106528 · 3345
- [ ] Liquids07 `CapsulaWaterGreen01` — 92886/83083 · 92795/83028 · 2514

## Displays

- [ ] Displays01 `MonitorN01` — 79892/80895 · 79849/80891 · 52883
- [ ] Displays02 `LightingN11` — 78857/80683 · 78845/80599 · 47824
- [ ] Displays03 `LightingN18` — 60581/67942 · 60555/67936 · 25900
- [ ] Displays04 `LightingN19` — 40162/48462 · 40162/48462 · 24688
- [ ] Displays05 `LightingN20` — 45697/54130 · 45656/54066 · 24905
- [ ] Displays06 `LightingN25` — 89783/92416 · 89763/92352 · 52705
- [ ] Displays07 `Mcrystal` — 60265/63853 · 60289/63882 · 36494

## Acid

- [ ] Acid01 `Acid1` — 54207/53898 · 49527/49389 · 15603
- [ ] Acid02 `LavaRed02` — 58731/60250 · 58168/59884 · 16345
- [ ] Acid03 `LavaRed03` — 53076/53012 · 53089/53017 · 14952

## Pools

- [ ] Pools01 `Water01Blue04` — 107193/107105 · 107182/107096 · 3175
- [ ] Pools02 `Water01Blue05` — 116168/124020 · 116125/124013 · 3380
- [ ] Pools03 `Water01Blue07` — 80114/98722 · 80082/98701 · 3256
- [ ] Pools04 `Water02Green02` — 114120/114449 · 114120/114435 · 3271
- [ ] Pools05 `Water02Green03` — 125425/125286 · 125345/125190 · 3397
- [ ] Pools06 `Water02Green06` — 112790/112983 · 112462/112765 · 3108
- [ ] Pools07 `BloodRed01` — 102850/96937 · 102679/96804 · 3268

## LiquidFog

- [ ] LiquidFog01 `FogLavaRed01` — 202242/201952 · 200969/200659 · 57117
- [ ] LiquidFog02 `FogLavaRed02` — 206683/206368 · 192596/191181 · 46288
- [ ] LiquidFog03 `FogLavaGreen01` — 109722/109606 · 105814/103060 · 20787
- [ ] LiquidFog04 `FogLavaGreen02` — 229440/228895 · 229440/228787 · 57120
- [ ] LiquidFog05 `FogWater01Blue01` — 230128/229725 · 230128/228986 · 57120
- [ ] LiquidFog06 `FogWater02Green01` — 214087/213810 · 213123/214564 · 57120
- [ ] LiquidFog07 `FogBloodRed01` — 230147/229759 · 230147/229759 · 57120
- [ ] LiquidFog08 `FogWater03Yellow01` — 178131/177958 · 180274/179409 · 57120

## Submerged

- [ ] Submerged01 `Water01Blue01` + `FogWater01Blue01` — 188987/189784 · 185868/184286 · 45641
- [ ] Submerged02 `Water02Green01` + `FogWater02Green01` — 182197/226669 · 180714/225450 · 48357
- [ ] Submerged03 `Water03Yellow01` + `FogWater03Yellow01` — 69765/68546 · 72076/69390 · 6734

## Sparks

- [ ] Sparks01 `Hell01` — 35346/39650 · 35346/39650 · 30909
- [ ] Sparks02 `Hell02` — 31511/34696 · 31511/34696 · 13035
- [ ] Sparks03 `Hell03` — 23684/26268 · 23684/26268 · 11072
- [ ] Sparks04 `Hell04` — 29954/32795 · 29954/32795 · 10965
- [ ] Sparks05 `Hell05` — 46908/52231 · 46908/52231 · 28991
- [ ] Sparks06 `Hell06` — 60533/66489 · 60533/66489 · 36958
- [ ] Sparks07 `Hell07` — 74123/74096 · 74123/74096 · 36243
- [ ] Sparks08 `Hell08` — 78256/76437 · 78256/76437 · 46959
- [ ] Sparks09 `Hell09` — 49792/51828 · 49792/51828 · 21908
- [ ] Sparks10 `Hell10` — 48978/52739 · 48978/52739 · 15393
- [ ] Sparks11 `Hell11` — 66993/68461 · 66993/68461 · 55843
- [ ] Sparks12 `Hell12` — 32903/34390 · 32903/34390 · 6303
- [ ] Sparks13 `Hell13` — 24674/28191 · 24674/28191 · 3775
- [ ] Sparks14 `HellRed02` — 42902/47471 · 42902/47471 · 42733

## Sprays

- [ ] Sprays01 `LabImpact` — 1352/1618 · 1352/1618 · 1532
- [ ] Sprays02 `LabBeam` — 368/409 · 368/409 · 352
- [ ] Sprays03 `Droplets01` — 52/104 · 52/104 · 37

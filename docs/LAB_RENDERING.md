# EffectLab rendering: OG vs ShineNative

**2 of 233 tested bays matched across both saved frames: Materials01 and Materials44.** Five more bays lack
assets. The exhibit crop matched in 81 bays on both backends at both times.
Materials01 now matches through the pistol draw: normalizing packed lighting
colors with a reciprocal and rounding intermediate joint transforms once
cleared the last differences on the gun and glove.

### Single-frame matches

These 17 additional bays matched on both backends for one saved frame.
Their other frame still differs, so the bays remain open below.

- [x] Frame 20: Materials07, 15, 23, 27, 31, 35, 39, 43, 47 and 55.
- [x] Frame 20: Animation02, Animation04, Animation12, Fire01, Gameplay05 and Mirrors07.
- [x] Frame 23: Animation14 `JumpArowN03`.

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
python3 effectlab/suite.py target/lab-check Materials01 Materials44
python3 effectlab/check_full_frame.py target/lab-check Materials01 Materials44
```

**Timing matters.** The checklist compares Native with the original saved
camera and clock traces. A fresh OG run reproduced the Materials01 match.
For Materials44, live20 scene time shifted from 2.038208 to 2.038330 seconds
and live23 from 2.1883545 to 2.1884766. Both backends then differed by one
glove pixel on frame 20 and two on frame 23. The check intentionally fails
on those differences. To compare builds at identical times, keep the first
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
- [ ] Materials02 `BlueCTFFlagN01` — 7600/7588 · 7600/7588 · 0
- [ ] Materials03 `RedBaseN01` — 23504/23418 · 23504/23418 · 16881
- [ ] Materials04 `BlueBaseN01` — 21780/21698 · 21780/21698 · 13487
- [ ] Materials05 `FlowN01` — 6017/5996 · 6017/5996 · 0
- [ ] Materials06 `FlowN02` — 1/1 · 1/1 · 0
- [ ] Materials07 `T00/CLIP` — 0/1 · 0/1 · 0
- [ ] Materials08 `T00/PORTAL` — 1/1 · 1/2 · 0
- [ ] Materials09 `T00/CLGAUGE` — 1/1 · 1/1 · 0
- [ ] Materials10 `ArowN01` — missing asset
- [ ] Materials11 `Nomark01` — missing asset
- [ ] Materials12 `T12/HOLE01A2` — 1/1 · 1/2 · 0
- [ ] Materials13 `T12/HOLE01A3` — 1/1 · 1/1 · 0
- [ ] Materials14 `T12/HOLE01A4` — 1/1 · 1/1 · 0
- [ ] Materials15 `T12/HOLE01A5` — 0/1 · 0/1 · 0
- [ ] Materials16 `T12/HOLE01A6` — 1/1 · 1/1 · 0
- [ ] Materials17 `T12/HOLE01A7` — 1/1 · 1/2 · 0
- [ ] Materials18 `T12/HOLE01A8` — 1/1 · 1/1 · 0
- [ ] Materials19 `T12/HOLE01A9` — 0/1 · 1/1 · 0
- [ ] Materials20 `T12/HOLE01AA` — 1/1 · 1/1 · 0
- [ ] Materials21 `T12/HOLE01AB` — 1/1 · 1/1 · 0
- [ ] Materials22 `T12/HOLE02N1` — 1/1 · 1/1 · 0
- [ ] Materials23 `T12/HOLE02N2` — 0/1 · 0/2 · 0
- [ ] Materials24 `T12/HOLE02N3` — 1/1 · 1/2 · 0
- [ ] Materials25 `T12/HOLE02N4` — 1/1 · 1/1 · 0
- [ ] Materials26 `T12/HOLE02N5` — 1/1 · 1/1 · 0
- [ ] Materials27 `T12/HOLE02N6` — 0/1 · 0/1 · 0
- [ ] Materials28 `T12/HOLE03Y0` — 1/1 · 1/1 · 0
- [ ] Materials29 `T12/HOLE03Y1` — 1/1 · 1/1 · 0
- [ ] Materials30 `T12/HOLE03Y2` — 1/1 · 1/1 · 0
- [ ] Materials31 `T12/HOLE03Y3` — 0/1 · 0/1 · 0
- [ ] Materials32 `T12/HOLE04G0` — 1/1 · 1/1 · 0
- [ ] Materials33 `T12/HOLE04G1` — 1/1 · 1/1 · 0
- [ ] Materials34 `T12/HOLE04G2` — 1/1 · 1/1 · 0
- [ ] Materials35 `T12/HOLE04G3` — 0/1 · 0/1 · 0
- [ ] Materials36 `T12/HOLE05Y0` — 1/1 · 1/1 · 0
- [ ] Materials37 `T12/HOLE05Y1` — 1/1 · 1/1 · 0
- [ ] Materials38 `T12/HOLE05Y2` — 1/1 · 1/1 · 0
- [ ] Materials39 `T12/HOLE05Y3` — 0/1 · 0/1 · 0
- [ ] Materials40 `T12/HOLE05Y4` — 1/2 · 1/2 · 0
- [ ] Materials41 `T12/HOLE05Y5` — 1/2 · 1/2 · 0
- [ ] Materials42 `T12/HOLE05Y6` — 1/2 · 1/2 · 0
- [ ] Materials43 `T12/HOLE06G0` — 0/2 · 0/2 · 0
- [x] Materials44 `T12/HOLE06G1` — 0/0 · 0/0 · 0
- [ ] Materials45 `T12/HOLE06G2` — 2/2 · 2/2 · 0
- [ ] Materials46 `T12/HOLE06G4` — 1/2 · 1/2 · 0
- [ ] Materials47 `T12/HOLE06G5` — 0/2 · 0/2 · 0
- [ ] Materials48 `T12/HOLE06G6` — 1/2 · 1/2 · 0
- [ ] Materials49 `T12/HOLE06G7` — 1/2 · 1/2 · 0
- [ ] Materials50 `T12/HOLE06G8` — 1/2 · 1/2 · 0
- [ ] Materials51 `T12/HOLE06Y3` — missing asset
- [ ] Materials52 `EnvN01` — 2/4 · 2/4 · 0
- [ ] Materials53 `EnvN02` — 5/8 · 5/8 · 5
- [ ] Materials54 `EnvN03` — 3/3 · 3/3 · 0
- [ ] Materials55 `EnvN04` — 0/2 · 0/2 · 0
- [ ] Materials56 `EnvN05` — 1/2 · 1/2 · 0

## Flags

- [ ] Flags01 `FlagPink` — 20/24 · 20/24 · 12
- [ ] Flags02 `FlagPurple` — 16/15 · 16/15 · 8
- [ ] Flags03 `FlagBlue` — 24/26 · 24/26 · 17
- [ ] Flags04 `FlagGreen` — 7/7 · 7/7 · 6
- [ ] Flags05 `FlagYellow` — 20/31 · 20/31 · 11
- [ ] Flags06 `FlagPinkDirt` — 40/50 · 40/50 · 18
- [ ] Flags07 `FlagPurpleDirt` — 29/37 · 29/37 · 26
- [ ] Flags08 `FlagBlueDirt` — 21/23 · 21/24 · 5
- [ ] Flags09 `FlagGreenDirt` — 22/17 · 23/17 · 22
- [ ] Flags10 `FlagYellowDirt` — 17/19 · 18/20 · 0
- [ ] Flags11 `FlagPinkDirtHole` — 42/49 · 43/51 · 21
- [ ] Flags12 `FlagPurpleDirtHole` — 35/33 · 40/40 · 32
- [ ] Flags13 `FlagBlueDirtHole` — 29/32 · 32/36 · 12
- [ ] Flags14 `FlagGreenDirtHole` — 25/22 · 29/34 · 24
- [ ] Flags15 `FlagYellowDirtHole` — 0/2 · 8/8 · 3

## Animation

- [ ] Animation01 `MorphN01` — 12509/12528 · 12509/12528 · 0
- [ ] Animation02 `MorphN02` — 0/28773 · 0/28772 · 26395
- [ ] Animation03 `MorphN03` — 11686/11613 · 11686/11613 · 0
- [ ] Animation04 `MorphN04` — 0/2 · 0/2 · 0
- [ ] Animation05 `MorphN05` — 1348/1313 · 1348/1313 · 0
- [ ] Animation06 `MorphN06` — 3447/3371 · 3447/3373 · 3271
- [ ] Animation07 `MorphN07` — 4339/3967 · 4339/3967 · 0
- [ ] Animation08 `OverFlareN01` — 29873/30944 · 29873/30944 · 16744
- [ ] Animation09 `OverFlareN02` — 28252/27518 · 28252/27518 · 16497
- [ ] Animation10 `OverFlareN03` — missing asset
- [ ] Animation11 `OverFlareN04` — missing asset
- [ ] Animation12 `JumpArowN01` — 0/34159 · 0/34159 · 21963
- [ ] Animation13 `JumpArowN02` — 51727/50488 · 51727/50489 · 23463
- [ ] Animation14 `JumpArowN03` — 53760/0 · 53760/0 · 28564
- [ ] Animation15 `JumpArowN04` — 43291/42431 · 43291/42431 · 23652
- [ ] Animation16 `ScrollN01` — 35946/35929 · 35946/35929 · 9673
- [ ] Animation17 `ScrollN02` — 87403/87463 · 87403/87463 · 55920
- [ ] Animation18 `ScrollN03` — 97364/97279 · 97364/97279 · 49370
- [ ] Animation19 `ScrollN04` — 67111/66592 · 67111/66592 · 35340
- [ ] Animation20 `FA01N01` — 55646/53564 · 55646/53564 · 14965
- [ ] Animation21 `FA01N02` — 57563/56821 · 57563/56823 · 42631
- [ ] Animation22 `FA01N03` — 36687/37325 · 36687/37325 · 12542
- [ ] Animation23 `FA01N04` — 25590/24199 · 25590/24199 · 12834
- [ ] Animation24 `FA01N05` — 28622/27632 · 28622/27632 · 14781
- [ ] Animation25 `FA01N06` — 26997/28215 · 26998/28215 · 20419

## Water

- [ ] Water01 `Water01Blue01` — 119470/119385 · 119440/119362 · 3366
- [ ] Water02 `Water01Blue08` — 91213/88422 · 91187/88410 · 2538
- [ ] Water03 `Water02Green01` — 89858/87576 · 89707/87554 · 3203
- [ ] Water04 `PoolN01` — 3020/3347 · 2944/3306 · 86

## Fire

- [ ] Fire01 `FireN01` — 0/2 · 0/2 · 0
- [ ] Fire02 `FireN02` — 10735/10630 · 10735/10630 · 0
- [ ] Fire03 `FireN03` — 49085/48853 · 49085/48853 · 23234
- [ ] Fire04 `FireN04` — 48032/48589 · 48032/48589 · 30789
- [ ] Fire05 `FireN05` — 55540/58831 · 55540/58831 · 27419
- [ ] Fire06 `FireN06` — 47680/107606 · 47680/107606 · 54521
- [ ] Fire07 `FireN07` — 96724/43300 · 96724/43300 · 52221
- [ ] Fire08 `FireN08` — 97800/96163 · 97800/96164 · 49687
- [ ] Fire09 `FireN09` — 83236/83695 · 83236/83695 · 31888
- [ ] Fire10 `FireBlue` — 60651/64229 · 60651/64229 · 48535
- [ ] Fire11 `HotMetalN01` — 66821/66468 · 66821/66469 · 16482
- [ ] Fire12 `TeslaN01` — 83050/84884 · 83050/84884 · 55920
- [ ] Fire13 `Tesla1` — 71993/59404 · 71993/59404 · 28911
- [ ] Fire14 `Tesla2` — 62859/46662 · 62859/46662 · 30054
- [ ] Fire15 `Tesla3` — 73374/88402 · 73374/88402 · 41222
- [ ] Fire16 `Tesla4` — 92169/77273 · 92169/77273 · 40789
- [ ] Fire17 `LightingN01` — 69782/68647 · 69782/68647 · 48240

## Lighting

- [ ] Lighting01 `LampFlareN01` — 1473/1492 · 1474/1491 · 1488
- [ ] Lighting02 `colored` — 106/2 · 106/2 · 0
- [ ] Lighting03 `style` — 103/3 · 103/3 · 23

## Mirrors

- [ ] Mirrors01 `PortalN01` — 1/1 · 1/1 · 0
- [ ] Mirrors02 `TlN01` — 4/4 · 4/4 · 0
- [ ] Mirrors03 `TlN02` — 1/2 · 1/2 · 0
- [ ] Mirrors04 `TlN03` — 1/2 · 1/2 · 0
- [ ] Mirrors05 `TlN04` — 1/2 · 1/2 · 0
- [ ] Mirrors06 `TlN05` — 1/2 · 1/2 · 0
- [ ] Mirrors07 `TlN07` — 0/2 · 0/2 · 0
- [ ] Mirrors08 `TlN08` — 1/2 · 1/2 · 0
- [ ] Mirrors09 `MirrorN01` — 23436/23377 · 23436/23377 · 683
- [ ] Mirrors10 `MirrorN02` — 52075/52204 · 52075/52205 · 48885
- [ ] Mirrors11 `MirrorN03` — 23342/23330 · 23342/23330 · 683

## Atmosphere

- [ ] Atmosphere01 `NightBlueLi` — 66878/67201 · 66878/67202 · 53046
- [ ] Atmosphere02 `DayBlue` — 73385/73726 · 73385/73725 · 55962
- [ ] Atmosphere03 `FogN01` — 92848/92923 · 92848/92925 · 1
- [ ] Atmosphere04 `FogN02` — 175466/175354 · 175466/175355 · 57120
- [ ] Atmosphere05 `FogN03` — 39136/40004 · 42448/42294 · 0
- [ ] Atmosphere06 `FogN04` — 43871/43644 · 28969/24700 · 6428
- [ ] Atmosphere07 `FogN05` — 178840/178733 · 4886/4609 · 57120
- [ ] Atmosphere08 `FogN06` — 33388/33449 · 10748/10850 · 0
- [ ] Atmosphere09 `FogN07` — 22973/22968 · 22973/22968 · 216
- [ ] Atmosphere10 `FogN08` — 154873/154906 · 154872/154906 · 22432
- [ ] Atmosphere11 `FogN09` — 179972/179835 · 179972/179836 · 57120
- [ ] Atmosphere12 `FogN10` — 50382/50357 · 49445/49586 · 1
- [ ] Atmosphere13 `FogN11` — 18019/18114 · 16577/17037 · 3891
- [ ] Atmosphere14 `FogN12` — 35168/34956 · 34759/31934 · 267
- [ ] Atmosphere15 `FogN13` — 205338/205119 · 205338/205112 · 57120
- [ ] Atmosphere16 `FogN50` — 218148/213557 · 217470/213461 · 57111
- [ ] Atmosphere17 `FogN51` — 176567/176146 · 28803/28156 · 57120
- [ ] Atmosphere18 `FogN52` — 34116/33929 · 33071/33051 · 0

## Particles

- [ ] Particles01 `SparkN01` — 65/79 · 65/79 · 78
- [ ] Particles02 `SparkN02` — 56/71 · 56/71 · 70
- [ ] Particles03 `SparkN03` — 3835/3340 · 3835/3340 · 42
- [ ] Particles04 `RainN01` — 19291/18010 · 19291/18010 · 10898
- [ ] Particles05 `SmokeN01` — 4410/4322 · 4410/4322 · 659
- [ ] Particles06 `BubbleN01` — 27169/30283 · 27169/30283 · 11538
- [ ] Particles07 `SnowN01` — 43177/49017 · 43177/49017 · 8484
- [ ] Particles08 `SnowN02` — 37590/40038 · 37590/40038 · 12581

## Interactive

- [ ] Interactive01 `button` — 5711/6795 · 5711/6795 · 4650
- [ ] Interactive02 `door` — 4326/4348 · 4326/4348 · 0
- [ ] Interactive03 `lift` — 26267/26471 · 26267/26471 · 0
- [ ] Interactive04 `breakable` — 4327/4349 · 4327/4349 · 0
- [ ] Interactive05 `trigger` — 1/1 · 1/1 · 0

## Physics

- [ ] Physics01 `ladder` — 0/1 · 1/1 · 0
- [ ] Physics02 `playerclip` — 37923/38011 · 37365/37516 · 0
- [ ] Physics03 `swim` — 249138/249551 · 248689/249217 · 55309
- [ ] Physics04 `jump` — 37874/36678 · 37557/36118 · 0

## Gameplay

- [ ] Gameplay01 `item_health` — 282/1 · 282/1 · 0
- [ ] Gameplay02 `weapon_shotgun` — 5083/5228 · 5083/5228 · 2610
- [ ] Gameplay03 `teleport` — 389/1327 · 389/1328 · 0
- [ ] Gameplay04 `destination` — 1/1 · 1/1 · 0
- [ ] Gameplay05 `spawn` — 0/1 · 0/1 · 0

## Floors

- [ ] Floors01 `Hell05_purple` — 50365/54461 · 50365/54461 · 17741
- [ ] Floors02 `LavaRed01` — 45360/43288 · 45220/43270 · 13114
- [ ] Floors03 `FireCtfBlueN01` — 46285/49466 · 46286/49466 · 13044
- [ ] Floors04 `FireCtfRedN01` — 39195/44596 · 39195/44596 · 13923

## Heat

- [ ] Heat01 `Hell11` — 64942/65438 · 64942/65439 · 20950
- [ ] Heat02 `Hell13` — 10130/10675 · 10130/10675 · 105
- [ ] Heat03 `Hell03` — 14359/15349 · 14359/15349 · 6943
- [ ] Heat04 `Hell10` — 11485/11446 · 11485/11446 · 171
- [ ] Heat05 `HellBlue01` — 72465/72704 · 72465/72705 · 20937
- [ ] Heat06 `HellGreen01` — 73547/74823 · 73547/74823 · 20701
- [ ] Heat07 `HellOrange01` — 72770/74655 · 72771/74655 · 20237
- [ ] Heat08 `HellRed01` — 75192/75538 · 75195/75542 · 20868
- [ ] Heat09 `LavaGreen01` — 74274/74409 · 74208/74440 · 20700
- [ ] Heat10 `LavaRed04` — 65030/67647 · 64645/67282 · 18888
- [ ] Heat11 `Green_Slime01` — 59207/59786 · 59354/60110 · 18321

## Liquids

- [ ] Liquids01 `Water01Blue02` — 121169/120962 · 121164/120977 · 3385
- [ ] Liquids02 `Water01Blue03` — 80827/125629 · 80813/125632 · 3377
- [ ] Liquids03 `Water01Blue06` — 117644/116529 · 117629/116514 · 3272
- [ ] Liquids04 `Water02Green04` — 125621/125257 · 125616/125254 · 3368
- [ ] Liquids05 `Water02Green05` — 102125/125307 · 101904/125293 · 3396
- [ ] Liquids06 `Water03Yellow01` — 105002/106593 · 104592/106528 · 3345
- [ ] Liquids07 `CapsulaWaterGreen01` — 92887/83084 · 92796/83029 · 2514

## Displays

- [ ] Displays01 `MonitorN01` — 79893/80896 · 79850/80892 · 52883
- [ ] Displays02 `LightingN11` — 78857/80684 · 78845/80600 · 47824
- [ ] Displays03 `LightingN18` — 60582/67943 · 60556/67937 · 25900
- [ ] Displays04 `LightingN19` — 40163/48463 · 40163/48463 · 24688
- [ ] Displays05 `LightingN20` — 45698/54131 · 45686/54067 · 24905
- [ ] Displays06 `LightingN25` — 89783/92418 · 89734/92354 · 52705
- [ ] Displays07 `Mcrystal` — 60266/63854 · 60290/63883 · 36494

## Acid

- [ ] Acid01 `Acid1` — 54208/53899 · 49529/49390 · 15603
- [ ] Acid02 `LavaRed02` — 58732/60251 · 58169/59885 · 16345
- [ ] Acid03 `LavaRed03` — 53076/53013 · 53089/53018 · 14952

## Pools

- [ ] Pools01 `Water01Blue04` — 107194/107106 · 107183/107097 · 3175
- [ ] Pools02 `Water01Blue05` — 116169/124021 · 116126/124014 · 3380
- [ ] Pools03 `Water01Blue07` — 80115/98723 · 80083/98702 · 3256
- [ ] Pools04 `Water02Green02` — 114120/114450 · 114120/114436 · 3271
- [ ] Pools05 `Water02Green03` — 125426/125287 · 125346/125191 · 3397
- [ ] Pools06 `Water02Green06` — 112791/112984 · 112463/112766 · 3108
- [ ] Pools07 `BloodRed01` — 102851/96938 · 102680/96805 · 3268

## LiquidFog

- [ ] LiquidFog01 `FogLavaRed01` — 202242/201953 · 200969/200660 · 57117
- [ ] LiquidFog02 `FogLavaRed02` — 206684/206369 · 192597/191182 · 46288
- [ ] LiquidFog03 `FogLavaGreen01` — 109723/109607 · 105815/103062 · 20787
- [ ] LiquidFog04 `FogLavaGreen02` — 229441/228896 · 229441/228788 · 57120
- [ ] LiquidFog05 `FogWater01Blue01` — 230128/229726 · 230128/228987 · 57120
- [ ] LiquidFog06 `FogWater02Green01` — 214088/213811 · 213124/214565 · 57120
- [ ] LiquidFog07 `FogBloodRed01` — 230148/229760 · 230148/229760 · 57120
- [ ] LiquidFog08 `FogWater03Yellow01` — 178132/177959 · 180275/179410 · 57120

## Submerged

- [ ] Submerged01 `Water01Blue01` + `FogWater01Blue01` — 188987/189784 · 185868/184286 · 45641
- [ ] Submerged02 `Water02Green01` + `FogWater02Green01` — 182197/226669 · 180714/225450 · 48357
- [ ] Submerged03 `Water03Yellow01` + `FogWater03Yellow01` — 69765/68546 · 72076/69390 · 6734

## Sparks

- [ ] Sparks01 `Hell01` — 35347/39651 · 35348/39651 · 30909
- [ ] Sparks02 `Hell02` — 31511/34697 · 31512/34697 · 13035
- [ ] Sparks03 `Hell03` — 23685/26269 · 23685/26269 · 11072
- [ ] Sparks04 `Hell04` — 29955/32796 · 29955/32796 · 10965
- [ ] Sparks05 `Hell05` — 46909/52232 · 46909/52232 · 28991
- [ ] Sparks06 `Hell06` — 60533/66490 · 60533/66490 · 36958
- [ ] Sparks07 `Hell07` — 74124/74097 · 74124/74098 · 36243
- [ ] Sparks08 `Hell08` — 78256/76438 · 78256/76438 · 46959
- [ ] Sparks09 `Hell09` — 49792/51829 · 49792/51829 · 21908
- [ ] Sparks10 `Hell10` — 48979/52741 · 48979/52741 · 15393
- [ ] Sparks11 `Hell11` — 66993/68463 · 66994/68463 · 55843
- [ ] Sparks12 `Hell12` — 32904/34392 · 32904/34392 · 6303
- [ ] Sparks13 `Hell13` — 24675/28193 · 24675/28193 · 3775
- [ ] Sparks14 `HellRed02` — 42903/47473 · 42903/47473 · 42733

## Sprays

- [ ] Sprays01 `LabImpact` — 1353/1620 · 1353/1620 · 1532
- [ ] Sprays02 `LabBeam` — 370/409 · 370/409 · 352
- [ ] Sprays03 `Droplets01` — 53/105 · 53/105 · 37

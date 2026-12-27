# EffectLab rendering: OG vs ShineNative

**20 of 233 tested bays matched across both saved frames.** Five more bays
lack assets. The exhibit crop matched in 81 bays on both backends at both times.
The glove uses the affine inverse from RendOGL's `0x20002230` and rounds
joint and seam transforms once per output coordinate. Compared with `e3af0bb9`,
171 bays improved, 49 tied and 13 gained one differing pixel per backend
on frame 23, counting both frames together.

### Single-frame matches

These 42 additional bays matched on both backends for one saved frame.
Their other frame still differs, so the bays remain open below.

- [x] Frame 20: Materials06, 08–09, 12–13, 16–17, 20–21, 23–25, 28–29,
  32–33, 36–37, 40–43, 46–50 and 55–56.
- [x] Frame 20: Animation02, Animation12, Mirrors01 and Mirrors03–08.
- [x] Frame 23: Materials19, Animation14, Physics01 and Gameplay01.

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
and live23 from 2.1883545 to 2.1884766. Both backends then matched frame 20
and differed by one pixel on frame 23. The check intentionally fails
on that difference. To compare builds at identical times, keep the first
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
- [ ] Materials02 `BlueCTFFlagN01` — 7598/7589 · 7598/7589 · 0
- [ ] Materials03 `RedBaseN01` — 23502/23418 · 23502/23418 · 16881
- [ ] Materials04 `BlueBaseN01` — 21779/21698 · 21779/21698 · 13487
- [ ] Materials05 `FlowN01` — 6016/5996 · 6016/5996 · 0
- [ ] Materials06 `FlowN02` — 0/1 · 0/1 · 0
- [x] Materials07 `T00/CLIP` — 0/0 · 0/0 · 0
- [ ] Materials08 `T00/PORTAL` — 0/1 · 0/2 · 0
- [ ] Materials09 `T00/CLGAUGE` — 0/1 · 0/1 · 0
- [ ] Materials10 `ArowN01` — missing asset
- [ ] Materials11 `Nomark01` — missing asset
- [ ] Materials12 `T12/HOLE01A2` — 0/1 · 0/2 · 0
- [ ] Materials13 `T12/HOLE01A3` — 0/1 · 0/1 · 0
- [x] Materials14 `T12/HOLE01A4` — 0/0 · 0/0 · 0
- [x] Materials15 `T12/HOLE01A5` — 0/0 · 0/0 · 0
- [ ] Materials16 `T12/HOLE01A6` — 0/1 · 0/1 · 0
- [ ] Materials17 `T12/HOLE01A7` — 0/1 · 0/2 · 0
- [x] Materials18 `T12/HOLE01A8` — 0/0 · 0/0 · 0
- [ ] Materials19 `T12/HOLE01A9` — 0/0 · 1/0 · 0
- [ ] Materials20 `T12/HOLE01AA` — 0/1 · 0/1 · 0
- [ ] Materials21 `T12/HOLE01AB` — 0/1 · 0/1 · 0
- [x] Materials22 `T12/HOLE02N1` — 0/0 · 0/0 · 0
- [ ] Materials23 `T12/HOLE02N2` — 0/0 · 0/1 · 0
- [ ] Materials24 `T12/HOLE02N3` — 0/1 · 0/2 · 0
- [ ] Materials25 `T12/HOLE02N4` — 0/1 · 0/1 · 0
- [x] Materials26 `T12/HOLE02N5` — 0/0 · 0/0 · 0
- [x] Materials27 `T12/HOLE02N6` — 0/0 · 0/0 · 0
- [ ] Materials28 `T12/HOLE03Y0` — 0/1 · 0/1 · 0
- [ ] Materials29 `T12/HOLE03Y1` — 0/1 · 0/1 · 0
- [x] Materials30 `T12/HOLE03Y2` — 0/0 · 0/0 · 0
- [x] Materials31 `T12/HOLE03Y3` — 0/0 · 0/0 · 0
- [ ] Materials32 `T12/HOLE04G0` — 0/1 · 0/1 · 0
- [ ] Materials33 `T12/HOLE04G1` — 0/1 · 0/1 · 0
- [x] Materials34 `T12/HOLE04G2` — 0/0 · 0/0 · 0
- [x] Materials35 `T12/HOLE04G3` — 0/0 · 0/0 · 0
- [ ] Materials36 `T12/HOLE05Y0` — 0/1 · 0/1 · 0
- [ ] Materials37 `T12/HOLE05Y1` — 0/1 · 0/1 · 0
- [x] Materials38 `T12/HOLE05Y2` — 0/0 · 0/0 · 0
- [x] Materials39 `T12/HOLE05Y3` — 0/0 · 0/0 · 0
- [ ] Materials40 `T12/HOLE05Y4` — 0/1 · 0/1 · 0
- [ ] Materials41 `T12/HOLE05Y5` — 0/1 · 0/1 · 0
- [ ] Materials42 `T12/HOLE05Y6` — 0/1 · 0/1 · 0
- [ ] Materials43 `T12/HOLE06G0` — 0/1 · 0/1 · 0
- [x] Materials44 `T12/HOLE06G1` — 0/0 · 0/0 · 0
- [ ] Materials45 `T12/HOLE06G2` — 1/1 · 1/1 · 0
- [ ] Materials46 `T12/HOLE06G4` — 0/1 · 0/1 · 0
- [ ] Materials47 `T12/HOLE06G5` — 0/1 · 0/1 · 0
- [ ] Materials48 `T12/HOLE06G6` — 0/1 · 0/1 · 0
- [ ] Materials49 `T12/HOLE06G7` — 0/1 · 0/1 · 0
- [ ] Materials50 `T12/HOLE06G8` — 0/1 · 0/1 · 0
- [ ] Materials51 `T12/HOLE06Y3` — missing asset
- [ ] Materials52 `EnvN01` — 1/3 · 1/3 · 0
- [ ] Materials53 `EnvN02` — 4/7 · 4/7 · 5
- [ ] Materials54 `EnvN03` — 2/2 · 2/2 · 0
- [ ] Materials55 `EnvN04` — 0/1 · 0/1 · 0
- [ ] Materials56 `EnvN05` — 0/1 · 0/1 · 0

## Flags

- [ ] Flags01 `FlagPink` — 19/23 · 19/23 · 12
- [ ] Flags02 `FlagPurple` — 15/14 · 15/14 · 8
- [ ] Flags03 `FlagBlue` — 24/25 · 24/25 · 17
- [ ] Flags04 `FlagGreen` — 6/6 · 6/6 · 6
- [ ] Flags05 `FlagYellow` — 19/30 · 19/30 · 11
- [ ] Flags06 `FlagPinkDirt` — 39/49 · 39/49 · 18
- [ ] Flags07 `FlagPurpleDirt` — 29/35 · 29/35 · 26
- [ ] Flags08 `FlagBlueDirt` — 21/22 · 21/23 · 5
- [ ] Flags09 `FlagGreenDirt` — 22/15 · 23/15 · 22
- [ ] Flags10 `FlagYellowDirt` — 17/17 · 18/18 · 0
- [ ] Flags11 `FlagPinkDirtHole` — 42/47 · 43/49 · 21
- [ ] Flags12 `FlagPurpleDirtHole` — 35/32 · 40/39 · 32
- [ ] Flags13 `FlagBlueDirtHole` — 29/30 · 32/34 · 12
- [ ] Flags14 `FlagGreenDirtHole` — 25/20 · 29/32 · 24
- [ ] Flags15 `FlagYellowDirtHole` — 0/0 · 8/6 · 3

## Animation

- [ ] Animation01 `MorphN01` — 12509/12527 · 12509/12527 · 0
- [ ] Animation02 `MorphN02` — 0/28771 · 0/28770 · 26395
- [ ] Animation03 `MorphN03` — 11686/11611 · 11686/11611 · 0
- [x] Animation04 `MorphN04` — 0/0 · 0/0 · 0
- [ ] Animation05 `MorphN05` — 1348/1312 · 1348/1312 · 0
- [ ] Animation06 `MorphN06` — 3447/3369 · 3447/3371 · 3271
- [ ] Animation07 `MorphN07` — 4339/3965 · 4339/3965 · 0
- [ ] Animation08 `OverFlareN01` — 29873/30942 · 29873/30942 · 16744
- [ ] Animation09 `OverFlareN02` — 28252/27517 · 28252/27517 · 16497
- [ ] Animation10 `OverFlareN03` — missing asset
- [ ] Animation11 `OverFlareN04` — missing asset
- [ ] Animation12 `JumpArowN01` — 0/34158 · 0/34158 · 21963
- [ ] Animation13 `JumpArowN02` — 51727/50488 · 51727/50489 · 23463
- [ ] Animation14 `JumpArowN03` — 53760/0 · 53760/0 · 28564
- [ ] Animation15 `JumpArowN04` — 43291/42431 · 43291/42431 · 23652
- [ ] Animation16 `ScrollN01` — 35946/35929 · 35946/35929 · 9673
- [ ] Animation17 `ScrollN02` — 87403/87463 · 87403/87463 · 55920
- [ ] Animation18 `ScrollN03` — 97364/97278 · 97364/97278 · 49370
- [ ] Animation19 `ScrollN04` — 67111/66591 · 67111/66591 · 35340
- [ ] Animation20 `FA01N01` — 55646/53563 · 55646/53563 · 14965
- [ ] Animation21 `FA01N02` — 57563/56820 · 57563/56822 · 42631
- [ ] Animation22 `FA01N03` — 36687/37323 · 36687/37323 · 12542
- [ ] Animation23 `FA01N04` — 25590/24197 · 25590/24197 · 12834
- [ ] Animation24 `FA01N05` — 28622/27630 · 28622/27630 · 14781
- [ ] Animation25 `FA01N06` — 26997/28214 · 26998/28214 · 20419

## Water

- [ ] Water01 `Water01Blue01` — 119470/119383 · 119440/119360 · 3366
- [ ] Water02 `Water01Blue08` — 91213/88420 · 91187/88408 · 2538
- [ ] Water03 `Water02Green01` — 89858/87574 · 89707/87552 · 3203
- [ ] Water04 `PoolN01` — 3020/3346 · 2944/3305 · 86

## Fire

- [x] Fire01 `FireN01` — 0/0 · 0/0 · 0
- [ ] Fire02 `FireN02` — 10735/10628 · 10735/10628 · 0
- [ ] Fire03 `FireN03` — 49085/48851 · 49085/48851 · 23234
- [ ] Fire04 `FireN04` — 48032/48588 · 48032/48588 · 30789
- [ ] Fire05 `FireN05` — 55540/58831 · 55540/58831 · 27419
- [ ] Fire06 `FireN06` — 47680/107604 · 47680/107604 · 54521
- [ ] Fire07 `FireN07` — 96724/43298 · 96724/43298 · 52221
- [ ] Fire08 `FireN08` — 97800/96162 · 97800/96163 · 49687
- [ ] Fire09 `FireN09` — 83236/83693 · 83236/83693 · 31888
- [ ] Fire10 `FireBlue` — 60650/64228 · 60650/64228 · 48535
- [ ] Fire11 `HotMetalN01` — 66821/66467 · 66821/66468 · 16482
- [ ] Fire12 `TeslaN01` — 83049/84883 · 83049/84883 · 55920
- [ ] Fire13 `Tesla1` — 71992/59403 · 71992/59403 · 28911
- [ ] Fire14 `Tesla2` — 62858/46661 · 62858/46661 · 30054
- [ ] Fire15 `Tesla3` — 73374/88401 · 73374/88401 · 41222
- [ ] Fire16 `Tesla4` — 92168/77271 · 92168/77271 · 40789
- [ ] Fire17 `LightingN01` — 69782/68646 · 69782/68646 · 48240

## Lighting

- [ ] Lighting01 `LampFlareN01` — 1473/1490 · 1474/1489 · 1488
- [ ] Lighting02 `colored` — 106/1 · 106/1 · 0
- [ ] Lighting03 `style` — 103/1 · 103/1 · 23

## Mirrors

- [ ] Mirrors01 `PortalN01` — 0/1 · 0/1 · 0
- [ ] Mirrors02 `TlN01` — 3/3 · 3/3 · 0
- [ ] Mirrors03 `TlN02` — 0/1 · 0/1 · 0
- [ ] Mirrors04 `TlN03` — 0/1 · 0/1 · 0
- [ ] Mirrors05 `TlN04` — 0/1 · 0/1 · 0
- [ ] Mirrors06 `TlN05` — 0/1 · 0/1 · 0
- [ ] Mirrors07 `TlN07` — 0/1 · 0/1 · 0
- [ ] Mirrors08 `TlN08` — 0/1 · 0/1 · 0
- [ ] Mirrors09 `MirrorN01` — 23435/23376 · 23435/23376 · 683
- [ ] Mirrors10 `MirrorN02` — 52074/52203 · 52074/52204 · 48885
- [ ] Mirrors11 `MirrorN03` — 23342/23329 · 23342/23329 · 683

## Atmosphere

- [ ] Atmosphere01 `NightBlueLi` — 66877/67200 · 66877/67201 · 53046
- [ ] Atmosphere02 `DayBlue` — 73384/73726 · 73384/73725 · 55962
- [ ] Atmosphere03 `FogN01` — 92847/92922 · 92847/92924 · 1
- [ ] Atmosphere04 `FogN02` — 175466/175353 · 175466/175354 · 57120
- [ ] Atmosphere05 `FogN03` — 39135/40004 · 42447/42294 · 0
- [ ] Atmosphere06 `FogN04` — 43870/43644 · 28968/24700 · 6428
- [ ] Atmosphere07 `FogN05` — 178839/178732 · 4885/4608 · 57120
- [ ] Atmosphere08 `FogN06` — 33388/33448 · 10748/10849 · 0
- [ ] Atmosphere09 `FogN07` — 22972/22968 · 22972/22968 · 216
- [ ] Atmosphere10 `FogN08` — 154872/154906 · 154871/154906 · 22432
- [ ] Atmosphere11 `FogN09` — 179971/179834 · 179971/179835 · 57120
- [ ] Atmosphere12 `FogN10` — 50382/50356 · 49445/49585 · 1
- [ ] Atmosphere13 `FogN11` — 18018/18114 · 16576/17037 · 3891
- [ ] Atmosphere14 `FogN12` — 35167/34956 · 34758/31934 · 267
- [ ] Atmosphere15 `FogN13` — 205337/205118 · 205337/205111 · 57120
- [ ] Atmosphere16 `FogN50` — 218148/213556 · 217470/213460 · 57111
- [ ] Atmosphere17 `FogN51` — 176567/176146 · 28803/28156 · 57120
- [ ] Atmosphere18 `FogN52` — 34115/33929 · 33070/33051 · 0

## Particles

- [ ] Particles01 `SparkN01` — 64/78 · 64/78 · 78
- [ ] Particles02 `SparkN02` — 56/70 · 56/70 · 70
- [ ] Particles03 `SparkN03` — 3834/3340 · 3834/3340 · 42
- [ ] Particles04 `RainN01` — 19290/18010 · 19290/18010 · 10898
- [ ] Particles05 `SmokeN01` — 4409/4321 · 4409/4321 · 659
- [ ] Particles06 `BubbleN01` — 27169/30282 · 27169/30282 · 11538
- [ ] Particles07 `SnowN01` — 43176/49017 · 43176/49017 · 8484
- [ ] Particles08 `SnowN02` — 37589/40038 · 37589/40038 · 12581

## Interactive

- [ ] Interactive01 `button` — 5710/6794 · 5710/6794 · 4650
- [ ] Interactive02 `door` — 4326/4347 · 4326/4347 · 0
- [ ] Interactive03 `lift` — 26266/26471 · 26266/26471 · 0
- [ ] Interactive04 `breakable` — 4326/4349 · 4326/4349 · 0
- [x] Interactive05 `trigger` — 0/0 · 0/0 · 0

## Physics

- [ ] Physics01 `ladder` — 0/0 · 1/0 · 0
- [ ] Physics02 `playerclip` — 37922/38011 · 37364/37516 · 0
- [ ] Physics03 `swim` — 249137/249551 · 248688/249217 · 55309
- [ ] Physics04 `jump` — 37873/36677 · 37556/36117 · 0

## Gameplay

- [ ] Gameplay01 `item_health` — 282/0 · 282/0 · 0
- [ ] Gameplay02 `weapon_shotgun` — 5082/5228 · 5082/5228 · 2610
- [ ] Gameplay03 `teleport` — 388/1327 · 388/1328 · 0
- [x] Gameplay04 `destination` — 0/0 · 0/0 · 0
- [x] Gameplay05 `spawn` — 0/0 · 0/0 · 0

## Floors

- [ ] Floors01 `Hell05_purple` — 50364/54461 · 50364/54461 · 17741
- [ ] Floors02 `LavaRed01` — 45359/43288 · 45219/43270 · 13114
- [ ] Floors03 `FireCtfBlueN01` — 46284/49465 · 46285/49465 · 13044
- [ ] Floors04 `FireCtfRedN01` — 39195/44595 · 39195/44595 · 13923

## Heat

- [ ] Heat01 `Hell11` — 64941/65438 · 64941/65439 · 20950
- [ ] Heat02 `Hell13` — 10129/10675 · 10129/10675 · 105
- [ ] Heat03 `Hell03` — 14358/15348 · 14358/15348 · 6943
- [ ] Heat04 `Hell10` — 11485/11445 · 11485/11445 · 171
- [ ] Heat05 `HellBlue01` — 72464/72705 · 72464/72706 · 20937
- [ ] Heat06 `HellGreen01` — 73546/74824 · 73546/74824 · 20701
- [ ] Heat07 `HellOrange01` — 72769/74656 · 72770/74656 · 20237
- [ ] Heat08 `HellRed01` — 75192/75539 · 75195/75543 · 20868
- [ ] Heat09 `LavaGreen01` — 74273/74410 · 74207/74441 · 20700
- [ ] Heat10 `LavaRed04` — 65029/67648 · 64644/67283 · 18888
- [ ] Heat11 `Green_Slime01` — 59206/59787 · 59353/60111 · 18321

## Liquids

- [ ] Liquids01 `Water01Blue02` — 121169/120963 · 121164/120978 · 3385
- [ ] Liquids02 `Water01Blue03` — 80826/125630 · 80812/125633 · 3377
- [ ] Liquids03 `Water01Blue06` — 117643/116530 · 117628/116515 · 3272
- [ ] Liquids04 `Water02Green04` — 125620/125258 · 125615/125255 · 3368
- [ ] Liquids05 `Water02Green05` — 102125/125308 · 101904/125294 · 3396
- [ ] Liquids06 `Water03Yellow01` — 105001/106594 · 104591/106529 · 3345
- [ ] Liquids07 `CapsulaWaterGreen01` — 92886/83085 · 92795/83030 · 2514

## Displays

- [ ] Displays01 `MonitorN01` — 79892/80897 · 79849/80893 · 52883
- [ ] Displays02 `LightingN11` — 78857/80685 · 78845/80601 · 47824
- [ ] Displays03 `LightingN18` — 60581/67944 · 60555/67938 · 25900
- [ ] Displays04 `LightingN19` — 40162/48464 · 40162/48464 · 24688
- [ ] Displays05 `LightingN20` — 45697/54132 · 45685/54068 · 24905
- [ ] Displays06 `LightingN25` — 89783/92419 · 89734/92355 · 52705
- [ ] Displays07 `Mcrystal` — 60265/63855 · 60289/63884 · 36494

## Acid

- [ ] Acid01 `Acid1` — 54207/53900 · 49528/49391 · 15603
- [ ] Acid02 `LavaRed02` — 58731/60252 · 58168/59886 · 16345
- [ ] Acid03 `LavaRed03` — 53076/53014 · 53089/53019 · 14952

## Pools

- [ ] Pools01 `Water01Blue04` — 107193/107107 · 107182/107098 · 3175
- [ ] Pools02 `Water01Blue05` — 116168/124022 · 116125/124015 · 3380
- [ ] Pools03 `Water01Blue07` — 80114/98724 · 80082/98703 · 3256
- [ ] Pools04 `Water02Green02` — 114120/114451 · 114120/114437 · 3271
- [ ] Pools05 `Water02Green03` — 125425/125288 · 125345/125192 · 3397
- [ ] Pools06 `Water02Green06` — 112790/112985 · 112462/112767 · 3108
- [ ] Pools07 `BloodRed01` — 102850/96939 · 102679/96806 · 3268

## LiquidFog

- [ ] LiquidFog01 `FogLavaRed01` — 202242/201954 · 200969/200661 · 57117
- [ ] LiquidFog02 `FogLavaRed02` — 206683/206370 · 192596/191183 · 46288
- [ ] LiquidFog03 `FogLavaGreen01` — 109722/109608 · 105814/103063 · 20787
- [ ] LiquidFog04 `FogLavaGreen02` — 229440/228897 · 229440/228789 · 57120
- [ ] LiquidFog05 `FogWater01Blue01` — 230128/229727 · 230128/228988 · 57120
- [ ] LiquidFog06 `FogWater02Green01` — 214087/213812 · 213123/214566 · 57120
- [ ] LiquidFog07 `FogBloodRed01` — 230147/229761 · 230147/229761 · 57120
- [ ] LiquidFog08 `FogWater03Yellow01` — 178131/177960 · 180274/179411 · 57120

## Submerged

- [ ] Submerged01 `Water01Blue01` + `FogWater01Blue01` — 188987/189784 · 185868/184286 · 45641
- [ ] Submerged02 `Water02Green01` + `FogWater02Green01` — 182197/226669 · 180714/225450 · 48357
- [ ] Submerged03 `Water03Yellow01` + `FogWater03Yellow01` — 69765/68546 · 72076/69390 · 6734

## Sparks

- [ ] Sparks01 `Hell01` — 35346/39652 · 35347/39652 · 30909
- [ ] Sparks02 `Hell02` — 31511/34698 · 31512/34698 · 13035
- [ ] Sparks03 `Hell03` — 23684/26270 · 23684/26270 · 11072
- [ ] Sparks04 `Hell04` — 29954/32797 · 29954/32797 · 10965
- [ ] Sparks05 `Hell05` — 46908/52233 · 46908/52233 · 28991
- [ ] Sparks06 `Hell06` — 60533/66491 · 60533/66491 · 36958
- [ ] Sparks07 `Hell07` — 74123/74098 · 74123/74099 · 36243
- [ ] Sparks08 `Hell08` — 78256/76439 · 78256/76439 · 46959
- [ ] Sparks09 `Hell09` — 49792/51830 · 49792/51830 · 21908
- [ ] Sparks10 `Hell10` — 48978/52741 · 48978/52741 · 15393
- [ ] Sparks11 `Hell11` — 66993/68463 · 66994/68463 · 55843
- [ ] Sparks12 `Hell12` — 32903/34392 · 32903/34392 · 6303
- [ ] Sparks13 `Hell13` — 24674/28193 · 24674/28193 · 3775
- [ ] Sparks14 `HellRed02` — 42902/47472 · 42902/47472 · 42733

## Sprays

- [ ] Sprays01 `LabImpact` — 1352/1620 · 1352/1620 · 1532
- [ ] Sprays02 `LabBeam` — 368/410 · 368/410 · 352
- [ ] Sprays03 `Droplets01` — 52/106 · 52/106 · 37

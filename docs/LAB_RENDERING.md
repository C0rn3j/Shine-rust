# EffectLab rendering: OG vs ShineNative

**1 of 233 tested bays matched across both frames: Materials44.** Five more bays lack
assets. The exhibit crop matched in 81 bays on both backends at both times.
For example, Materials01 had a perfect central crop with just 1–3 changed
pixels elsewhere in each view.

### Single-frame matches

- [x] Animation14 `JumpArowN03`, frame 23 — zero changed pixels on Legacy
  and Modern. Frame 20 differed by 53,762 pixels on each backend,
  so the bay remains open below.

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
python3 effectlab/suite.py target/lab-check Materials44
python3 effectlab/check_full_frame.py target/lab-check
```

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
the shaded bottom rows of T12 grates. All 233 bays were replayed against
the saved OG traces after matching the Modern vertex shader's multiply-add
order to fixed-function GL on llvmpipe. This removed the last pistol pixel
difference on Materials44. All 156 grate crop comparisons matched exactly.
Use a fresh directory to check the
39 available panels (Materials51 lacks its texture):

```sh
python3 effectlab/suite.py target/grates Materials{12..50}
python3 effectlab/check_cutouts.py target/grates
```

This test checks the exhibit crop only. The checklist still uses the full
view with just the console glyphs excluded.

## Materials

- [ ] Materials01 `RedCTFFlagN01` — 3/1 · 3/1 · 0
- [ ] Materials02 `BlueCTFFlagN01` — 7601/7588 · 7601/7588 · 0
- [ ] Materials03 `RedBaseN01` — 23504/23420 · 23504/23420 · 16881
- [ ] Materials04 `BlueBaseN01` — 21780/21699 · 21780/21699 · 13487
- [ ] Materials05 `FlowN01` — 6017/5996 · 6017/5996 · 0
- [ ] Materials06 `FlowN02` — 1/2 · 1/2 · 0
- [ ] Materials07 `T00/CLIP` — 1/2 · 1/2 · 0
- [ ] Materials08 `T00/PORTAL` — 3/2 · 3/3 · 0
- [ ] Materials09 `T00/CLGAUGE` — 1/1 · 1/1 · 0
- [ ] Materials10 `ArowN01` — missing asset
- [ ] Materials11 `Nomark01` — missing asset
- [ ] Materials12 `T12/HOLE01A2` — 1/1 · 1/2 · 0
- [ ] Materials13 `T12/HOLE01A3` — 5/2 · 5/2 · 0
- [ ] Materials14 `T12/HOLE01A4` — 2/1 · 2/1 · 0
- [ ] Materials15 `T12/HOLE01A5` — 2/1 · 2/1 · 0
- [ ] Materials16 `T12/HOLE01A6` — 1/1 · 1/1 · 0
- [ ] Materials17 `T12/HOLE01A7` — 5/2 · 5/3 · 0
- [ ] Materials18 `T12/HOLE01A8` — 2/1 · 2/1 · 0
- [ ] Materials19 `T12/HOLE01A9` — 2/1 · 3/1 · 0
- [ ] Materials20 `T12/HOLE01AA` — 1/1 · 1/1 · 0
- [ ] Materials21 `T12/HOLE01AB` — 5/2 · 5/2 · 0
- [ ] Materials22 `T12/HOLE02N1` — 2/1 · 2/1 · 0
- [ ] Materials23 `T12/HOLE02N2` — 2/1 · 2/2 · 0
- [ ] Materials24 `T12/HOLE02N3` — 1/1 · 1/2 · 0
- [ ] Materials25 `T12/HOLE02N4` — 5/2 · 5/2 · 0
- [ ] Materials26 `T12/HOLE02N5` — 2/1 · 2/1 · 0
- [ ] Materials27 `T12/HOLE02N6` — 2/1 · 2/1 · 0
- [ ] Materials28 `T12/HOLE03Y0` — 1/1 · 1/1 · 0
- [ ] Materials29 `T12/HOLE03Y1` — 5/2 · 5/2 · 0
- [ ] Materials30 `T12/HOLE03Y2` — 2/1 · 2/1 · 0
- [ ] Materials31 `T12/HOLE03Y3` — 2/1 · 2/1 · 0
- [ ] Materials32 `T12/HOLE04G0` — 1/1 · 1/1 · 0
- [ ] Materials33 `T12/HOLE04G1` — 5/2 · 5/2 · 0
- [ ] Materials34 `T12/HOLE04G2` — 2/1 · 2/1 · 0
- [ ] Materials35 `T12/HOLE04G3` — 2/1 · 2/1 · 0
- [ ] Materials36 `T12/HOLE05Y0` — 1/1 · 1/1 · 0
- [ ] Materials37 `T12/HOLE05Y1` — 5/2 · 5/2 · 0
- [ ] Materials38 `T12/HOLE05Y2` — 2/1 · 2/1 · 0
- [ ] Materials39 `T12/HOLE05Y3` — 2/1 · 2/1 · 0
- [ ] Materials40 `T12/HOLE05Y4` — 1/4 · 1/4 · 0
- [ ] Materials41 `T12/HOLE05Y5` — 5/3 · 5/3 · 0
- [ ] Materials42 `T12/HOLE05Y6` — 2/3 · 2/3 · 0
- [ ] Materials43 `T12/HOLE06G0` — 2/3 · 2/3 · 0
- [x] Materials44 `T12/HOLE06G1` — 0/0 · 0/0 · 0
- [ ] Materials45 `T12/HOLE06G2` — 6/3 · 6/3 · 0
- [ ] Materials46 `T12/HOLE06G4` — 2/3 · 2/3 · 0
- [ ] Materials47 `T12/HOLE06G5` — 2/3 · 2/3 · 0
- [ ] Materials48 `T12/HOLE06G6` — 1/4 · 1/4 · 0
- [ ] Materials49 `T12/HOLE06G7` — 5/3 · 5/3 · 0
- [ ] Materials50 `T12/HOLE06G8` — 2/3 · 2/3 · 0
- [ ] Materials51 `T12/HOLE06Y3` — missing asset
- [ ] Materials52 `EnvN01` — 2/6 · 2/6 · 0
- [ ] Materials53 `EnvN02` — 9/9 · 9/9 · 5
- [ ] Materials54 `EnvN03` — 4/4 · 4/4 · 0
- [ ] Materials55 `EnvN04` — 2/3 · 2/3 · 0
- [ ] Materials56 `EnvN05` — 1/4 · 1/4 · 0

## Flags

- [ ] Flags01 `FlagPink` — 24/25 · 24/25 · 12
- [ ] Flags02 `FlagPurple` — 17/16 · 17/16 · 8
- [ ] Flags03 `FlagBlue` — 26/27 · 26/27 · 17
- [ ] Flags04 `FlagGreen` — 7/9 · 7/9 · 6
- [ ] Flags05 `FlagYellow` — 24/32 · 24/32 · 11
- [ ] Flags06 `FlagPinkDirt` — 41/51 · 41/51 · 18
- [ ] Flags07 `FlagPurpleDirt` — 30/38 · 30/38 · 26
- [ ] Flags08 `FlagBlueDirt` — 21/24 · 21/25 · 5
- [ ] Flags09 `FlagGreenDirt` — 26/17 · 27/17 · 22
- [ ] Flags10 `FlagYellowDirt` — 18/19 · 19/20 · 0
- [ ] Flags11 `FlagPinkDirtHole` — 43/50 · 44/52 · 21
- [ ] Flags12 `FlagPurpleDirtHole` — 35/34 · 40/41 · 32
- [ ] Flags13 `FlagBlueDirtHole` — 33/32 · 36/36 · 12
- [ ] Flags14 `FlagGreenDirtHole` — 26/22 · 30/34 · 24
- [ ] Flags15 `FlagYellowDirtHole` — 1/3 · 9/9 · 3

## Animation

- [ ] Animation01 `MorphN01` — 12509/12529 · 12509/12529 · 0
- [ ] Animation02 `MorphN02` — 4/28773 · 4/28772 · 26395
- [ ] Animation03 `MorphN03` — 11687/11613 · 11687/11613 · 0
- [ ] Animation04 `MorphN04` — 3/3 · 3/3 · 0
- [ ] Animation05 `MorphN05` — 1350/1313 · 1350/1313 · 0
- [ ] Animation06 `MorphN06` — 3449/3371 · 3449/3373 · 3271
- [ ] Animation07 `MorphN07` — 4341/3967 · 4341/3967 · 0
- [ ] Animation08 `OverFlareN01` — 29876/30945 · 29876/30945 · 16744
- [ ] Animation09 `OverFlareN02` — 28254/27518 · 28254/27518 · 16497
- [ ] Animation10 `OverFlareN03` — missing asset
- [ ] Animation11 `OverFlareN04` — missing asset
- [ ] Animation12 `JumpArowN01` — 3/34160 · 3/34160 · 21963
- [ ] Animation13 `JumpArowN02` — 51729/50488 · 51729/50489 · 23463
- [ ] Animation14 `JumpArowN03` — 53762/0 · 53762/0 · 28564
- [ ] Animation15 `JumpArowN04` — 43294/42432 · 43294/42432 · 23652
- [ ] Animation16 `ScrollN01` — 35949/35929 · 35949/35929 · 9673
- [ ] Animation17 `ScrollN02` — 87405/87463 · 87405/87463 · 55920
- [ ] Animation18 `ScrollN03` — 97366/97278 · 97366/97278 · 49370
- [ ] Animation19 `ScrollN04` — 67113/66591 · 67113/66591 · 35340
- [ ] Animation20 `FA01N01` — 55649/53565 · 55649/53565 · 14965
- [ ] Animation21 `FA01N02` — 57565/56821 · 57565/56823 · 42631
- [ ] Animation22 `FA01N03` — 36689/37325 · 36689/37325 · 12542
- [ ] Animation23 `FA01N04` — 25592/24199 · 25592/24199 · 12834
- [ ] Animation24 `FA01N05` — 28625/27633 · 28625/27633 · 14781
- [ ] Animation25 `FA01N06` — 26999/28215 · 27000/28215 · 20419

## Water

- [ ] Water01 `Water01Blue01` — 119472/119385 · 119442/119362 · 3366
- [ ] Water02 `Water01Blue08` — 91214/88422 · 91188/88410 · 2538
- [ ] Water03 `Water02Green01` — 89859/87577 · 89708/87555 · 3203
- [ ] Water04 `PoolN01` — 3020/3348 · 2944/3307 · 86

## Fire

- [ ] Fire01 `FireN01` — 4/2 · 4/2 · 0
- [ ] Fire02 `FireN02` — 10736/10630 · 10736/10630 · 0
- [ ] Fire03 `FireN03` — 49086/48854 · 49086/48854 · 23234
- [ ] Fire04 `FireN04` — 48032/48590 · 48032/48590 · 30789
- [ ] Fire05 `FireN05` — 55540/58831 · 55540/58831 · 27419
- [ ] Fire06 `FireN06` — 47681/107606 · 47681/107606 · 54521
- [ ] Fire07 `FireN07` — 96725/43301 · 96725/43301 · 52221
- [ ] Fire08 `FireN08` — 97800/96164 · 97800/96165 · 49687
- [ ] Fire09 `FireN09` — 83240/83695 · 83240/83695 · 31888
- [ ] Fire10 `FireBlue` — 60652/64230 · 60652/64230 · 48535
- [ ] Fire11 `HotMetalN01` — 66823/66469 · 66823/66470 · 16482
- [ ] Fire12 `TeslaN01` — 83050/84886 · 83050/84886 · 55920
- [ ] Fire13 `Tesla1` — 71997/59405 · 71997/59405 · 28911
- [ ] Fire14 `Tesla2` — 62860/46663 · 62860/46663 · 30054
- [ ] Fire15 `Tesla3` — 73376/88403 · 73376/88403 · 41222
- [ ] Fire16 `Tesla4` — 92169/77274 · 92169/77274 · 40789
- [ ] Fire17 `LightingN01` — 69783/68648 · 69783/68648 · 48240

## Lighting

- [ ] Lighting01 `LampFlareN01` — 1475/1493 · 1476/1492 · 1488
- [ ] Lighting02 `colored` — 107/4 · 107/4 · 0
- [ ] Lighting03 `style` — 105/4 · 105/4 · 23

## Mirrors

- [ ] Mirrors01 `PortalN01` — 1/2 · 1/2 · 0
- [ ] Mirrors02 `TlN01` — 4/5 · 4/5 · 0
- [ ] Mirrors03 `TlN02` — 1/3 · 1/3 · 0
- [ ] Mirrors04 `TlN03` — 3/4 · 3/4 · 0
- [ ] Mirrors05 `TlN04` — 5/3 · 5/3 · 0
- [ ] Mirrors06 `TlN05` — 2/3 · 2/3 · 0
- [ ] Mirrors07 `TlN07` — 2/3 · 2/3 · 0
- [ ] Mirrors08 `TlN08` — 1/4 · 1/4 · 0
- [ ] Mirrors09 `MirrorN01` — 23440/23378 · 23440/23378 · 683
- [ ] Mirrors10 `MirrorN02` — 52076/52205 · 52076/52206 · 48885
- [ ] Mirrors11 `MirrorN03` — 23344/23331 · 23344/23331 · 683

## Atmosphere

- [ ] Atmosphere01 `NightBlueLi` — 66878/67203 · 66878/67204 · 53046
- [ ] Atmosphere02 `DayBlue` — 73389/73727 · 73389/73726 · 55962
- [ ] Atmosphere03 `FogN01` — 92849/92923 · 92849/92925 · 1
- [ ] Atmosphere04 `FogN02` — 175468/175354 · 175468/175355 · 57120
- [ ] Atmosphere05 `FogN03` — 39136/40004 · 42448/42294 · 0
- [ ] Atmosphere06 `FogN04` — 43875/43645 · 28973/24701 · 6428
- [ ] Atmosphere07 `FogN05` — 178841/178733 · 4887/4609 · 57120
- [ ] Atmosphere08 `FogN06` — 33390/33449 · 10750/10850 · 0
- [ ] Atmosphere09 `FogN07` — 22973/22968 · 22973/22968 · 216
- [ ] Atmosphere10 `FogN08` — 154877/154907 · 154876/154907 · 22432
- [ ] Atmosphere11 `FogN09` — 179973/179835 · 179973/179836 · 57120
- [ ] Atmosphere12 `FogN10` — 50384/50357 · 49447/49586 · 1
- [ ] Atmosphere13 `FogN11` — 18019/18114 · 16577/17037 · 3891
- [ ] Atmosphere14 `FogN12` — 35172/34957 · 34763/31935 · 267
- [ ] Atmosphere15 `FogN13` — 205339/205119 · 205339/205112 · 57120
- [ ] Atmosphere16 `FogN50` — 218150/213557 · 217472/213461 · 57111
- [ ] Atmosphere17 `FogN51` — 176569/176146 · 28805/28156 · 57120
- [ ] Atmosphere18 `FogN52` — 34120/33930 · 33075/33052 · 0

## Particles

- [ ] Particles01 `SparkN01` — 66/79 · 66/79 · 78
- [ ] Particles02 `SparkN02` — 58/71 · 58/71 · 70
- [ ] Particles03 `SparkN03` — 3835/3340 · 3835/3340 · 42
- [ ] Particles04 `RainN01` — 19295/18011 · 19295/18011 · 10898
- [ ] Particles05 `SmokeN01` — 4411/4322 · 4411/4322 · 659
- [ ] Particles06 `BubbleN01` — 27171/30283 · 27171/30283 · 11538
- [ ] Particles07 `SnowN01` — 43177/49017 · 43177/49017 · 8484
- [ ] Particles08 `SnowN02` — 37594/40039 · 37594/40039 · 12581

## Interactive

- [ ] Interactive01 `button` — 5712/6795 · 5712/6795 · 4650
- [ ] Interactive02 `door` — 4328/4348 · 4328/4348 · 0
- [ ] Interactive03 `lift` — 26267/26471 · 26267/26471 · 0
- [ ] Interactive04 `breakable` — 4331/4350 · 4331/4350 · 0
- [ ] Interactive05 `trigger` — 2/1 · 2/1 · 0

## Physics

- [ ] Physics01 `ladder` — 2/1 · 3/1 · 0
- [ ] Physics02 `playerclip` — 37923/38011 · 37365/37516 · 0
- [ ] Physics03 `swim` — 249142/249552 · 248693/249218 · 55309
- [ ] Physics04 `jump` — 37875/36678 · 37558/36118 · 0

## Gameplay

- [ ] Gameplay01 `item_health` — 284/1 · 284/1 · 0
- [ ] Gameplay02 `weapon_shotgun` — 5083/5228 · 5083/5228 · 2610
- [ ] Gameplay03 `teleport` — 393/1328 · 393/1329 · 0
- [ ] Gameplay04 `destination` — 2/1 · 2/1 · 0
- [ ] Gameplay05 `spawn` — 2/1 · 2/1 · 0

## Floors

- [ ] Floors01 `Hell05_purple` — 50365/54461 · 50365/54461 · 17741
- [ ] Floors02 `LavaRed01` — 45364/43289 · 45224/43271 · 13114
- [ ] Floors03 `FireCtfBlueN01` — 46286/49466 · 46287/49466 · 13044
- [ ] Floors04 `FireCtfRedN01` — 39197/44596 · 39197/44596 · 13923

## Heat

- [ ] Heat01 `Hell11` — 64942/65438 · 64942/65439 · 20950
- [ ] Heat02 `Hell13` — 10134/10676 · 10134/10676 · 105
- [ ] Heat03 `Hell03` — 14360/15349 · 14360/15349 · 6943
- [ ] Heat04 `Hell10` — 11487/11446 · 11487/11446 · 171
- [ ] Heat05 `HellBlue01` — 72466/72704 · 72466/72705 · 20937
- [ ] Heat06 `HellGreen01` — 73547/74824 · 73547/74824 · 20701
- [ ] Heat07 `HellOrange01` — 72770/74655 · 72771/74655 · 20237
- [ ] Heat08 `HellRed01` — 75193/75538 · 75196/75542 · 20868
- [ ] Heat09 `LavaGreen01` — 74275/74409 · 74209/74440 · 20700
- [ ] Heat10 `LavaRed04` — 65030/67648 · 64645/67283 · 18888
- [ ] Heat11 `Green_Slime01` — 59207/59786 · 59354/60110 · 18321

## Liquids

- [ ] Liquids01 `Water01Blue02` — 121170/120962 · 121165/120977 · 3385
- [ ] Liquids02 `Water01Blue03` — 80828/125629 · 80814/125632 · 3377
- [ ] Liquids03 `Water01Blue06` — 117644/116530 · 117629/116515 · 3272
- [ ] Liquids04 `Water02Green04` — 125621/125257 · 125616/125254 · 3368
- [ ] Liquids05 `Water02Green05` — 102126/125307 · 101905/125293 · 3396
- [ ] Liquids06 `Water03Yellow01` — 105003/106593 · 104593/106528 · 3345
- [ ] Liquids07 `CapsulaWaterGreen01` — 92887/83085 · 92796/83030 · 2514

## Displays

- [ ] Displays01 `MonitorN01` — 79893/80896 · 79850/80892 · 52883
- [ ] Displays02 `LightingN11` — 78858/80684 · 78846/80600 · 47824
- [ ] Displays03 `LightingN18` — 60583/67943 · 60557/67937 · 25900
- [ ] Displays04 `LightingN19` — 40163/48464 · 40163/48464 · 24688
- [ ] Displays05 `LightingN20` — 45698/54131 · 45686/54067 · 24905
- [ ] Displays06 `LightingN25` — 89784/92418 · 89735/92354 · 52705
- [ ] Displays07 `Mcrystal` — 60267/63854 · 60291/63883 · 36494

## Acid

- [ ] Acid01 `Acid1` — 54208/53900 · 49529/49391 · 15603
- [ ] Acid02 `LavaRed02` — 58732/60251 · 58169/59885 · 16345
- [ ] Acid03 `LavaRed03` — 53077/53013 · 53090/53018 · 14952

## Pools

- [ ] Pools01 `Water01Blue04` — 107195/107106 · 107184/107097 · 3175
- [ ] Pools02 `Water01Blue05` — 116169/124022 · 116126/124015 · 3380
- [ ] Pools03 `Water01Blue07` — 80115/98723 · 80083/98702 · 3256
- [ ] Pools04 `Water02Green02` — 114121/114450 · 114121/114436 · 3271
- [ ] Pools05 `Water02Green03` — 125427/125287 · 125347/125191 · 3397
- [ ] Pools06 `Water02Green06` — 112791/112985 · 112463/112767 · 3108
- [ ] Pools07 `BloodRed01` — 102851/96938 · 102680/96805 · 3268

## LiquidFog

- [ ] LiquidFog01 `FogLavaRed01` — 202243/201953 · 200970/200660 · 57117
- [ ] LiquidFog02 `FogLavaRed02` — 206685/206369 · 192598/191182 · 46288
- [ ] LiquidFog03 `FogLavaGreen01` — 109723/109608 · 105815/103063 · 20787
- [ ] LiquidFog04 `FogLavaGreen02` — 229441/228896 · 229441/228788 · 57120
- [ ] LiquidFog05 `FogWater01Blue01` — 230129/229726 · 230129/228987 · 57120
- [ ] LiquidFog06 `FogWater02Green01` — 214089/213811 · 213125/214565 · 57120
- [ ] LiquidFog07 `FogBloodRed01` — 230148/229761 · 230148/229761 · 57120
- [ ] LiquidFog08 `FogWater03Yellow01` — 178132/177959 · 180275/179410 · 57120

## Submerged

- [ ] Submerged01 `Water01Blue01` + `FogWater01Blue01` — 188987/189784 · 185868/184286 · 45641
- [ ] Submerged02 `Water02Green01` + `FogWater02Green01` — 182197/226670 · 180714/225451 · 48357
- [ ] Submerged03 `Water03Yellow01` + `FogWater03Yellow01` — 69765/68546 · 72076/69390 · 6734

## Sparks

- [ ] Sparks01 `Hell01` — 35347/39651 · 35348/39651 · 30909
- [ ] Sparks02 `Hell02` — 31512/34697 · 31513/34697 · 13035
- [ ] Sparks03 `Hell03` — 23686/26269 · 23686/26269 · 11072
- [ ] Sparks04 `Hell04` — 29955/32797 · 29955/32797 · 10965
- [ ] Sparks05 `Hell05` — 46909/52232 · 46909/52232 · 28991
- [ ] Sparks06 `Hell06` — 60534/66490 · 60534/66490 · 36958
- [ ] Sparks07 `Hell07` — 74125/74097 · 74125/74098 · 36243
- [ ] Sparks08 `Hell08` — 78257/76438 · 78257/76438 · 46959
- [ ] Sparks09 `Hell09` — 49794/51829 · 49794/51829 · 21908
- [ ] Sparks10 `Hell10` — 48979/52742 · 48979/52742 · 15393
- [ ] Sparks11 `Hell11` — 66994/68465 · 66995/68465 · 55843
- [ ] Sparks12 `Hell12` — 32907/34393 · 32907/34393 · 6303
- [ ] Sparks13 `Hell13` — 24675/28194 · 24675/28194 · 3775
- [ ] Sparks14 `HellRed02` — 42903/47473 · 42903/47473 · 42733

## Sprays

- [ ] Sprays01 `LabImpact` — 1354/1621 · 1354/1621 · 1532
- [ ] Sprays02 `LabBeam` — 371/409 · 371/409 · 352
- [ ] Sprays03 `Droplets01` — 54/105 · 54/105 · 37

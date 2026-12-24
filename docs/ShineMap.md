This document was machine-translated from the original Russian .rtf.

# ShineMap User Guide

*A. Landa*

## Contents

1. [Introduction](#introduction)
2. [How Shine represents the world](#how-shine-represents-the-world)
3. [Your first map](#your-first-map)
4. [Texturing, effectors and surface flags](#texturing-and-effectors)
5. [Lighting and sound](#lighting-and-sound)
6. [Game objects](#game-objects)
7. [Compiling your level](#compiling-your-level)
8. [Appendix: Effector script specification](#appendix)
9. [Effectors and procedures](#effectors-and-procedures)

## Introduction

This guide does not cover how to:

- Use a level editor.
- Manipulate vertices and faces.
- Write your own effectors.
- Create your own textures.

You should have some experience with 3D modeling and 2D applications such as Photoshop. This guide explains the specifics of Shine technology that you need to keep in mind when building levels for HT: Trial.

We strongly recommend QuArK 5.10 or 6 for level editing. Before using it, read the GNU license terms carefully and check the conditions under which payments to the authors may be due. For full documentation on the multipurpose, multiwindow QuArK editor, see:

www.planetquake.com/quark

ShineMap can import `.map` files. In QuArK, simply save your map as a `.map` file for ShineMap to compile.

### Getting started and configuring QuArK

You should have received the following with this document:

1. The QuArK and Python distributions
2. `ShineMap.exe`
3. `PakOptimize.exe` and `Stx2img.exe`
4. A utility for packing `.stx` files

#### Installation

- Install MiniPython, following the installer’s instructions.
- Install QuArK in any directory.
- Put `ShineMap.exe` in the same folder as `Shine.exe` (for example, `Program Files/NMG/Hired Team/Bin/Shine.exe`).
- Copy `PakOptimize.exe` and `Stx2img.exe` to the game’s `Data/Textures` folder, for example `Program Files/NMG/Hired Team/Data/Textures`.
- Run `PakOptimize.exe`. Optimizing the packs will take a while.
- Once optimization finishes, run `Stx2img.exe` with these options:

```text
Stx2img.exe +extract +quarklinks *.*
```

The program should unpack the game textures into directories and generate `datashinetxt.qrk`. Make sure you have enough disk space.

- Start QuArK, then close it.
- Copy `datashinetxt.qrk` to the `Addons` folder in your QuArK installation, for example `C:\QuArK\addons`.
- Restart QuArK. Click **New Shine Map** to the left of the game options. A new editor window opens with your first map already in place! Choose **Options → Configuration…**, then **games → shine**. Set these paths:
  - **Directory of Shine** — path to `Shine.exe`
  - **Path to ShineMap** — path to the compiler

Click **Apply**, then **OK**.

In **Options → Configuration**, select **Maps → Option** and check **Don’t write #txt in map files**.

Choose **Toolboxes → Texturebrowser**. In the new window, select **Folders → Addons…**

Select `datashinetxt.qrk` from the list of databases.

Close QuArK and choose **Yes** when prompted to save your changes.

To pack your own textures into an `.stx` file, use `img2stx.exe`. Put the following files in the same directory as the utility:

`Jpeg.dll`, `zlib.dll`, and `png.dll`, all supplied with the package.

QuArK should now see all the game textures, and you can start editing maps.

**Compatibility note:** Testing showed that `PakOptimize.exe` is very unstable on Windows 2000 and Windows Millennium Edition. A fix is planned for a future ShineTools release or patch.

## How Shine represents the world

A typical Shine level consists of brushes and objects. Brushes form the world around the player: floors, ceilings, walls, and so on. A brush is a basic solid shape with length, width, and height. It must have volume and at least six edges. The simplest brush is a triangular pyramid with four vertices. A brush encloses a finite, solid volume. No other brush, object, or player can be inside it. Brushes must be convex. Combine them to build more complex architecture.

Objects make up the interactive environment: monsters (bots in our case), other players, doors, lifts, weapons, lights, power-ups, visual effects, and so on. You can use models or build objects from brushes and assign them an object class. We’ll cover this later.

During compilation, the compiler builds a binary space partitioning (BSP) tree from the brushes. Level geometry stays fixed during play. Only objects can be added, removed, moved around, and so on. Boundary brushes enclose the entire playable space. Leave no gaps or holes between them, and keep every object inside the boundary.

Effectors define surface properties such as mirror reflectivity, glass transparency, or the viscosity and wave motion of water. An effector is a script whose functions describe surface properties and how they change. One effector can describe several properties (usually up to eight). For water, these might include the wave pattern and motion, transparency, and extra ripples from procedural textures.

Shine’s performance depends mainly on how many polygons (vertices) the player can see at once. During compilation, ShineMap builds a potentially visible set (PVS) identifying which surfaces may be visible from each location. Without it, the engine would have to draw every surface in the level, potentially thousands of them, making rendering extremely slow.

The BSP stage determines the world boundary and discards everything outside it. If it finds an object or transparent brush outside, the map is invalid and must be fixed. Once compiled, the visibility list stays fixed and serves as the engine’s sole guide to which hidden surfaces it can skip.

Visibility is easiest to determine in corridors with straight walls and right-angle turns. For best performance, separate elaborate architecture and large open spaces so the player can see at most two such areas at once.

**Note:** On some graphics cards, the number of textures drawn at once (effector layers) also matters greatly, depending on available texture memory. An eight-layer effector can seriously slow down cards that draw fewer than four textures per pass. Most world geometry requires at least two layers: the texture and its lightmap.

Keep the total size of textures in a single scene, including all mipmaps, at or below **8 MB**.

## Your first map

Let’s build two rooms connected by a U-shaped corridor. Think of each room as at least six concrete slabs: a floor, a ceiling, and four walls, just as in a real building. Use six rectangular box brushes for the slabs.

To understand vertex counts and performance, consider what a *face* is. The basic face making up a brush side is a triangle with three vertices. A rectangular side takes two triangles, so a cube has twelve triangular faces. Counting sides alone underestimates the number of faces and vertices. During BSP compilation, the compiler may subdivide surfaces further as it optimizes them, especially where neighboring brushes intersect. The more complex the architecture, the more vertices compilation tends to produce.

Choose the brush thickness yourself, preferably between 8 and 64 units. The floor, walls, and ceiling must fit together like an airtight room. Any gap in the world boundary makes the map invalid.

Within those limits, make the rooms as elaborate as you like. A U-shaped corridor keeps either room out of sight from the other and makes the PVS unambiguous. Build each corridor segment from six brushes as well. The empty space between the brushes is the playable area. Cut openings in the room walls adjoining the corridor. Make them at least as tall as the player so you can get through to the other room.

ShineMap does not clip intersecting brushes or remove overlapping surfaces. Avoid intersections and overlaps, especially between brushes of equal thickness, which produce a fine, flickering pattern. Superimposed brushes 16 units thick or thinner can produce “zebra stripes” as the player moves closer or farther away. To build a cross, use three pieces: a lower vertical piece, a horizontal crossbar touching its top, and an upper vertical piece resting on the crossbar. **Let brushes touch without overlapping.**

For example, a thin computer display mounted flush against a wall will produce stripes unless you remove the wall behind it. Cut a hole the exact size of the display and cover it with the display so it meets the wall without penetrating it. Alternatively, build the wall from four brushes around an opening, as you would for a window. Fit the display into the opening at the desired depth.

The zebra effect looks like thick black diagonal stripes across a surface. It occurs because intersecting edges and surfaces remain unclipped. The distance at which it appears depends on the graphics card’s Z-buffer.

Shine leaves intersecting brushes unclipped for performance reasons. To cut away hidden surfaces at intersections, the BSP compiler would have to subdivide neighboring surfaces many more times. The additional faces would slow rendering.

### Adding models and effects to a map

Detail and decoration improve a level. You may need Maya or 3D Studio Max to make a suitable model. Exporting it directly to the map can leave it without shadows and cause PVS and lighting problems. Shine can incorporate finished `.smd` models into the level’s BSP tree. Create this object:

```text
Classname   mapmodel
Model       xxx.smd
```

Replace `xxx.smd` with your model’s filename. Scale it appropriately and place it at the top level of the game’s `Models` directory. Compilation embeds it in the level. The engine then treats your statue or other decoration as ordinary brushes, without fetching a separate object from `Models`.

Suppose you want multicolored sparks shooting from a point on the map. First write a particle effector using the specification below. For inspiration, see `particle.ses` in the `Vicont` folder, respecting the author’s copyright. To position the sparks, put the following object near the desired source:

```text
Classname   clietneffect
Clefname    xxx
Angle   x
```

Here `xxx` is the effector name. If the particle source has no predefined orientation, set `angle` to a value from 0 to 360 to rotate it.

> **Translator’s note:** The original example spells the class `clietneffect`. Check the spelling in your editor before using it.

## Texturing and effectors

Select a texture and apply it to a brush. For the texture name, use either:

- A texture from an `.stx` pack or one you drew yourself.
- The name of an existing effector or one you wrote yourself.

In the editor you see an actual `.tga` image. In the game an effector takes its place. Shine lets you change how the image appears after editing. From here on, think of the effector as the texture on a brush or object. For a simple wall textured with `wall.tga`, the effector would say something like:

> Draw `wall.tga` on screen with no special effects.

You don’t have to write this yourself. Shine does it by default if it finds `wall.tga` in `Textures`.

If you enter the name of a water effector instead, the instructions might read:

> Draw this texture, run a procedure to produce ripples or falling drops, make waves, and send the water flowing in a particular direction.

Write the effector yourself or use one from the `Effectors` folder.

This lets you manipulate textures, visual effects, texture coordinates, and more at load time, when the effector is compiled.

You can give an effector any name, for example `myfirstwater.ses`. If it represents a texture such as `wall.tga` in the first example, its name must match the texture name, including the extension (`tga`, `jpg`, etc.). For a complex effect such as a morphing surface, mirror, or water, just put `myfirstwater.ses` in `Effectors`. Start the game and let it compile the effectors. If the script contains no errors, you’ll see it in action.

See the appendix for more on effectors.

Shine supports full-size 256×256 textures. Use them sparingly, since large textures consume more texture memory and can hurt performance. Shine also supports DXT1, DXT3, and DXT5 compression. Use `dxtex.exe` from the DirectX 7.0 utilities or the `DDS.8bi` Photoshop plug-in to create `.dds` copies at the original resolution or higher, up to 1024×1024. Pack the uncompressed originals and their compressed `.dds` counterparts together in an `.stx` file. Shine automatically loads the compressed version when available and supported by the graphics card. Compression can substantially improve speed, rendering quality at higher resolutions, or both on cards such as the S3 Savage2000, Nvidia GeForce256 and later models, and ATI Radeon256.

**Note:** DDS files must include all mipmap levels. The `DDS.8bi` plug-in generates them automatically.

Texture size can affect perceived scale. With tiling textures, the same brush looks taller with a small texture (say, 128×128) than with a large one.

### Custom textures

Save your own textures as `.tga` or `.jpg` files in a folder such as `NEWTEXTURES` under `Data/Textures`. Compressed textures are available only in `.stx` packs. Contact us at the address below to request the packing utility.

### Brush and surface flags

Effectors usually work together with flags that describe a surface or an entire brush. Some effects require specific properties in the editor. You could script them, but writing a separate effector for every brush is impractical. Flags let you reuse general-purpose effectors in many ways.

Flags tell the engine about a brush’s properties. One group applies to the whole brush and cannot be set on individual sides. The other applies to one or more faces.

#### Brush flags

- `Water` – Gives the brush the properties of water. Its surface is permeable, and you can swim or drown in it.
- `Mist` – The brush remains visible, but players pass through without catching on it or interacting with it. Useful for wall projections such as the torch brackets in my Gothic levels.
- `Fog` – Required only for brushes with a fog effector. These brushes must never touch a `func_` object.
- `Area portal` – Optimizes the PVS by hiding the space beyond a portal until the player can see through it. Use only with `func_door`. For example, instead of separating two huge outdoor areas with U-shaped passages, connect them with a straight corridor with doors at both ends. Surround each door with an `Area portal` brush. The engine skips everything beyond the doors until they open and hides it again when they close.
- The door’s `target` must match the `targetname` of the `areaportal` brush.
- `Curved` – Marks brushes with curved surfaces. This matters when entering curve parameters manually outside the editor.
- Curved brushes take no part in PVS construction. Keep them entirely within the world boundary and avoid intersecting other brushes.
- `Origin` – Marks the center or axis of a rotating object such as a door or fan. This invisible brush must lie entirely inside the object.
- `Detail` – Reduces PVS calculation time and helps prevent incorrect portal detection. Use it for small decorations such as railings, trim, and stands. The compiler ignores these brushes when building the PVS, but they must still stay inside the world. Particularly useful for cutout textures.
- `Ladder` – Marks a vertical ladder that players or monsters can climb.
- `No reper points` – Mainly for debugging. No bot navigation points are generated under brushes placed outside the world and marked with this flag.

#### Face flags

Apply these flags to individual sides or entire brushes.

- `PlayerClip` – Blocks players while letting rockets, grenades, and other projectiles through. Use it for invisible barriers to keep players and bots out of restricted areas. Brushes with this flag surround all statues in Halls and Prayer.
- `Mirror` – Makes the face reflective. You must also assign the corresponding mirror effector.
- `Light` – Makes the surface emit light. Recommended values range from 200 to 5000. At least one nearby light source is required.
- `Sky` – Gives the brush sky properties, letting rockets, grenades, and similar projectiles pass through. Use with a suitable effector. For example, `dayblue` requires `sky`.
- `Trans` – Marks transparent brushes such as water, glass, and cutouts through which players can see other brushes or objects. The PVS calculation ignores them, so keep them inside the world.
- `Nodraw` – Includes the face in the BSP without drawing it. Use this to hide unwanted faces where brushes intersect or meet curved surfaces. The geometry remains intact, avoiding compilation errors. For example, marking a room wall this way reveals only sky in its place. If no sky is defined elsewhere, you’ll see the repeated reflections of a hall-of-mirrors effect. The wall still seals the map.

**When to use `nodraw`**

Mark one of two conflicting faces `nodraw` to prevent zebra stripes at intersections. This is simpler than the techniques described earlier. Also mark every brush side touching a curved surface, or parts of the adjoining brushes may show through the curve at a distance.

`CullTwosided` – Use this for cutout effects such as chain-link fences and grilles when the texture must be visible from both inside and outside. This matters when the mesh brush has visible thickness, typically over 2 units.

**Note on models**

Models use effectors as textures just like brushes. Texture your model normally to establish the texture coordinates, then substitute an effector for the texture. The effector can simply draw the texture, morph the underlying surface, or manipulate texture coordinates and layers.

#### Examples

**Sky:** Use a sky effector such as `dayblue` (see the effector list) with the `sky` flag. You can also set `light`.

- `InfRedGalLi` – Red sky with lightning
- `EveYellowGal` – Yellow evening sky
- `InfRed` – Red sky
- `NightBlueGal` – Clear night sky
- `NightBlueLi` – Clear night sky with lightning
- `NightStar` – Only the top of the skybox is visible, as in `bladerun`. The sides and bottom are hidden.
- `StormBlueLi` – Stormy sky with lightning
- `DayBlue` – Clear daytime sky
- **Invisible barrier:** Lets projectiles through while blocking players and bots. Use any effector with `playerclip`, `nodraw`, and `trans` together.
- **Ladder:** Mark the side that players or bots can climb with `ladder`.
- **Fog:** Use a fog effector with `myst`, `fog`, and `trans` together.
- **Water:** Use a water effector with both `trans` and `water`.

## Lighting and sound

Lighting a level is one of the hardest creative tasks. Every level starts in total darkness, even if some surfaces have the `Light` flag. The game has two kinds of light sources: point lights and the sun.

Start with the sun. Like the real thing, it’s a huge light source that can illuminate up to two-thirds of the level. Set its color and intensity in the world properties with `suncolor R G B`.

The RGB components control both hue and overall brightness. Try values from 100 to 1000. For white light, use equal amounts of each component, say `300 300 300`. Change their relative proportions to tint the light and their overall magnitude to adjust brightness.

Set the sun’s position with `sunorg X Y Z`. These are Cartesian coordinates relative to the origin, usually the center of the map. Read X and Y from the map and set Z generously, around 3000 or 4000. The sun can be outside the map. **At least one point light must be present** for sunlight or surfaces flagged `light` to illuminate the level.

Point lights behave much like ordinary bulbs. Their intensity ranges from 50 to several thousand. RGB sets the color independently of intensity.

### Lighting tips

A white light of intensity 300 fades out over roughly 3–4 in-game meters. At 32–48 units above the floor it produces a distinct pool of light with a brightly lit radius of about 2 meters. Raise it for broader, softer coverage. Try backlighting, too: illuminate the side facing the player and add a weaker light behind the object.

For realistic outdoor lighting, place the sun above the open area. Try white by day and blue-violet by night, or experiment with red or green. This gives even illumination and striking shadows. Add colored point lights where needed, such as near lamps or torches.

### Reflected light

Shine simulates light bouncing off colored textures (radiosity). An illuminated texture becomes a secondary light source, much as the Moon reflects sunlight. Light textures reflect more light than dark ones. Avoid flooding rich, dark textures with strong colored light. Light the area in white and add color locally. For blue light fixtures, place blue lights near the fixtures and fill the room with a soft, almost white blue. This avoids the harsh, oversaturated look of a UV lamp or photographic darkroom. One famous designer’s long-awaited game had an entire first episode like that: dark gray and brown textures drenched in bright blue or green light. The result looked dreary and frightening.
Lighting also lets you get more variety out of a texture. Instead of making separate red and green lamp covers, use a white one and place a colored light of intensity 50–90 about 16 units away. There’s your colored lamp cover.

Remember that light from different colored sources can mix!

### Sound

Sound contributes enormously to a level’s atmosphere.
**Note:** With the current technology, too many ambient sounds can drown out vital cues such as footsteps and gunfire. A fix is planned, but I stopped using ambient sounds for the release version.

To play a `.wav` file, put it in `Sounds` and create an object in the editor:

**`Target_speaker`** takes these parameters:

- `Looped_on` - Check this for continuous playback.
- `Noise` – Path to the sound file, including its filename.
- `Volume` – Relative volume, from 0 to 10.

- `Targetname` – Name used by the trigger that activates the sound. Without a trigger, playback starts automatically when the player approaches the `target_speaker`. See [Triggers](#triggers).

## Game objects

Before classifying objects, let’s look at how `target` and `targetname` link them. Give the activating object or trigger a `target` value of your choice. Set the receiving object’s `targetname` to the same value. For example:

`Trigger_multiple target t1`

repeatedly activates an object with:

`targetname t1`

### Player-related objects

These models were created in 3D modeling software and imported into the game resources. You cannot modify them here.

- `Info_Player Deathmatch` – Player or bot spawn point. Place two or three times as many as the intended player count.
- `Info_Player_Intermission` – Viewpoint at the end of a level when the time or frag limit is reached. Players see this location or the point the camera faces. Provide a target and a matching `targetname`.
- `Info_Player_Team1 (2)` – Starting point for the blue (red) team in team games.
- `Team_ctf_redflag (blueflag)` – Red and blue flag models for Capture the Flag, respectively.
- `Weapon_XXX` – Spawns the weapon specified by `XXX`. Any weapon except the pistol is valid. Examples from the original guide: `weapon_mashinegun`, `weapon_shotgun`.
- `Teleport, Teleport_destination` – Teleport entry and exit. Build the entry from a brush where you want the player to depart. The brush is invisible in the game. Touching it sends the player to `teleport_destination`. Match the `target` on `teleport` to the `targetname` on `teleport_destination`.

### Item models (`item_`)

Keep weapons, health kits, ammunition, armor, and other item models outside brushes and other objects. They always appear 48 units above the nearest horizontal surface below them, regardless of placement height. Item placement directly affects bot behavior. Spread items evenly to encourage bots to explore the whole level, leaving out areas you want them to avoid.

- `item_armor_body` – Titanium armor, 100 armor points.
- `item_armor_combat` – Kevlar armor, 50 armor points.
- `item_fatality` – Fatality power-up (see the HT: Trial manual).
- `item_protector` - Protector.
- `item_boomerang` - Boomerang.
- `item_health` – Health kit, 25 health points.
- `item_health_large` – Large health kit, 50 health points.
- `item_health_small` – Small health pack, 10 health points.
- `item_health_mega` – Adds 100 points to current health in Arcade mode. In Tactical mode it becomes a portable medical station. This is the only health pickup that appears in Tactical mode, so include it for full Tactical play.

### Functional objects

Build these in the editor from brushes with specific flags. They are separate objects outside the level’s static BSP geometry. Examples include doors, lifts, and moving structures.

`func_door` – Moves along the specified angle when the player approaches or a trigger fires. Sliding doors retract into walls at angles from 0 to 360 degrees. For lifts, use `-1` for up and `-2` for down. See the QuArK tooltips for `lip`, `speed`, `startopen`, and `crusher`.

Use `func_rotating` for swinging doors.

`func_rotating` - Rotates a brush around the X, Y, or Z axis defined by another brush flagged `Origin`. Keep the pivot within the object’s bounds without embedding it in the rotating brush itself.

Use `func_rotating` for fans, swinging doors, and other rotating objects. Set `targetname` to activate it with a trigger whose `target` matches. Both functional objects above can activate automatically when approached, but I strongly recommend linking them to `trigger_multiple` (see below).

Assign `func_breakable` to brushes that should break or explode when struck by a weapon:

```text
Class   func_breakable
Respawntime X
```

The object rebuilds itself `X` seconds after destruction (default: 5). A player occupying its space at that moment is telefragged, with the kill credited to `func_breakable`, which I find rather ridiculous.

`func_button` – A button that sinks into a wall or floor on contact. Set `angle` to 0–360 for walls, `-1` for up, or `-2` for down. Match its `target` to the receiving object’s `targetname` to perform an action such as opening a door. See the QuArK tooltips for `lip` and `speed`.

Keep objects inside the map boundary. Exceptions include `func_door` and `func_rotating`. For example, if a `func_door` platform rises on long supports as in Halls, the supports may extend through the floor and beyond the level boundary.

### Triggers

Triggers control other objects, particularly `func_` objects, directly or indirectly. A player touching a trigger causes an event. Most triggers are invisible brushes outside the level geometry. Size them for their location and avoid making them thinner than 32 units.

Set the trigger’s `target` to the receiving object’s `targetname`. **The two values must match.**

`trigger_hurt` – Deals the amount of damage in `dmg` once on contact. Check `slow` for ongoing damage, as in lava. A negative `dmg` heals the player; check `silent` to suppress cries of pain. For bottomless pits and other instant-death areas, use at least 1000 damage and check `no protection`. This trigger works independently without a `target`/`targetname` link.

`trigger_multiple` – Fires every time a player touches it. For example, set a `func_door` object’s `targetname` and the trigger’s `target` to `xxx` to open or close the door. Text in `message` appears on screen when the trigger fires.

Once a `func_` object has a `targetname` matching a trigger’s `target`, only the linked triggers control it. A linked door opens or closes when a player activates the trigger and no longer responds to proximity alone.

`trigger_once` – Like `trigger_multiple`, but fires only once until the level restarts. Use for one-time events.

`trigger_push` – Creates a launch pad. This is the only trigger whose brushes are visible in the level. Build, texture, and light the base like regular geometry. Assign the brushes `trigger_push` with these parameters:

- `mangle x y z` – Launch angles along the three axes.
- `speed xxx` – Speed imparted to the player.

Tune both parameters by testing.

## Compiling your level

To turn your map into a playable level, compile it in three stages: build the BSP to define world geometry, calculate the PVS to determine visibility from each location, and calculate lighting. After compilation, the geometry stays fixed during play. Add even one brush and you’ll need to recompile. Depending on map size, brush count, and designer experience, this can take several hours. ShineMap lets you run individual stages directly from the editor.

In the QuArK window for your map, open **Shine** and choose the desired compilation operation. QuArK starts the compiler and monitors its progress. The stages are described below.

To compile outside the editor, set the directory paths in `shinemap.ini`. Assume the game data is installed here:

```text
c:\hired team: trial\data\
```

Find the section:

```text
[Directories]
```

Enter these settings:

```text
SlvPath = c:\hired team: trial\data\maps
TempPath = c:\hired team: trial\data\cache
SystemPath = c:\hired team: trial\data\system
MapsPath = path to the .map file you are compiling
ModelsPath = c:\hired team: trial\data\Models
TexturesPath = c:\hired team: trial\data\Textures
SoundsPath = ../Data/Sounds
ScriptsPath = c:\hired team: trial\data\Scripts
EffectorsPath = c:\hired team: trial\data\effectors
CDPath = G:/
```

### Building the BSP

Run the compiler as follows, replacing `-option` with the desired switch or omitting it:

```text
shinemap.exe +bsp -option name
```

`name` is the `.map` filename without the extension.

**Options:**

`-onlyobj` – If you only moved objects such as health kits, weapons, or lights and left the geometry unchanged, use this to skip rebuilding the geometry and PVS.

### Building the PVS

```text
shinemap.exe +bsp +vis -option name
```

**Options:**

`-level 4` — Most accurate and time-consuming. Use for the final build.

`-fast` — Rough calculation that eliminates very few hidden surfaces and leaves the level largely unoptimized. Use only for debugging.

To see the PVS in action, edit `shine.ini`.

Add the following to `[Input]`:

```text
F1 = r_showlines 1
F2 = r_showlines 0
```

Start the game, load a level such as Halls, and press **F1** to see how the engine draws faces. Move around and watch rooms ahead appear just before they come into view, while rooms behind you stop rendering. This is a useful way to evaluate your level geometry.

### Calculating lighting

```text
shinemap.exe +bsp +vis -option +light -option name
```

**Options:**

`-extrawide`

Takes twice as long but produces smoother, more realistic shadows. Use for the final build.

A finished map requires all three stages. Specify them together like this:

```text
shinemap.exe +bsp +vis +light yourmap
```

Each stage starts when the previous one finishes.

During development, you may want to inspect the PVS alone or preview lighting without waiting for visibility calculations. ShineMap lets you calculate visibility and lighting independently.

Use the first command for visibility only or the second for lighting only:

```text
shinemap.exe +bsp +vis name
shinemap.exe +bsp +light name
```

You can also launch any of these stages directly from QuArK’s **Shine** menu.

To run the newly compiled level, add this line to `[StartUp]` in `shine.ini`:

`command = lev xxx`

Replace `xxx` with the level name without the extension.

### ShineMap errors and messages

Always inspect `name.log`, where `name` is the level you just compiled. ShineMap creates the `TempShineMap` directory beside `ShineMap.exe`, which belongs in the game’s `Bin` folder. This is where you’ll find the log.

Watch for the following messages:

**`Object xxx is reached from outside. Leaked`** — The map has a hole, such as a gap between walls. Other causes include:

- Objects outside the map, except `func_door`, `func_rotating`, and `func_train`.
- Brushes flagged `trans`, including fog and water, extending even one side outside the map.
- Curved surfaces extending beyond the map boundary.
- Brushes flagged `detail` extending beyond the boundary.

**Fix leaks before using the map.** The compiler cannot calculate a PVS for a leaking map, leaving it unsuitable for play.

**`Brush XXX: Different Face Contents`** — A brush has incompatible flags. Usually this is minor, unless you’ve combined flags such as `fog`, `mirror`, and `curved` on one brush. The compiler omits brushes with conflicting flags.

**`Leaf saw into portal` / `Node with unbounded volume`** — Serious problems calculating the PVS and bot navigation maps. These usually occur in finely detailed areas where many vertices meet. Try flagging decorative brushes `detail`.

**`Fog brush XXX has multiple visible sides`** — Normally players should see a fog brush from inside and through only one outer face, such as the top or a side. Sometimes several faces must be visible, as with fog over water. This is generally harmless.

## Support and advice

For questions about level design, editing, and compilation, contact:

Landa@cm.ru

I’ll be happy to answer your questions. For QuArK-specific help, please consult this more comprehensive resource first:

www.planetquake.com/quark

## Appendix

### Effector script specification (v1.20)

*Andrey Khonich*

(24.06.2000).

Effectors are abstract structures that define how specially prepared elements, called `RenderElements`, appear and change in space and time.

Shine currently supports these types of `RenderElements`:

- `PolyMesh` – The most common type and the basis of the 3D world: a tessellated (triangulated) surface lying in a single plane.
- `CurveMesh` – A curved Bézier surface in the world. Each vertex has its own normal.
- `ModelMesh` – A surface belonging to a model. Each vertex has its own normal here too.
- `TriMesh` – A model embedded in the BSP world during map compilation.
- `ClientEffect` – A whole class of client-side effects, discussed below.

### Syntax

An effector script is an ASCII program loaded and compiled as needed during engine initialization. By default, scripts reside in `Data\Effectors` and use the `.ses` extension (Shine Effector Script).

Place commands between `.StartScript` and `.EndScript`. The compiler ignores everything outside those directives.

Begin each definition with `.Effector` followed by the effector name in single quotes. For example:

```text
.Effector 'Default'
```

Enclose the body in parentheses or braces. The following comment styles are supported:

- `;` starts a single-line comment.

- `//` also starts a single-line comment, as in C.

- `/*` and `*/` enclose a single-line or multiline comment.

The compiler ignores all comments.

The following sections make up an effector definition.

### Params

`Params` – Defines general settings shared by the effector. Enclose the commands in parentheses.

`TessSize = n` – Maximum triangle size on this surface. Useful when deforming broad flat surfaces. Avoid values below 32 on large surfaces: too many triangles slow rendering. Defaults to `GlobalTess` in the `[Render]` section of `Shine.ini`. A value of 0 triangulates the surface without recursive subdivision.

`DeformVertexes ‘Type’` – Deforms the vertices of a triangulated surface in real time, every frame. `Type` selects the deformation:

`Wave` – Wave deformation.

`Squeeze` – Morphs closed solid models by contracting and expanding them.

`Bulge` – A variation of `Squeeze` for open surfaces.

`Div` – Scale factor for the vertices of the deforming surface.

`DeformGen` – Specifies the waveform used for deformation.

`Type` – Waveform type:

- `Sin` – Sine wave.
- `Square` – Square wave.
- `Triangle` – Triangle wave.
- `SawTooth` – Sawtooth wave (right triangle).
- `InverseSawTooth` – Inverted sawtooth wave.
- `Noise` – White noise.

`Level` – Constant component of the wave.

`Amp` – Amplitude.

`Phase` – Phase.

`Freq` – Frequency.

`NoDeformEdges` – Keeps edges fixed where this surface meets a surface with a different effector.

`NoMipmaps` – Disables mipmaps for all textures in this effector.

`Portal` – Marks the surface as a portal.

`FogOnly` – Renders only fog on this surface.

`FogGen` – Controls how fog intensity varies over time. See `DeformGen` for waveform parameters.

`FogParms` – Defines the fog settings.

`Color` – Fog color.

`Density` – Fog intensity, expressed as the maximum distance at which anything remains visible.

`Axis` – Normal direction for a `FogOnly` surface: `1` makes fog build from bottom to top, `-1` from top to bottom.

`SkyBox` – Specifies the skybox texture filename. The six sides use these suffixes:

- `_rt` – Right side;
- `_bk` – Back side;
- `_lf` – Left side;
- `_ft` – Forward side;
- `_up` – Up side;
- `_dn` – Down side.

For example, given:

```text
SkyBox = SkyLnd/Lnd2,
```

the engine uses these textures:

- `SkyLnd/Lnd2_rt` - Right side;
- `SkyLnd/Lnd2_bk` - Back side;
- `SkyLnd/Lnd2_lf` - Left side;
- `SkyLnd/Lnd2_ft` - Forward side;
- `SkyLnd/Lnd2_up` - Up side;
- `SkyLnd/Lnd2_dn` - Down side.

Defining `SkyBox` makes this a sky effector. A map can have at most one sky effector.

`Cull = ‘Type’` – Selects the face-culling method:

Type:

`None, TwoSided, Disable` - Disable culling.

`Back, BackSided, BackSide` – Cull back faces.

If you omit `Cull`, the default is front-face culling.

`SkyTessPoint` – Position of the central glow in the sky.

`SkyBorderColor` – Color modulation for the outer skybox.

`SkySmoothLayerMask` – Bitmask selecting which sky layers to tessellate. For example, `5` tessellates layers one and three for local lighting and draws layer two unlit.

`SkySmoothZone0` – Inner zone radius.

`SkySmoothZone1` – Middle zone radius.

`BumpEval` – Controls how the bump matrix changes over time.

`Shine` – Calculate the matrix from the position of the sun.

`Eye` – Calculate the matrix from the viewing direction.

`Wave` – Vary the matrix dynamically according to a waveform.

`BumpScale` – Bump map luminance scale.

`BumpOffset` – Bump map luminance offset.

`Sort = n` – Sets the effector’s sort order.

`n` – Sort type. The associated `SortValue` determines drawing order, lowest first:

- `Portal` – 1 — Portals
- `Sky` – 2 — Sky effector
- `Opaque` – 3 — Opaque surfaces
- `Decal` – 4 — Marks on walls and floors
- `SeeThrough` – 5 — Standard transparent surfaces that write to the Z-buffer
- `Banner` – 6 — As above, without Z-buffer writes
- `UnderWater` – 7 — Underwater objects
- `Water` – 8 — Water surfaces
- `Additive` – 9 — Polygons using additive blending (`ONE ONE`)
- `FogOnly` – 12 — Fog-only surfaces
- `Nearest` – 15 — Objects closest to the camera

If `n` is numeric, `SortValue = n + 6`.

`SortValue` must be between 1 and 15.

`Lightning` – Makes the surface flash periodically to simulate lightning. Useful for sky effectors.

`NoSpots` – Prevents decals from appearing on this surface.

`Material = Name` – Sets the surface material.

If unspecified, the engine uses `<Default>` from the `Materials` system effector.

Material properties and declarations are described below.

`PolygonOffset` – Offsets the polygon slightly along its normal by an amount set by the console variable `gl_offsetunits`. This prevents flickering caused by Z-buffer conflicts. Use it for decal effectors.

`Detail = Name` – Declares a detail texture that gradually becomes visible as the viewer approaches. Enable this with multitexturing; otherwise performance may suffer significantly.

If no detail texture is specified and `r_detailtextures` is enabled, the engine uses `r_detaildefault`.

`NoDetail` – Always disables detail texturing on this surface.

`Flare` – Creates a luminous corona at the exact center of this surface.

`Flare = Name` – Names the corona effector. It must include a `PolyBlend` or `AnimPolyBlend` client effect to specify the polygon type.

`RgbStyle` – Selects the color source for the corona:

`Poly` – Average color of the polygon’s texture.

`Identity` – Set all color components to 1.

`Fixed` – Use fixed color values.

`LightStyle` – Use a light style for the corona.

`ColorScale` – Floating-point scale factor for the color components.

`Offset` – Distance from the surface along its normal.

When `RgbStyle` is `LightStyle`, the engine looks for a nearby light with a nonzero style. If it finds one, the corona inherits that style.

### Layer

`Layer` – Describes a single texture layer applied to the surface. An effector can contain up to eight layers. Enclose each layer’s commands in parentheses. Layers are drawn in declaration order.

`Map = ‘texname’` – Texture map for this layer. Use `$lightmap` for the lightmap generated by ShineMap.

Set `texname = $whiteimage` for an entirely white texture.

`Procedure = Name` – Names the procedure used to generate this layer’s texture.

Procedures are defined in the special system effector file `Procedures.ses`. See [System effectors](#system-effectors).

`Sequence` – Defines an animated texture as a sequence of textures.

`Maps = Name` – Specifies a sequence of texture maps.

`Name` – Texture name pattern:

`prefix##ns_nepostfix`, where:

`prefix` – Beginning of the texture name.

`##` - Reserves digits for the frame number. Two `#` characters reserve two digits.

`ns_ne` – These fields specify the range and do not appear literally in the filename:

- `ns` is the first frame number.
- `ne` is the last frame number.

`postfix` – End of the texture name.

For example, `Explode##00_12Bar`

selects `Explode00Bar`, `Explode01Bar`, `Explode02Bar`, …, `Explode12Bar`.

`Time = t` – Duration of one frame in seconds (floating point).

`Random = n` – Selects the first frame:

- If `n >= 0`, start at frame `n`.

- If `n < 0`, start at a random frame from 0 to `-n`.

Omitting `Random` starts the sequence at frame 0.

`Loop` – Repeats the sequence indefinitely.

Without `Loop`, the engine assumes the sequence belongs to an `AnimPolyBlend` client effect and destroys the client object that owns the effector when the animation ends.

`Blend ‘src dst’` – Blends this layer with previous layers. `src` and `dst` are the source and destination blend factors.

The resulting color is given by the vector equation:

```text
ResultColor = SColor * SFactor  +  DColor * DFactor,
```

where:

`SColor` – Source Color,

`DColor` – Destination Color,

`SFactor` – Source Factor (src),

`DFactor` – Destination Factor (dst)

Both `SColor` and `DColor` have four components:

(R, G, B, A).

src: ONE, ZERO, DST_COLOR, ONE_MINUS_DST_COLOR, SRC_ALPHA, ONE_MINUS_SRC_ALPHA, DST_ALPHA, ONE_MINUS_DST_ALPHA, SRC_ALPHA_SATURATE.

dst: ONE, ZERO, SRC_ALPHA, ONE_MINUS_SRC_ALPHA, DST_ALPHA, ONE_MINUS_DST_ALPHA, SRC_COLOR, ONE_MINUS_SRC_COLOR.

The `ONE ONE` combination gives additive blending:

```text
ResultColor = SColor * 1 + DColor * 1 = SColor + DColor.
```

`DST_COLOR ZERO` gives multiplicative blending (modulation):

```text
ResultColor = SColor * DColor + DColor * 0 = SColor * DColor.
```

`NoPortalBlend ‘src dst’` – Blend mode for a portal surface when portals are disabled. The factors work as in `Blend`.

`CloudsDepth = Depth` – Cloud height for a sky effector.

`CloudsSize = Size` – Cloud scale for a sky effector.

`CloudsSpeed = Speed` – Movement speed of this cloud layer in a sky effector.

`SkyPointColor` – Color of the central tessellation point. Its position is specified in `Params`.

`SkyCornerColor` – Border color.

`SkySmoothCornerColor0` – Color of the first inner zone.

`SkySmoothCornerColor1` – Color of the second inner zone.

`DepthFunc = func` – Sets the Z-buffer comparison function.

func:

`LEqual` – Replace the pixel only if its Z value is less than or equal to the stored value.

`Equal` – Replace the pixel only if its Z value equals the stored value.

`AlphaFunc = func` – Sets the test for replacing the alpha value in the framebuffer.

func:

`GT0 (Greater than 0)` – Accept the new alpha value only if it exceeds 0.

`LT128 (Less than 128)` – Accept it only if it is below 128.

`GE128 (Greater or equal than 128)` – Accept it only if it is at least 128.

`DepthMask` – Enables Z-buffer writes for this layer.

Specifying `Blend` automatically disables Z-buffer writes. To re-enable them, place `DepthMask` after the blend command:

```text
Blend 'ONE ONE'
DepthMask
```

`NoDepthTest` – Disables depth testing for this layer.

`ClampTexCoords` – Clamps the texture at its edges instead of tiling it.

`RgbGen = GenType` – Selects how vertex colors are generated for Gouraud shading.

GenType:

`Identity` – Disables Gouraud shading and sets all vertex color components to 1.

`Object` – Use the current object color.

`OneMinusObject` – Use 1 minus the current object color.

`ObjectLightStyle` – Generate colors from this object’s light style table.

`Wave` – Generate color from a waveform (see `DeformGen`).

`LightingDiffuse` – Calculate local diffuse lighting for this object.

`LightingDiffuseSpecular` – Apply diffuse lighting and calculate sunlight highlights on the curved surface.

`FromClient` – Use the vertex colors supplied when the client created the polygon.

`OneMinusFromClient` – Use the inverse of the client-supplied values.

`Fixed` – Use constant RGB values, for example `RgbGen 'Fixed' (1 1 1 0.5)`.

`AlphaGen = GenType` – Selects how vertex alpha values are generated for Gouraud shading.

GenType:

`Identity` – Alpha = 1.

`Object` – Use the object’s current alpha.

`OneMinusObject` – Use 1 minus the object’s current alpha.

`Wave` – Generate alpha from a waveform (see `DeformGen`).

`LightingSpecular` – Calculate specular highlights on the surface.

`FromClient` – Use the vertex values supplied when the client created the polygon.

`OneMinusFromClient` – Use the inverse of the client-supplied values.

`Fixed` – Use a constant alpha, for example `AlphaGen 'Fixed' = 0.5`.

`TexGen = GenType` – Selects automatic texture coordinate generation for this layer.

GenType:

`Environment` – Coordinates depend on the surroundings and viewpoint.

`SphereMap` – Applies a spherical map to a curved surface or model.

`SphereMapEnvironment` – As above, but tied to the viewpoint.

`Base or Texture` – Use the original texture coordinates without generating new ones. Default for all textures except `$lightmap`.

`LightMap` – Use the existing lightmap coordinates. Default for `$lightmap`.

`TexCoordMod (tcMod)` – Modifies texture coordinates in up to four stages:

`Turbulence` – Simulates bubbling through wave deformation.

`Const` – Constant component of the wave.

`Scale` – Wave amplitude.

`Start` – Wave phase.

`Freq` – Wave frequency.

`Scale` – Scales the texture.

`UScale` – X scale.

`VScale` – Y scale.

`Scroll` – Scrolls the texture.

`UScroll` – X scrolling.

`VScroll` – Y scrolling.

`Stretch` – Zooms the texture in and out according to a waveform.

`Form` – Waveform type (`1` = `Sin`).

`Const` – Constant component of the wave.

`Scale` – Wave amplitude.

`Start` – Wave phase.

`Freq` – Wave frequency.

`Transform` – Transforms the texture using a 2×3 matrix.

`VecsU` – First matrix row.

`VecsV` – Second matrix row.

`Rotate` – Rotates the texture.

`Angle` – Angle of rotation per millisecond.

`TexType` – Specifies the texture type for hardware processing. Supported types:

`Base` – Standard texture (default).

`Bump` – 8-bit height map used for environment-mapped bump mapping (EMBM).

The engine automatically converts other bit depths to 8 bits using the method below.

`Environment` – Environment map for EMBM.

`BumpDetect` – Selects how to convert a bump texture to an 8-bit height map.

`Green` – Use the green channel.

`Red` – Use the red channel.

`Blue` – Use the blue channel.

`Alpha` – Use the alpha channel.

`Intensity` – Use the arithmetic mean of the color components: `(R + G + B) / 3`.

`TexColorOp` – Selects the texture blending operation within a single pass.

For a typical case without EMBM:

```text
Arg1 = Diffuse Color;
Arg2 = Texture
Modulate         – RGBA = Arg1 * Arg2
Modulate2x     – RGBA = (Arg1 * Arg2) * 2
Modulate4x     – RGBA = (Arg1 * Arg2) * 4
Add                  – RGBA = Arg1 + Arg2
AddSigned       – RGBA = Arg1 + Arg2 – 0.5
AddSigned2x   – RGBA = (Arg1 + Arg2 – 0.5) * 2
BlendDiffuseAlpha   – RGBA = (Arg1 * Alpha) + Arg2 * (1 – Alpha)
```

### ClientEffect

`ClientEffect ‘ClassName’` – Defines a client-side effect. `ClassName` identifies a custom `RenderElement` class that specifies the data and how the client processes it. The server sends the effect name over the network in the object’s `efname` field.

The following client effects are available:

`PolyBlend` – A static sprite (texture), used for light coronas and the sun.

`Scale = n` – Texture scale. For `n < 0`, parallel projection keeps the rendered size independent of distance and multiplies it by `-n`. For `n > 0`, the texture uses perspective projection.

`Trace` – Casts a ray to determine whether the object (the sun) is visible.

`Orient = n` – Texture orientation. For `n = 0`, the texture is perpendicular to the viewing plane. For `n > 0`, the engine uses the orientation table in the system effector `Orients.ses`.

`PolyBlend` supports both general effector sections, `Params` and `Layer`.

`AnimPolyBlend` – Animated sprites for explosions, smoke, and similar effects.

The parameters match `PolyBlend`, except that `Layer` must use `Sequence` in place of `Map`.

`ParticleSpray` – Defines a particle effect for an object.

`TotalParticles` – Maximum number of particles in the effect.

`Emits = n` – Number of particles added per frame.

`VarEmits = n` – Random variation from the base `Emits` value, from 0 to `n`.

`StartPos (x y z)` – Relative particle emission position.

`VarStartPos (x y z)` – Random variation in `StartPos`, ranging from 0 to `x`, 0 to `y`, and 0 to `z` along the respective axes.

`Life` – Lifetime of the client effect in milliseconds.

`Particle` – Defines individual particle parameters:

`Points` – Draw particles as simple points.

`Lines` – Draw particles as lines.

`Polygons` – Draw textured polygons using the layers defined in `Layers`.

`PolySegs` – Draw each particle as a chain of textured polygon segments.

`Yaw = n` – Horizontal angle of travel.

`VarYaw = n` – Random variation in `Yaw`, from 0 to `n`.

`Pitch = n` – Vertical angle of travel.

`VarPitch = n` – Random variation in `Pitch`, from 0 to `n`.

`Speed = n` – Particle speed.

`VarSpeed = n` – Random variation from 0 to `n`. The original description refers to `Pitch` here, possibly a typo for `Speed`.

`Life` – Particle lifetime in frames.

`VarLife = n` – Random variation in `Life`, from 0 to `n`.

`StartColor (r g b)` – Initial particle color.

`VarStartColor (r g b)` – Random variation in `StartColor`, from 0 to `r`, 0 to `g`, and 0 to `b` for the respective channels.

`EndColor (r g b)` – Final particle color.

`VarEndColor (r g b)` – Random variation in `EndColor`, from 0 to `r`, 0 to `g`, and 0 to `b` for the respective channels.

`Force (x y z)` – Force vector acting on the moving particle.

`Size` – Particle size.

`StartSize = n` – Initial particle size.

`VarStartSize = n` – Random variation in `StartSize`, from 0 to `n`.

`EndSize = n` – Final particle size (the original repeats “initial” here).

`VarEndSize = n` – Random variation in `EndSize`, from 0 to `n`.

If you specify `Size` alone, `StartSize = EndSize = Size`.

`SegmOffs` – Controls the overlap between successive polygons during movement. At `0.5`, each polygon covers exactly half of the next.

`SegmsMax` – Maximum number of polygons in one particle’s chain.

`Antialias` – Smooths points or lines.

`Move` – Defines functions that deflect particles from their trajectories.

You can define up to four stages:

`Type` – Motion type:

`Wave` – Motion governed by a waveform.

This section takes a single parameter, `WaveForm`, which describes the wave as explained above.

`WhirlVertical` – Vertical vortex.

Its only parameter is `WaveForm`, as above.

`WhirlHorizontal` – Horizontal vortex.

Its only parameter is `WaveForm`, as above.

`Dir` – Vector specifying the direction of the deflection selected by `Type`.

`VarDir` – Random variation in the `Dir` vector.

`Collide` – Simulates particle collisions with a predefined plane.

`PlaneAxis` – Normal to the collision plane.

`PlaneOffs` – Distance parameter of the plane.

`NumSparks` – Number of sparks or splashes created at the particle’s position on impact.

`Sparks` – Describes the new particle created on impact (see `Particles`).

### System effectors

System effectors define parameters and functions that other effectors reference. Their files are read-only and must be identical on all clients connected to the same server. The engine loads them once at startup and keeps them throughout the game session. Other effectors can be created and destroyed during play.

The system effectors are:

`Orients` - Defines sprite orientations for textured polygons. `PolyBlend` and `AnimPolyBlend` use this effector under the name `Orients`.

Its single `Orient` section defines three vectors forming the plane’s orientation matrix: `Forward`, `Left`, and `Up`.

If all three are zero vectors, the polygon lies parallel to the viewing plane.

`LightStyles` – Defines client-side light styles.

In the `LightStyle` section, `ValueString` specifies a light style as a string.

Monochrome format:

`'|i0|i1|i2|…|in|'`

`i0` through `in` are light intensity samples from 0 to 1, spaced 10 ms apart.

Color format:

`'|r0 g0 b0| r1 g1 b1| r2 g2 b2|…| rn gn bn|'`

`r0 g0 b0` through `rn gn bn` are red, green, and blue components sampled every 10 ms.

`SunFlares` – Simulates lens flare from a light source by modeling refraction through the elements of a camera lens.

`Flare` – Describes one lens element:

`Name` – Texture name.

`Location` – Flare position along the axis from the light source (`0`) to the camera (`1`).

`Scale` – Texture scale.

`Color` – Color of this flare.

#### Materials

`Materials` – Lists the materials available for the world and its objects.

`DeclareMaterial ‘Name’` – Declares a material named `Name`.

Declare `<Default>` first. Every effector without an explicit material assignment uses this material automatically.

`Type` – Material class. Supported types:

- `Stone` – Stone
- `Glass` – Glass
- `Wood` – Wood
- `Water` – Water
- `HotLava` – Hot lava
- `Metal` – Metal
- `Poison` – Toxic liquid
- `Soft` – Soft material

`Friction` – Friction against this surface.

`FootSound` – Sound of footsteps on this surface.

`HitSound` – Sound of landing on this surface after falling from a height.

`ExplodeSound` – Sound of a bullet striking this material.

#### Procedures

`Procedures` – Defines procedures that modify textures in real time.

The following procedures are implemented:

#### Water

`Water` – Simulates water.

`Water` shifts and rearranges bytes in a paletted texture according to a wave pattern, simulating refraction in water.

`USize` – Texture width (`4 <= USize <= 256`).

`VSize` – Texture height (`4 <= VSize <= 256`).

`WaveAmplitude` – Wave amplitude (0–255).

`FrameRate` – Frame rate in frames per second.

`Drop 'Type'` – Defines the distortion applied to the texture. `Type` selects the effect.

Each effect changes the depth (height) of the affected surface every frame according to its own pattern.

The default surface height is **128**. Keep this in mind when setting `Depth`.

`X and Y` – Position of the disturbance in texture coordinates. On a 256×256 texture, neither coordinate may exceed 255.

The remaining parameters depend on the disturbance type:

`FixedDepth` – Sets the surface height to a fixed value.

`Depth` – Depth value.

`PhaseSpot` – Shakes the surface at frequency `Speed` and phase `Phase`.

`Speed` – Oscillation frequency.

`Phase` – Phase.

`ShallowSpot` – Like `PhaseSpot`, at half amplitude.

`Speed` – Oscillation frequency.

`Phase` – Phase.

`HalfAmpl` - Like `PhaseSpot`, using depth values above 128.

`Speed` – Oscillation frequency.

`Phase` – Phase.

`RandomMover` – Creates waves moving in random directions at `Speed`.

`Speed` – Movement speed.

`Depth` – Wave depth.

`FixedRandomSpot` – Varies the depth randomly at a fixed point.

No additional parameters.

`Whirly` – Moves waves in a circle at speed `Speed` and phase `Phase`.

`Speed` – Movement speed.

`Phase` – Starting position on the orbit.

`Depth` – Depth.

`SizeX` – Horizontal radius.

`SizeY` – Vertical radius.

`HorizontalLine` – Sets surface depth to `Depth` along a horizontal line.

`Depth` – Depth.

`SizeX or Size` – Line length.

`VerticalLine` – Sets surface depth to `Depth` along a vertical line.

`Depth` – Depth.

`SizeY or Size` – Line length.

`DiagonalLine1` – Sets surface depth to `Depth` along a `/` diagonal.

`Depth` – Depth.

`SizeX or Size` – Line length.

`DiagonalLine2` – Sets surface depth to `Depth` along a `\` diagonal.

`Depth` – Depth.

`SizeX or Size` – Line length.

`HorizontalOsc` – Oscillates surface depth along a horizontal line at frequency `Speed` and phase `Phase`.

`Speed` – Oscillation frequency.

`Phase` – Oscillation phase.

`SizeX or Size` – Line length.

`VerticalOsc` – Oscillates surface depth along a vertical line at frequency `Speed` and phase `Phase`.

`Speed` – Oscillation frequency.

`Phase` – Oscillation phase.

`SizeY or Size` – Line length.

`DiagonalOsc1` – Oscillates surface depth along a `/` diagonal at frequency `Speed` and phase `Phase`.

`Speed` – Oscillation frequency.

`Phase` – Oscillation phase.

`SizeX or Size` – Line length.

`DiagonalOsc2` – Oscillates surface depth along a `\` diagonal at frequency `Speed` and phase `Phase`.

`Speed` – Oscillation frequency.

`Phase` – Oscillation phase.

`SizeX or Size` – Line length.

`AreaClamp` – Sets the surface to `Depth` around the perimeter of a square with dimensions `SizeX` and `SizeY`.

`Depth` – Depth.

`SizeX or Size` – Side length of the square.

`RainDrops` – Sets the surface to `Depth` at random points within a `SizeX` by `SizeY` rectangle.

`Depth` – Depth value.

`SizeX` – Area width.

`SizeY` – Area height.

`LeakyTap` – Drops water at a fixed position with strength `Depth`, interval `Speed`, and phase `Phase`.

`Depth` – Depth of the falling drop.

`Speed` – Drop frequency.

`Phase` – Phase.

`DrippyTap` – Like `LeakyTap`, with irregular intervals (random phase).

`Depth` – Depth of the falling drop.

`Speed` – Drop frequency.

`Phase` – Phase.

#### WaterPhong

`WaterPhong` – Simulates water with Phong lighting on waves (`PseudoPhong`).

Because `WaterPhong` simulates Phong shading on the wave itself, it imposes fewer requirements on the source texture than `Water`.

`USize` – Texture width (`4 <= USize <= 256`).

`VSize` – Texture height (`4 <= VSize <= 256`).

`WaveAmplitude` – Wave amplitude (0–255).

`FrameRate` – Frame rate in frames per second.

`BumpMapLight` – Angle at which light strikes the surface.

`BumpMapAngle` – Viewing angle, which determines where highlights appear on the wave.

`PhongRange` – Step size for scaling highlights (the range of highlight colors).

`PhongSize` – Maximum highlight level.

`Drop 'Type'` – Defines a distortion effect as described under [Water](#water).

#### Sparks

`Sparks` – Creates a range of spark-based effects.

The spark type determines how sparks behave on the texture surface. They fade gradually at a rate set by `Heat`.

`Rising` selects between two algorithms. When enabled, sparks move upward as they fade.

Combine different spark types or vary their parameters to create distinctive effects.

The result depends heavily on the source texture’s palette. Gradient palettes are the most common choice.

`USize` – Texture width (`4 <= USize <= 256`).

`VSize` – Texture height (`4 <= VSize <= 256`).

`FrameRate` – Frame rate in frames per second.

`LimitSparks` – Maximum number of sparks.

`Rising` – Sparks rise, leaving a fading trail.

`Spark 'Name'` – Defines how sparks are drawn and thus how the texture looks.

`Name` selects the spark type (see below).

`Heat` – Initial brightness for most spark types.

`X and Y` – Position of the disturbance in texture coordinates. For a 256×256 texture, neither coordinate may exceed 255.

The remaining parameters depend on the spark type.

Available types:

`Burn` – A stationary spark of random intensity. Looks best with `Rising` enabled.

`Sparkle` – A spark that jitters randomly within `SizeX` and `SizeY`.

Its intensity is `Heat`.

`Pulse` – A stationary spark of increasing intensity. `Frequency` sets the pulse rate.

`Signal` – Similar to `Burn`. `Frequency` controls how fast the intensity changes. `Age` controls the duty cycle: higher values produce shorter, stronger flashes.

Each new pulse starts at a random intensity.

`Blaze` – Emits sparks from a single point in different directions.

`OzHasSpoken` – Simple sparks that rise and fade.

`Cone` – Like `Blaze`, with gravity varying from spark to spark.

`BlazeLeft, BlazeRight` – Simple bursts to the left and right, respectively.

`Cylinder` – Sparks orbit a horizontal cylinder at `HorizSpeed`.

`Size` – Amplitude of movement.

`Heat` – Minimum intensity at the edge of the cylinder, creating a pseudo-3D effect.

`Cylinder3D` – Like `Cylinder`, with back-face culling.

`Lissajous` – `Size` sets the amplitude of an orbit at frequency `Frequency`. `HorizSpeed` and `VertSpeed` independently control the horizontal and vertical frequencies.

As with `Cylinder`, spark intensity varies with the phase of horizontal movement, using `Heat` as the reference value.

`Jugglers` – `Size` sets the amplitude of the vertical sinusoidal `Pattern` wave at frequency `Frequency`.

`Emit` – Sparks start at intensity `Heat`, move in the direction set by `HorizSpeed` and `VertSpeed`, and fade at rate `Frequency`.

`Fountain` – Like `Emit`, with gravity acting on the sparks.

This works particularly well for streams of lava or water.

`Flocks` – A randomly moving group of sparks inside a sphere of radius `Area`, with intensity `Heat` and lifetime `Life`.

`Eels` – Random clouds of sparks traveling in straight lines with intensity `Heat` and lifetime `Life`.

`Organic` – Fast-rising sparks with V-shaped bends.

`WanderOrganic` – Twisting organic sparks.

`RandomCloud` – Twisting clouds rising at double speed.

`CustomCloud` – Clouds controlled by `HorizSpeed` and `VertSpeed`. Sparks brighten as they move, then disappear. `Life` sets their lifetime.

`LocalCloud` – Like `CustomCloud`, but each spark starts at a random point within the square region `Area`.

`Stars` – Stars that flare up and fade away.

`LineLightning` – An electrical discharge starting at `(X, Y)` and spanning `(SizeX, SizeY)`.

The lowest `Frequency` value produces a continuous discharge.

`RampLightning` – Like `LineLightning`, but the discharge weakens toward its endpoint.

`SphereLightning` – Spherically symmetrical discharges of diameter `Size`.

`Wheel` – Sparks move outward along a circular orbit of size `Area`, covering a path of length `Size`. `Phase` sets the initial angle and `Frequency` the rotation speed.

`Gametes` – Random clouds traveling in straight lines with initial intensity `Heat` and lifetime `Life`.

`Sprinkler` – Upward jets in waves. `Frequency` controls how quickly the starting angle changes. `Phase` sets the relative phase.

#### Bump

`Bump` – Calculates texture relief and dynamic Phong lighting.

## Effectors and procedures

Basic effects for use in Hired Team.

This list covers only the `/EFFECTORS/VICONT` directory and the `PROCEDURE` effector.

### Standard effects

| Name | Effector | Base texture | Appearance | Procedure |
| --- | --- | --- | --- | --- |
| PoolN01 | Liquid | T98/FLOR05A3 | Puddle of green splatter in Trial Installation. | ProForPool01 |
| MorphN01 | Morphing | T07/TRDR01N0 | Slight sinusoidal tremor. |  |
| MorphN02 | Morphing | T14/COOLR01A? | Slight sinusoidal tremor with an animated spinning fan. |  |
| MorphN03 | Morphing | T10/WATR02C8 | “Breathing” flesh. |  |
| MorphN04 | Morphing | T10/WATR02C8 | “Breathing” flesh. |  |
| MorphN05 | Morphing | T10/WATR02C1 | Light blue “breathing” flesh. |  |
| MorphN06 | Morphing | T09/LITE03V0 | Brown metal. |  |
| MorphN07 | Morphing | T10/WATR02C3 | Blue “breathing” flesh. |  |
| FlagPink | Flag | T13/FLAG01V0 | Clean pink flag, fluttering. |  |
| FlagPurple | Flag | T13/FLAG01V1 | Clean purple flag, fluttering. |  |
| FlagBlue | Flag | T13/FLAG01V2 | Clean blue flag, fluttering. |  |
| FlagGreen | Flag | T13/FLAG01V3 | Clean green flag, fluttering. |  |
| FlagYellow | Flag | T13/FLAG01V4 | Clean yellow flag, fluttering. |  |
| FlagPinkDirt | Flag | T13/FLAG01V5 | Dirty pink flag, fluttering. |  |
| FlagPurpleDirt | Flag | T13/FLAG01V6 | Dirty purple flag, fluttering. |  |
| FlagBlueDirt | Flag | T13/FLAG01V7 | Dirty blue flag, fluttering. |  |
| FlagGreenDirt | Flag | T13/FLAG01V8 | Dirty green flag, fluttering. |  |
| FlagYellowDirt | Flag | T13/FLAG01V9 | Dirty yellow flag, fluttering. |  |
| FlagPinkDirtHole | Flag | T13/FLAG01VA | Dirty pink flag with holes, fluttering. |  |
| FlagPurpleDirtHole | Flag | T13/FLAG01VB | Dirty purple flag with holes, fluttering. |  |
| FlagBlueDirtHole | Flag | T13/FLAG01VC | Dirty blue flag with holes, fluttering. |  |
| FlagGreenDirtHole | Flag | T13/FLAG01VD | Dirty green flag with holes, fluttering. |  |
| FlagYellowDirtHole | Flag | T13/FLAG01VE | Dirty yellow flag with holes, fluttering. |  |
| RedCTFFlagN01 | Flag | T22/GOLD01Y1 | Red CTF flag. |  |
| BlueCTFFlagN01 | Flag | T22/GOLD01Y1 | Blue CTF flag. |  |
| RedBaseN01 | Flag | T22/GOLD01Y1 | CTF decoration. |  |
| BlueBaseN01 | Flag | T22/GOLD01Y1 | CTF decoration. |  |
| FogN01 | Fog | -- | Thin white fog. |  |
| FogN02 | Fog | -- | Medium white fog, pulsing. |  |
| FogN03 | Fog | -- | Very dense white fog. |  |
| FogN04 | Fog | -- | Thin yellow fog. |  |
| FogN05 | Fog | -- | Very dense light blue fog. |  |
| FogN06 | Fog | -- | Thin infernal red fog. |  |
| FogN07 | Fog | -- | Dense infernal red fog. |  |
| FogN08 | Fog | -- | Dense orange fog. |  |
| FogN09 | Fog | -- | Dense orange fog, pulsing. |  |
| FogN10 | Fog | -- | Thin orange fog. |  |
| FogN11 | Fog | -- | Medium blue fog. |  |
| FogN12 | Fog | -- | Medium green fog. |  |
| FogN13 | Fog | -- | Dense yellow fog. |  |
| FogN50 | Fog | -- | Thin red fog from above. |  |
| FogN51 | Fog | -- | Medium blue fog from above. |  |
| FogN52 | Fog | -- | Medium white fog from above. |  |
| TlN01 | Translut | T07/GLAS02E0 | Plain gray, transparency 0.8. |  |
| TlN02 | Translut | T07/GLAS02E3 | Gray with a grid, transparency 0.3. |  |
| TlN03 | Translut | T07/GLAS01C0 | Plain light blue, transparency 0.3. |  |
| TlN04 | Translut | T07/GLAS01C3 | Light blue with a grid, transparency 0.3. |  |
| TlN05 | Translut | T07/GLAS02E0 | Plain gray, transparency 0.3. |  |
| TlN07 | Translut | T22/GLAS02E0 | Stained glass, transparency 0.7. |  |
| TlN08 | Translut | T22/GLAS02E0 | Stained glass, transparency 0.4. |  |
| FlowN01 | Translut | T22/FIRE01V0 | Light blue beam, 120. |  |
| FlowN02 | Translut | T22/FIRE02R0 | Yellow beam, 320. |  |
| OverFlareN01 | Translut |  | Blue. |  |
| OverFlareN02 | Translut |  |  |  |
| OverFlareN03 | Translut |  |  |  |
| OverFlareN04 | Translut |  |  |  |
| TeslaN01 | Translut | -- | Transparent yellow Tesla effect. |  |
| T00/CLIP.tga | Tech | T00/CLIP | Visible and transparent. Blocks everything (`TRANS`, `DETAIL`). |  |
| T00/PORTAL.tga | Tech | T00/PORTAL | Visible cutout. Blocks everything except the player. |  |
| T00/CLGAUGE.tga | Tech | T00/CLGAUGE | Set `PLAYERCLIP`, `NoDraw`, and `TRANS` to block the player. |  |
| ArowN01 | Translut | T14/AROW01A? | Sideways arrow. |  |
| MirrorN01 | Portal | -- | Plain mirror, reflection 0 (i.e., 100%). |  |
| MirrorN02 | Portal | -- | Textured mirror. |  |
| MirrorN03 | Portal | T22/GLAS01P1 | Mirror with a stained-glass texture. |  |
| JumpArowN01 | Jumpadd | -- | Jump pad arrows. |  |
| JumpArowN02 | Jumpadd | -- | Jump pad arrows. |  |
| JumpArowN03 | Jumpadd | -- | Jump pad arrows. |  |
| JumpArowN04 | Jumpadd | -- | Jump pad arrows. |  |
| Nomark01 | Nomark | T27/MNTS03Y1 | Mountains with the `NOMARK` flag. |  |
| T12/HOLE????.tga | Transhol | -- | Set of cutouts with names matching the effectors. |  |
| ScrollN01 | Scroll | T08/ROLL04E7 | Conveyor belt. |  |
| ScrollN02 | Scroll | -- | `LavaN01` flowing downward. |  |
| ScrollN03 | Scroll | T22/GOLD01Y1 | Red CTF decoration. |  |
| ScrollN04 | Scroll | T22/GOLD01Y1 | Blue CTF decoration. |  |
| FA01N01 | Lena | -- | Highlight on `T24/BRICK15.tga` from `T10/WATR01C5.tga`. |  |
| FA01N02 | Lena | -- | Highlight on `T08/DANG01K0.tga` from `T10/WATR01C5.tga`. |  |
| FA01N03 | Lena | -- | Highlight on `T05/FLOR03G0.tga` from `T10/WATR01C5.tga`. |  |
| FA01N04 | Lena | -- | Highlight on `T05/FLOR04N0.tga` from `T10/WATR01C5.tga`. |  |
| FA01N05 | Lena | -- | Highlight on `T09/LITE03V0.tga` from `T10/WATR01C5.tga`. |  |
| FA01N06 | Lena | -- | Highlight on `T01/METL02C1.tga` from `T10/WATR01C5.tga`. |  |
| EnvN01 | Env | -- | Environment mapping on gold. |  |
| EnvN02 | Env | -- | Environment mapping on patterned gold. |  |
| EnvN03 | Env | Tech_2/t2_1b4 | Environment mapping on gray metal. |  |
| EnvN04 | Env | Casper/stseil_1_128 | Environment mapping on a patterned texture. |  |
| EnvN05 | Env | -- | Environment mapping on stained glass. |  |
| Tesla1 - 4 |  |  | Transparent discharge and lightning effects. |  |
| LightingN01 | Lighting | -- | Light blue lightning against a brown background. |  |

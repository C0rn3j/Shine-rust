# SES — effector scripts

`Effectors/**/*.ses` defines named materials for surfaces, models, sprites
and the UI. A file can contain many `.Effector` definitions. Look up the
quoted name from [SLV](SLV.md) or [SMD](SMD.md) independently of the
script filename. The [native index](../../src/renderer/formats/effector.rs)
keeps the first definition encountered for a name.

The tokenizer folds ASCII case, treats `//` and `;` as line comments outside
quotes, keeps single-quoted strings together across whitespace and lines,
and splits `(`, `)` and `=` into separate tokens. Match nested parentheses
to find the end of each body. A compact version of `Cursor` from
`Effectors/RudyBear/Menus.ses`:

```text
.StartScript
.Effector 'Cursor'
(
  Params ( Cull = TwoSided NoMipmaps Sort = Opaque )
  Layer '0'
  (
    Map = Interface/STiface
    Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA'
    AlphaGen = FromClient
    RGBGen = FromClient
    NoDepthTest
  )
)
.EndScript
```

`Params` applies to the whole effector. Each numbered `Layer` supplies
a render pass. Here `Map` selects entry `STiface` in [Interface.stx](STX.md),
`Blend` supplies source and destination factors, and the client supplies
color and opacity. Standalone flags coexist with assignments and quoted
arguments. Preserve pass order and repeated directives.

Other sources include `$lightmap` (level lighting), procedural maps such
as `Water::Pattern01`, and animated `Sequence` blocks. For example,
`Maps = gfx/rl_expl##01_13` expands to `gfx/rl_expl01` through
`gfx/rl_expl13` inclusive. The number of `#` characters gives the minimum
digit width. `TexCoordMod` can transform UVs per layer.

The [material readers](../../src/renderer/formats/resource.rs) recognize
specific combinations of directives. Indexing a balanced definition alone
does not establish rendering support for all its layers.

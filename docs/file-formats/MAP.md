# MAP — bot navigation and logic

Shine uses two entity schemas with this extension. Both store successive
`{ "key" "value" … }` records. The [bot reader](../../src/engine/bot_logic.rs)
skips whitespace and `//` comments outside quotes, retains byte strings
and uses `classname` to identify records. Numeric vectors and ID lists are
whitespace-separated **inside** the quotes.

## `BotMaps/<level>_rmp.map`

Each of the 31 local levels has a reference map. `worldspawn` records
settings such as gravity and air acceleration. A shortened example from
`enter_rmp.map`:

```text
{
  "classname" "refpoint"
  "origin" "-260.1 -864.2 34.0"
  "num" "0"
  "nofneis" "3"
  "referenceneis" "1 13 14 "
}
```

Build an ID table from `num` before resolving links; IDs can differ from
file positions. `origin` is a world-space XYZ point. `nofneis` counts
neighbor IDs in `referenceneis`; the native patrol graph uses at most 30.
`nmgmlinks` counts moving-ground links `mgmlink0`, `mgmlink1`, etc.,
each containing a target point ID and frame index.

`refpointcluster` has its own `num` and `origin`. Resolve `points` in the
point ID table and `neiclusters` in the cluster ID table.

## `Scripts/<bot>.map`

The five local scripts define AI behavior. `worldspawn` can specify a
model. In `mario.map`, `AI_Ideal_Instruction` lists `eventtypes` and
`event0subtypes`, `event1subtypes`, etc. The suffix number indexes the
position in the list: if `eventtypes` begins `3 4`, `event0subtypes`
refers to event type 3.

`AI_Ideal_Rule` uses `senttypes` and `sent0subtypes` in the same pattern
and can name an `evaluation_procedure`. Other classes include
`AI_Ideal_Sentence`, `AI_Ideal_Circumstance`, `AI_Ideal_Objective` and
`AI_Ideal_Procedure`. See [AI debugging](../AI-DEBUGGING.md) for how
rule evaluation is traced and [INI](INI.md) for the companion messages.

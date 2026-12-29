# Game documentation

These notes describe static reverse engineering, implementation status and
handoffs. Historical findings and proposed designs are not proof of runtime
equivalence; consult each document's stated limitations.

- [Shine file formats](file-formats/README.md), including [levels](file-formats/SLV.md),
  [effectors](file-formats/SES.md), [textures](file-formats/STX.md) and [demos](file-formats/SDM.md)
- [ShineMap guide](ShineMap.md), [runtime audit](ShineMap-audit.md),
  [Rust compiler checklist](ShineMap-implementation.md) and [compiler research](ShineMap-compiler.md)
- [Movement, gravity and collision](PHYSICS-RE.md)
- [Patch collision](PATCH-COLLISION-RE.md)
- [Native runtime parity checklist](TODO_AI.md)
- [Startup](STARTUP-RE.md), [AVI](AVI-RE.md), [sound](SOUND-RE.md),
  [HUD](HUD-RE.md), and [network](NETWORK-RE.md) research
- [First-person viewmodels, fire effects & dynamic lights](FIRST-PERSON-WEAPONS-AND-DLIGHTS-RE.md)
- [Pickups, items & model lighting](PICKUP-RENDERING-RE.md)
- [SMD animation blending & surface marks](SMD-ANIMATION-AND-MARKS-RE.md)
- [Smoke trails, debris trails & sorted billboard queue](SMOKE-TRAILS-AND-SPRITE-QUEUE-RE.md)
- [Master-server protocol](MASTER-PROTOCOL.md) and [implementation](MASTER-SERVER.md)
- [Headless gameplay simulation checklist](HEADLESS-SIMULATION.md)
- [Native networking proposal](NATIVE-NETWORKING.md)
- [Research history](RESEARCH-HISTORY.md)

The project overview and build instructions remain in [the root README](../README.md);
progress manifests and their format are in [progress](../progress/README.md).

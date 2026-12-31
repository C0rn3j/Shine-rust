//! Bot script `.map` parser, roster entries, refpoint clusters, and patrol graphs.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogicEntity {
    /// Ordered pairs are retained, including unknown and duplicate keys.
    pub fields: Vec<(Vec<u8>, Vec<u8>)>,
}

impl LogicEntity {
    pub fn get(&self, key: &[u8]) -> Option<&[u8]> {
        self.fields.iter().rev()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_slice())
    }
}

/// One subscription prepared by CIdeal_Instruction_Object setup.
/// This represents registration only; objective selection and callback
/// execution are separate parts of the original engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstructionSubscription {
    pub event_type: u8,
    pub subtypes: Vec<u8>,
}

/// Read the six event slots used by ShineEng's instruction object.
///
/// The object initializes type and subtype bytes to 0xff; setup walks until
/// that sentinel and registers only event types 1..=40. Each subtype slot
/// occupies 16 bytes in the original object, including its terminating 0xff.
/// We reject unsafe/ambiguous input instead of reproducing unchecked writes.
pub fn instruction_subscriptions(entity: &LogicEntity) -> Option<Vec<InstructionSubscription>> {
    if !entity.get(b"classname")?.eq_ignore_ascii_case(b"AI_Ideal_Instruction") { return None; }
    fn bytes(input: &[u8], max: usize) -> Option<Vec<u8>> {
        let values = std::str::from_utf8(input).ok()?.split_ascii_whitespace()
            .map(str::parse::<u8>).collect::<Result<Vec<_>, _>>().ok()?;
        if values.len() > max || values.contains(&255) { return None; }
        Some(values)
    }
    let types = bytes(entity.get(b"eventtypes").unwrap_or(b""), 6)?;
    let mut subscriptions = Vec::new();
    for (index, event_type) in types.into_iter().enumerate() {
        let key = format!("event{index}subtypes");
        let subtypes = bytes(entity.get(key.as_bytes()).unwrap_or(b""), 15)?;
        if (1..=40).contains(&event_type) && !subtypes.is_empty() {
            subscriptions.push(InstructionSubscription { event_type, subtypes });
        }
    }
    Some(subscriptions)
}

/// Routes an event to registered instruction records. This implements the
/// type/subtype selection only: native objective gating, event lifetime,
/// delivery order, and sentence callback execution are not modeled.
#[derive(Clone, Debug, Default)]
pub struct InstructionEventRouter {
    routes: std::collections::HashMap<(u8, u8), Vec<usize>>,
}

/// Update the button state byte used by ShineEng 0x100f7ae0.
/// Bits 0, 1 and 2 mean held, pressed and released, respectively.
pub fn update_command_button(state: &mut u8, down: bool) {
    if down {
        if *state & 1 == 0 { *state |= 3; }
    } else if *state & 1 != 0 {
        *state = (*state & !1) | 4;
    }
}

/// Encode the attack button as in ShineEng 0x100f7d50.
/// The pressed edge is consumed, while held and released are preserved.
pub fn consume_attack_command(state: &mut u8) -> u8 {
    let command = u8::from(*state & 3 != 0);
    *state &= !2;
    command
}

impl InstructionEventRouter {
    /// Build atomically: a malformed instruction rejects the whole router.
    pub fn from_entities(entities: &[LogicEntity]) -> Result<Self, usize> {
        let mut router = Self::default();
        for (index, entity) in entities.iter().enumerate() {
            if !entity.get(b"classname").is_some_and(|c| c.eq_ignore_ascii_case(b"AI_Ideal_Instruction")) {
                continue;
            }
            let subscriptions = instruction_subscriptions(entity).ok_or(index)?;
            for subscription in subscriptions {
                for subtype in subscription.subtypes {
                    router.routes.entry((subscription.event_type, subtype)).or_default().push(index);
                }
            }
        }
        Ok(router)
    }

    /// Deliver the matching record indices to a caller-provided handler.
    /// This does not claim the native engine's ordering or lifecycle.
    pub fn dispatch(&self, event_type: u8, subtype: u8, mut handler: impl FnMut(usize)) {
        if let Some(matches) = self.routes.get(&(event_type, subtype)) {
            for &index in matches { handler(index); }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogicParseError {
    pub offset: usize,
    pub message: &'static str,
}

/// One `BotEasy`/`BotMedium`/`BotHard`/`BotImpossible` argument.
/// Unknown options are preserved because their engine semantics are not yet known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BotRosterEntry {
    pub logic: Vec<u8>,
    pub options: Vec<(Vec<u8>, Vec<u8>)>,
}

impl BotRosterEntry {
    pub fn parse(input: &[u8]) -> Option<Self> {
        let mut words = input.split(u8::is_ascii_whitespace).filter(|word| !word.is_empty());
        let logic = words.next()?.to_vec();
        let mut options: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        for word in words {
            if let Some(at) = word.iter().position(|&b| b == b'=') {
                if at == 0 || at + 1 == word.len() { return None; }
                options.push((word[..at].to_vec(), word[at + 1..].to_vec()));
            } else {
                // Shipped display names include spaces, e.g. n=Rock Ray.
                let (_, value) = options.last_mut()?;
                value.push(b' ');
                value.extend_from_slice(word);
            }
        }
        Some(Self { logic, options })
    }

    pub fn option(&self, key: &[u8]) -> Option<&[u8]> {
        self.options.iter().rev().find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_slice())
    }

    /// Formats this roster entry back into the space-delimited spec accepted by [`Self::parse`].
    pub fn format_spec(&self) -> String {
        let mut out = String::from_utf8_lossy(&self.logic).into_owned();
        for (k, v) in &self.options {
            out.push(' ');
            out.push_str(&String::from_utf8_lossy(k));
            out.push('=');
            out.push_str(&String::from_utf8_lossy(v));
        }
        out
    }
}

#[test]
fn bot_roster_entry_format_spec_round_trips() {
    let raw = b"Baster t=2 s=6 n=Rock Ray";
    let parsed = BotRosterEntry::parse(raw).expect("parse roster entry");
    let spec = parsed.format_spec();
    assert_eq!(spec, "Baster t=2 s=6 n=Rock Ray");
    assert_eq!(BotRosterEntry::parse(spec.as_bytes()), Some(parsed));
}

/// Parse brace-delimited records with quoted byte strings and `//` comments.
/// Text is kept as bytes because game assets need not be UTF-8.
pub fn parse(input: &[u8]) -> Result<Vec<LogicEntity>, LogicParseError> {
    struct Reader<'a> { input: &'a [u8], pos: usize }
    impl Reader<'_> {
        fn skip(&mut self) {
            loop {
                while self.input.get(self.pos).is_some_and(u8::is_ascii_whitespace) { self.pos += 1; }
                if self.input.get(self.pos..self.pos + 2) != Some(b"//") { break; }
                while self.input.get(self.pos).is_some_and(|&b| b != b'\n') { self.pos += 1; }
            }
        }
        fn error(&self, message: &'static str) -> LogicParseError {
            LogicParseError { offset: self.pos, message }
        }
        fn quoted(&mut self) -> Result<Vec<u8>, LogicParseError> {
            self.skip();
            if self.input.get(self.pos) != Some(&b'"') { return Err(self.error("expected quoted string")); }
            self.pos += 1;
            let start = self.pos;
            while self.input.get(self.pos).is_some_and(|&b| b != b'"') { self.pos += 1; }
            if self.pos == self.input.len() { return Err(self.error("unterminated quoted string")); }
            let value = self.input[start..self.pos].to_vec();
            self.pos += 1;
            Ok(value)
        }
    }
    let mut r = Reader { input, pos: 0 };
    let mut entities = Vec::new();
    loop {
        r.skip();
        match r.input.get(r.pos) {
            None => return Ok(entities),
            Some(b'{') => r.pos += 1,
            _ => return Err(r.error("expected entity opening brace")),
        }
        let mut fields = Vec::new();
        loop {
            r.skip();
            match r.input.get(r.pos) {
                Some(b'}') => { r.pos += 1; break; }
                None => return Err(r.error("unterminated entity")),
                _ => {
                    let key = r.quoted()?;
                    let value = r.quoted()?;
                    fields.push((key, value));
                }
            }
        }
        entities.push(LogicEntity { fields });
    }
}

/// Cluster record (`classname "refpointcluster"`) from a shipped `BotMaps/*_rmp.map`.
#[derive(Clone, Debug, PartialEq)]
pub struct RefPointCluster {
    pub origin: [f32; 3],
    pub points: Vec<usize>,
    pub neighbor_clusters: Vec<usize>,
}

fn parse_borrowed<'a>(input: &'a [u8]) -> Result<Vec<Vec<(&'a [u8], &'a [u8])>>, LogicParseError> {
    struct Reader<'a> { input: &'a [u8], pos: usize }
    impl<'a> Reader<'a> {
        fn skip(&mut self) {
            loop {
                while self.input.get(self.pos).is_some_and(u8::is_ascii_whitespace) { self.pos += 1; }
                if self.input.get(self.pos..self.pos + 2) != Some(b"//") { break; }
                while self.input.get(self.pos).is_some_and(|&b| b != b'\n') { self.pos += 1; }
            }
        }
        fn error(&self, message: &'static str) -> LogicParseError {
            LogicParseError { offset: self.pos, message }
        }
        fn quoted(&mut self) -> Result<&'a [u8], LogicParseError> {
            self.skip();
            if self.input.get(self.pos) != Some(&b'"') { return Err(self.error("expected quoted string")); }
            self.pos += 1;
            let start = self.pos;
            while self.input.get(self.pos).is_some_and(|&b| b != b'"') { self.pos += 1; }
            if self.pos == self.input.len() { return Err(self.error("unterminated quoted string")); }
            let value = &self.input[start..self.pos];
            self.pos += 1;
            Ok(value)
        }
    }
    let mut r = Reader { input, pos: 0 };
    let mut entities = Vec::new();
    loop {
        r.skip();
        match r.input.get(r.pos) {
            None => return Ok(entities),
            Some(b'{') => r.pos += 1,
            _ => return Err(r.error("expected entity opening brace")),
        }
        let mut fields = Vec::new();
        loop {
            r.skip();
            match r.input.get(r.pos) {
                Some(b'}') => { r.pos += 1; break; }
                None => return Err(r.error("unterminated entity")),
                _ => {
                    let key = r.quoted()?;
                    let value = r.quoted()?;
                    fields.push((key, value));
                }
            }
        }
        entities.push(fields);
    }
}

fn get_field<'a>(fields: &[(&'a [u8], &'a [u8])], key: &[u8]) -> Option<&'a [u8]> {
    fields.iter().rev()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| *v)
}

/// Parses `refpointcluster` records alongside `refpoint` indices from a `BotMaps/*_rmp.map`.
pub fn refpoint_clusters(input: &[u8]) -> Option<Vec<RefPointCluster>> {
    let entities = parse_borrowed(input).ok()?;
    refpoint_clusters_from_entities(&entities)
}

fn refpoint_clusters_from_entities(entities: &[Vec<(&[u8], &[u8])>]) -> Option<Vec<RefPointCluster>> {
    use std::collections::HashMap;
    let mut point_ids = HashMap::new();
    for entity in entities.iter().filter(|e| get_field(e, b"classname").is_some_and(|c| c.eq_ignore_ascii_case(b"refpoint"))) {
        let text = |key: &[u8]| std::str::from_utf8(get_field(entity, key)?).ok();
        let id: u32 = text(b"num")?.parse().ok()?;
        let next = point_ids.len();
        point_ids.insert(id, next);
    }
    refpoint_clusters_with_point_ids(entities, &point_ids)
}

fn refpoint_clusters_with_point_ids(
    entities: &[Vec<(&[u8], &[u8])>],
    point_ids: &std::collections::HashMap<u32, usize>,
) -> Option<Vec<RefPointCluster>> {
    use std::collections::HashMap;
    let mut cluster_ids = HashMap::new();
    let mut raw = Vec::new();
    for entity in entities.iter().filter(|e| get_field(e, b"classname").is_some_and(|c| c.eq_ignore_ascii_case(b"refpointcluster"))) {
        let text = |key: &[u8]| std::str::from_utf8(get_field(entity, key)?).ok();
        let id: u32 = text(b"num")?.parse().ok()?;
        let coords: Vec<f32> = text(b"origin")?.split_ascii_whitespace()
            .map(str::parse).collect::<Result<_, _>>().ok()?;
        if coords.len() != 3 || coords.iter().any(|v| !v.is_finite()) { return None; }
        let pts: Vec<usize> = text(b"points").unwrap_or("").split_ascii_whitespace()
            .filter_map(|s| s.parse::<u32>().ok().and_then(|pid| point_ids.get(&pid).copied()))
            .collect();
        let neis: Vec<u32> = text(b"neiclusters").unwrap_or("").split_ascii_whitespace()
            .filter_map(|s| s.parse::<u32>().ok())
            .collect();
        cluster_ids.insert(id, raw.len());
        raw.push(([coords[0], coords[1], coords[2]], pts, neis));
    }
    Some(raw.into_iter().map(|(origin, points, neis)| RefPointCluster {
        origin,
        points,
        neighbor_clusters: neis.into_iter().filter_map(|nid| cluster_ids.get(&nid).copied()).collect(),
    }).collect())
}

/// One serialized moving-ground frame from a BotMaps refpoint. The six float
/// fields and state are retained in file order; their full runtime semantics
/// have not yet been established.
#[derive(Clone, Debug, PartialEq)]
pub struct MovingGroundFrame {
    pub values: [f32; 6],
    pub state: i32,
    pub target_ids: Vec<u32>,
}

/// Serialized `mgmlink` target and frame index, prior to pointer fixup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MovingGroundLink {
    pub target_id: u32,
    pub frame_index: i32,
}

/// Reference-point links from a shipped BotMaps file. These are used as an
/// approximate patrol graph, not as a reconstruction of the native AI.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LedgeDropPoint {
    pub origin: [f32; 3],
    /// Outward drop direction bits (`envpoiflags & 0xc0`: `0x00`=+X, `0x40`=-X, `0x80`=+Y, `0xc0`=-Y).
    pub facing_bits: u8,
}

#[derive(Clone, Debug, Default)]
pub struct PatrolPoint {
    pub origin: [f32; 3],
    pub neighbors: Vec<usize>,
    /// Number of leading entries in `neighbors` that come from static `referenceneis`
    /// (`CRefPoint::bNeighbor_count`), before any appended `mgmlink` / `mgmframe` targets.
    pub static_neighbor_count: usize,
    /// Original `num`, retained independently of the in-memory graph index.
    pub source_id: u32,
    /// Serialized mover identity, not yet resolved to a runtime entity.
    pub ground_class: Option<Vec<u8>>,
    pub ground_num: Option<i32>,
    pub ground_target_name: Option<Vec<u8>>,
    /// Waypoint offset relative to its attached mover entity's origin (`aCargo_origin`).
    pub cargo_origin: Option<[f32; 3]>,
    pub moving_ground_links: Vec<MovingGroundLink>,
    /// Resolved `(target_node_idx, frame_index)` pairs from `mgmlink*` in file order.
    pub resolved_mgm_links: Vec<(usize, i32)>,
    /// Per-frame targets remain grouped; `neighbors` also contains their
    /// flattened union for the existing pathfinder.
    pub moving_ground_frames: Vec<MovingGroundFrame>,
    /// Resolved target indices from `mgmframe*` entries with `state != 1` (exit frames).
    pub resolved_mgm_frame_exits: Vec<usize>,
    /// Resolved target indices from ALL `mgmframe*` entries in file order (regardless of `state`),
    /// used by `CollectWaypointsBfs` (`0x1010cc20`).
    pub resolved_mgm_frame_targets: Vec<usize>,
    /// Optional `radius` field from `BotMaps/*_rmp.map` (0.0 when omitted).
    pub radius: f32,
    /// True when any `trigger{i}_class_name` field equals `trigger_hurt`.
    pub has_trigger_hurt: bool,
    /// True when `hasabreakaway` is nonzero (drop/ledge edge warning).
    pub has_breakaway: bool,
    /// True when any `trigger{i}_class_name` field references a teleport, jumppad, or door trigger.
    pub has_teleport: bool,
    pub has_jumppad: bool,
    pub has_door_trigger: bool,
    /// True when any `envpoiflags*` sample carries the liquid/water bit (`0x10`) or `hasawater != 0`.
    pub has_water: bool,
    /// Optional `waterlevel` field from `BotMaps/*_rmp.map` (`CWaypointNode::flWater_level`).
    pub water_level: Option<f32>,
    /// `freewatersurface` field from `BotMaps/*_rmp.map` (`CWaypointNode::navFlags`).
    pub free_water_surface: bool,
    /// `poitype` field from `BotMaps/*_rmp.map` (`CRefPoint+0xfc`; `7` = ladder).
    pub poi_type: u8,
    /// Optional `ladder_dir` unit facing vector (`CRefPoint+0x74/+0x78/+0x7c`).
    pub ladder_dir: Option<[f32; 3]>,
    /// `nofenvpoi` field from `BotMaps/*_rmp.map` (`CRefPoint+0xf8`).
    pub env_point_count: u32,
    /// Breakaway ledge drop-off samples parsed from `environmentpoints*` / `envpoiflags*`
    /// where `hasabreakaway != 0` and `(flags & 3) == 3`.
    pub ledge_points: Vec<LedgeDropPoint>,
    /// Edge/jump samples parsed from `environmentpoints*` / `envpoiflags*` where
    /// `(flags & 0xc3) != 0` (exact OG `FindBotJumpPathToTarget` `0x100e0661`).
    pub jump_edge_points: Vec<[f32; 3]>,
    /// Primary walkable environment samples (`(origin, flags)`) parsed from
    /// `environmentpoints*` / `envpoiflags*` where `(flags & 4) != 0` in file order
    /// (exact OG `CheckBotNavigationObstacleAndTrace` `0x100f74a0` portal table).
    pub env_points: Vec<([f32; 3], u8)>,
    /// Cached index into `refpoint_clusters` (first cluster containing this refpoint).
    pub cluster_idx: Option<usize>,
}

impl PatrolPoint {
    /// Returns the static `referenceneis` prefix of `neighbors`.
    /// When a synthetic node populates `neighbors` directly without mover metadata,
    /// returns the full `neighbors` slice.
    pub fn static_neighbors(&self) -> &[usize] {
        let len = if self.moving_ground_links.is_empty() && self.moving_ground_frames.is_empty() {
            self.neighbors.len()
        } else {
            self.static_neighbor_count.min(self.neighbors.len())
        };
        &self.neighbors[..len]
    }
}

pub fn patrol_graph(input: &[u8]) -> Option<Vec<PatrolPoint>> {
    patrol_graph_with_frames(input, true)
}

pub(crate) fn patrol_graph_with_frames(input: &[u8], include_frames: bool) -> Option<Vec<PatrolPoint>> {
    let entities = parse_borrowed(input).ok()?;
    patrol_graph_from_entities(&entities, include_frames).map(|(graph, _)| graph)
}

pub(crate) fn patrol_graph_and_clusters_with_frames(
    input: &[u8],
    include_frames: bool,
) -> Option<(Vec<PatrolPoint>, Vec<RefPointCluster>)> {
    let entities = parse_borrowed(input).ok()?;
    let (mut graph, ids) = patrol_graph_from_entities(&entities, include_frames)?;
    let clusters = refpoint_clusters_with_point_ids(&entities, &ids).unwrap_or_default();
    for (ci, cluster) in clusters.iter().enumerate() {
        for &rp_idx in &cluster.points {
            if let Some(pt) = graph.get_mut(rp_idx)
                && pt.cluster_idx.is_none()
            {
                pt.cluster_idx = Some(ci);
            }
        }
    }
    Some((graph, clusters))
}

fn patrol_graph_from_entities(
    entities: &[Vec<(&[u8], &[u8])>],
    include_frames: bool,
) -> Option<(Vec<PatrolPoint>, std::collections::HashMap<u32, usize>)> {
    use std::collections::HashMap;
    let mut ids = HashMap::new();
    let mut pending = Vec::new();
    for entity in entities.iter().filter(|e| get_field(e, b"classname").is_some_and(|c| c.eq_ignore_ascii_case(b"refpoint"))) {
        let text = |key: &[u8]| std::str::from_utf8(get_field(entity, key)?).ok();
        let id: u32 = text(b"num")?.parse().ok()?;
        let coords: Vec<f32> = text(b"origin")?.split_ascii_whitespace()
            .map(str::parse).collect::<Result<_, _>>().ok()?;
        if coords.len() != 3 || coords.iter().any(|v| !v.is_finite()) { return None; }
        // ShineEng's reference-point field table stores nofneis as a byte at
        // +0xfd; 0x10109f90 clamps it to 30 before resolving the ID array.
        // Reject inconsistent data instead of emulating unsafe legacy reads.
        let count: usize = text(b"nofneis")?.parse().ok()?;
        if count > u8::MAX as usize { return None; }
        let mut neighbors: Vec<u32> = text(b"referenceneis").unwrap_or("").split_ascii_whitespace()
            .map(str::parse).collect::<Result<_, _>>().ok()?;
        if neighbors.len() < count.min(30) { return None; }
        neighbors.truncate(count.min(30));
        let static_neighbor_count = neighbors.len();
        // Secondary moving-ground links (`node+0x0c/+0x10`): `mgmlink{k} "<target_node_id> <frame_idx>"`.
        let nmgmlinks = text(b"nmgmlinks")
            .and_then(|s| s.trim().parse::<usize>().ok())
            .unwrap_or(0)
            .min(64);
        let mut moving_ground_links = Vec::new();
        for k in 0..nmgmlinks {
            let key = format!("mgmlink{k}");
            if let Some(val) = get_field(entity, key.as_bytes()).and_then(|v| std::str::from_utf8(v).ok()) {
                let mut fields = val.split_ascii_whitespace();
                if let Some(target_id) = fields.next().and_then(|t| t.parse::<u32>().ok()) {
                    if let Some(frame_index) = fields.next().and_then(|t| t.parse::<i32>().ok()) {
                        moving_ground_links.push(MovingGroundLink { target_id, frame_index });
                    }
                    if !neighbors.contains(&target_id) {
                        neighbors.push(target_id);
                    }
                }
            }
        }
        // Moving-ground frame links (`node+0x0d/+0x1c`):
        // `mgmframe{k} "<ax> <ay> <az> <px> <py> <pz> <state> <count> <node_id_0> ..."`.
        let nmgmframes = text(b"nmgmframes").filter(|_| include_frames)
            .and_then(|s| s.trim().parse::<usize>().ok())
            .unwrap_or(0)
            .min(64);
        let mut moving_ground_frames = Vec::new();
        for k in 0..nmgmframes {
            let key = format!("mgmframe{k}");
            if let Some(val) = get_field(entity, key.as_bytes()).and_then(|v| std::str::from_utf8(v).ok()) {
                let toks: Vec<&str> = val.split_ascii_whitespace().collect();
                if toks.len() >= 8 {
                    if let Ok(fcnt) = toks[7].parse::<usize>() {
                        let values = toks[..6].iter().map(|t| t.parse::<f32>()).collect::<Result<Vec<_>, _>>().ok()?;
                        let state = toks[6].parse::<i32>().ok()?;
                        let target_ids = toks.iter().skip(8).take(fcnt.min(4))
                            .map(|t| t.parse::<u32>()).collect::<Result<Vec<_>, _>>().ok()?;
                        if values.iter().any(|v| !v.is_finite()) || target_ids.len() != fcnt.min(4) {
                            return None;
                        }
                        moving_ground_frames.push(MovingGroundFrame {
                            values: values.try_into().ok()?,
                            state,
                            target_ids,
                        });
                        for tok in toks.iter().skip(8).take(fcnt.min(4)) {
                            if let Ok(target_id) = tok.parse::<u32>() {
                                if !neighbors.contains(&target_id) {
                                    neighbors.push(target_id);
                                }
                            }
                        }
                    }
                }
            }
        }
        let radius = text(b"radius")
            .and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v >= 0.0)
            .unwrap_or(0.0);
        let ntriggers = text(b"ntriggers")
            .and_then(|s| s.trim().parse::<usize>().ok())
            .unwrap_or(0)
            .min(32);
        let has_breakaway = text(b"hasabreakaway")
            .and_then(|s| s.trim().parse::<u32>().ok())
            .is_some_and(|v| v != 0);
        let mut has_trigger_hurt = false;
        let mut has_teleport = false;
        let mut has_jumppad = false;
        let mut has_door_trigger = false;
        for i in 0..ntriggers {
            let key = format!("trigger{i}_class_name");
            if let Some(v) = get_field(entity, key.as_bytes()) {
                if v.eq_ignore_ascii_case(b"trigger_hurt") { has_trigger_hurt = true; }
                else if v.eq_ignore_ascii_case(b"teleport") { has_teleport = true; }
                else if v.eq_ignore_ascii_case(b"trigger_jumppad") { has_jumppad = true; }
                else if v.eq_ignore_ascii_case(b"door_trigger") { has_door_trigger = true; }
            }
        }
        let has_water = text(b"hasawater")
            .and_then(|s| s.trim().parse::<i32>().ok())
            .is_some_and(|v| v != 0)
            || entity.iter().any(|(k, v)| {
                k.len() >= 11
                    && k[..11].eq_ignore_ascii_case(b"envpoiflags")
                    && std::str::from_utf8(v).ok().is_some_and(|s| {
                        s.split_ascii_whitespace()
                            .filter_map(|t| t.parse::<u32>().ok())
                            .any(|f| f & 0x10 != 0)
                    })
            });
        let water_level = text(b"waterlevel")
            .and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite());
        let free_water_surface = text(b"freewatersurface")
            .and_then(|s| s.trim().parse::<i32>().ok())
            .is_some_and(|v| v != 0);
        let poi_type = text(b"poitype")
            .and_then(|s| s.trim().parse::<u8>().ok())
            .unwrap_or(0);
        let ladder_dir = text(b"ladder_dir").and_then(|s| {
            let v: Vec<f32> = s.split_ascii_whitespace().filter_map(|t| t.parse().ok()).collect();
            (v.len() == 3 && v.iter().all(|x| x.is_finite())).then_some([v[0], v[1], v[2]])
        });
        let cargo_origin = text(b"cargo_origin").and_then(|s| {
            let v: Vec<f32> = s.split_ascii_whitespace().filter_map(|t| t.parse().ok()).collect();
            (v.len() == 3 && v.iter().all(|x| x.is_finite())).then_some([v[0], v[1], v[2]])
        });
        let env_point_count = text(b"nofenvpoi")
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(0);
        let mut ef: Vec<(usize, u8)> = Vec::new();
        for (k, v) in entity.iter() {
            if k.len() > 11 && k[..11].eq_ignore_ascii_case(b"envpoiflags") {
                if let Some(base) = std::str::from_utf8(&k[11..]).ok().and_then(|s| s.parse::<usize>().ok())
                    && let Ok(s) = std::str::from_utf8(v)
                {
                    for (j, tok) in s.split_ascii_whitespace().enumerate() {
                        if let Ok(f) = tok.parse::<u32>()
                            && ((f & 4) != 0 || (f & 0xc3) != 0)
                        {
                            ef.push((base + j, f as u8));
                        }
                    }
                }
            }
        }
        let (ledge_points, jump_edge_points, env_points) = if !ef.is_empty() {
            let mut ep: HashMap<usize, [f32; 3]> = HashMap::new();
            for (k, v) in entity.iter() {
                if k.len() > 17 && k[..17].eq_ignore_ascii_case(b"environmentpoints") {
                    if let Some(base) = std::str::from_utf8(&k[17..]).ok().and_then(|s| s.parse::<usize>().ok())
                        && let Ok(s) = std::str::from_utf8(v)
                    {
                        let nums: Vec<f32> = s.split_ascii_whitespace().filter_map(|t| t.parse::<f32>().ok()).collect();
                        for (j, tri) in nums.chunks_exact(3).enumerate() {
                            if tri.iter().all(|x| x.is_finite()) {
                                ep.insert(base + j, [tri[0], tri[1], tri[2]]);
                            }
                        }
                    }
                }
            }
            ef.sort_unstable_by_key(|&(idx, _)| idx);
            let mut jump_pts = Vec::new();
            let mut ledge_pts = Vec::new();
            let mut env_pts = Vec::new();
            for (idx, flags) in ef {
                if let Some(&origin) = ep.get(&idx) {
                    if (flags & 4) != 0 {
                        env_pts.push((origin, flags));
                    }
                    if (flags & 0xc3) != 0 {
                        jump_pts.push(origin);
                    }
                    if has_breakaway && (flags & 3) == 3 {
                        ledge_pts.push(LedgeDropPoint {
                            origin,
                            facing_bits: flags & 0xc0,
                        });
                    }
                }
            }
            (ledge_pts, jump_pts, env_pts)
        } else {
            (Vec::new(), Vec::new(), Vec::new())
        };
        if ids.insert(id, pending.len()).is_some() { return None; }
        pending.push((
            id,
            [coords[0], coords[1], coords[2]],
            neighbors,
            static_neighbor_count,
            get_field(entity, b"groundclass").map(|v| v.to_vec()),
            text(b"groundnum").and_then(|v| v.trim().parse::<i32>().ok()),
            get_field(entity, b"groundtargetname").map(|v| v.to_vec()),
            cargo_origin,
            moving_ground_links,
            moving_ground_frames,
            radius,
            has_trigger_hurt,
            has_breakaway,
            has_teleport,
            has_jumppad,
            has_door_trigger,
            has_water,
            water_level,
            free_water_surface,
            poi_type,
            ladder_dir,
            env_point_count,
            ledge_points,
            jump_edge_points,
            env_points,
        ));
    }
    if pending.is_empty() { return None; }
    let graph: Vec<PatrolPoint> = pending.into_iter().map(|(source_id, origin, neighbors, static_neighbor_count, ground_class, ground_num, ground_target_name, cargo_origin, moving_ground_links, moving_ground_frames, radius, has_trigger_hurt, has_breakaway, has_teleport, has_jumppad, has_door_trigger, has_water, water_level, free_water_surface, poi_type, ladder_dir, env_point_count, ledge_points, jump_edge_points, env_points)| {
        let resolved_mgm_links = moving_ground_links
            .iter()
            .filter_map(|link| ids.get(&link.target_id).copied().map(|idx| (idx, link.frame_index)))
            .collect();
        let resolved_mgm_frame_exits = moving_ground_frames
            .iter()
            .filter(|frame| frame.state != 1)
            .flat_map(|frame| frame.target_ids.iter().copied())
            .filter_map(|id| ids.get(&id).copied())
            .collect();
        let resolved_mgm_frame_targets = moving_ground_frames
            .iter()
            .flat_map(|frame| frame.target_ids.iter().copied())
            .filter_map(|id| ids.get(&id).copied())
            .collect();
        Some(PatrolPoint {
            origin,
            neighbors: neighbors.into_iter()
                .map(|id| ids.get(&id).copied()).collect::<Option<_>>()?,
            static_neighbor_count,
            source_id,
            ground_class,
            ground_num,
            ground_target_name,
            cargo_origin,
            moving_ground_links,
            resolved_mgm_links,
            moving_ground_frames,
            resolved_mgm_frame_exits,
            resolved_mgm_frame_targets,
            radius,
            has_trigger_hurt,
            has_breakaway,
            has_teleport,
            has_jumppad,
            has_door_trigger,
            has_water,
            water_level,
            free_water_surface,
            poi_type,
            ladder_dir,
            env_point_count,
            ledge_points,
            jump_edge_points,
            env_points,
            cluster_idx: None,
        })
    }).collect::<Option<_>>()?;
    Some((graph, ids))
}


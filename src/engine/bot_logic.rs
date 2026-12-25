//! Reader for the entity-based AI definitions in `Data/Scripts/*.map`.
//!
//! These records describe original-engine behavior; parsing them does not
//! execute the instruction, rule, objective, or procedure graph.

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

/// Parses `refpointcluster` records alongside `refpoint` indices from a `BotMaps/*_rmp.map`.
pub fn refpoint_clusters(input: &[u8]) -> Option<Vec<RefPointCluster>> {
    use std::collections::HashMap;
    let entities = parse(input).ok()?;
    let mut point_ids = HashMap::new();
    for entity in entities.iter().filter(|e| e.get(b"classname").is_some_and(|c| c.eq_ignore_ascii_case(b"refpoint"))) {
        let text = |key: &[u8]| std::str::from_utf8(entity.get(key)?).ok();
        let id: u32 = text(b"num")?.parse().ok()?;
        let next = point_ids.len();
        point_ids.insert(id, next);
    }
    let mut cluster_ids = HashMap::new();
    let mut raw = Vec::new();
    for entity in entities.iter().filter(|e| e.get(b"classname").is_some_and(|c| c.eq_ignore_ascii_case(b"refpointcluster"))) {
        let text = |key: &[u8]| std::str::from_utf8(entity.get(key)?).ok();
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
#[derive(Clone, Debug, Default)]
pub struct PatrolPoint {
    pub origin: [f32; 3],
    pub neighbors: Vec<usize>,
    /// Original `num`, retained independently of the in-memory graph index.
    pub source_id: u32,
    /// Serialized mover identity, not yet resolved to a runtime entity.
    pub ground_class: Option<Vec<u8>>,
    pub ground_num: Option<i32>,
    pub ground_target_name: Option<Vec<u8>>,
    pub moving_ground_links: Vec<MovingGroundLink>,
    /// Per-frame targets remain grouped; `neighbors` also contains their
    /// flattened union for the existing pathfinder.
    pub moving_ground_frames: Vec<MovingGroundFrame>,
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
    /// True when any `envpoiflags*` sample carries the liquid/water bit (`0x10`).
    pub has_water: bool,
    /// `poitype` field from `BotMaps/*_rmp.map` (`CRefPoint+0xfc`; `7` = ladder).
    pub poi_type: u8,
    /// Optional `ladder_dir` unit facing vector (`CRefPoint+0x74/+0x78/+0x7c`).
    pub ladder_dir: Option<[f32; 3]>,
}

pub fn patrol_graph(input: &[u8]) -> Option<Vec<PatrolPoint>> {
    patrol_graph_with_frames(input, true)
}

pub(crate) fn patrol_graph_with_frames(input: &[u8], include_frames: bool) -> Option<Vec<PatrolPoint>> {
    use std::collections::HashMap;
    let entities = parse(input).ok()?;
    let mut ids = HashMap::new();
    let mut pending = Vec::new();
    for entity in entities.iter().filter(|e| e.get(b"classname").is_some_and(|c| c.eq_ignore_ascii_case(b"refpoint"))) {
        let text = |key: &[u8]| std::str::from_utf8(entity.get(key)?).ok();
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
        // Secondary moving-ground links (`node+0x0c/+0x10`): `mgmlink{k} "<target_node_id> <frame_idx>"`.
        let nmgmlinks = text(b"nmgmlinks")
            .and_then(|s| s.trim().parse::<usize>().ok())
            .unwrap_or(0)
            .min(64);
        let mut moving_ground_links = Vec::new();
        for k in 0..nmgmlinks {
            let key = format!("mgmlink{k}");
            if let Some(val) = entity.get(key.as_bytes()).and_then(|v| std::str::from_utf8(v).ok()) {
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
            if let Some(val) = entity.get(key.as_bytes()).and_then(|v| std::str::from_utf8(v).ok()) {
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
            if let Some(v) = entity.get(key.as_bytes()) {
                if v.eq_ignore_ascii_case(b"trigger_hurt") { has_trigger_hurt = true; }
                else if v.eq_ignore_ascii_case(b"teleport") { has_teleport = true; }
                else if v.eq_ignore_ascii_case(b"trigger_jumppad") { has_jumppad = true; }
                else if v.eq_ignore_ascii_case(b"door_trigger") { has_door_trigger = true; }
            }
        }
        let has_water = entity.fields.iter().any(|(k, v)| {
            k.len() >= 11
                && k[..11].eq_ignore_ascii_case(b"envpoiflags")
                && std::str::from_utf8(v).ok().is_some_and(|s| {
                    s.split_ascii_whitespace()
                        .filter_map(|t| t.parse::<u32>().ok())
                        .any(|f| f & 0x10 != 0)
                })
        });
        let poi_type = text(b"poitype")
            .and_then(|s| s.trim().parse::<u8>().ok())
            .unwrap_or(0);
        let ladder_dir = text(b"ladder_dir").and_then(|s| {
            let v: Vec<f32> = s.split_ascii_whitespace().filter_map(|t| t.parse().ok()).collect();
            (v.len() == 3 && v.iter().all(|x| x.is_finite())).then_some([v[0], v[1], v[2]])
        });
        if ids.insert(id, pending.len()).is_some() { return None; }
        pending.push((
            id,
            [coords[0], coords[1], coords[2]],
            neighbors,
            entity.get(b"groundclass").map(|v| v.to_vec()),
            text(b"groundnum").and_then(|v| v.trim().parse::<i32>().ok()),
            entity.get(b"groundtargetname").map(|v| v.to_vec()),
            moving_ground_links,
            moving_ground_frames,
            radius,
            has_trigger_hurt,
            has_breakaway,
            has_teleport,
            has_jumppad,
            has_door_trigger,
            has_water,
            poi_type,
            ladder_dir,
        ));
    }
    if pending.is_empty() { return None; }
    pending.into_iter().map(|(source_id, origin, neighbors, ground_class, ground_num, ground_target_name, moving_ground_links, moving_ground_frames, radius, has_trigger_hurt, has_breakaway, has_teleport, has_jumppad, has_door_trigger, has_water, poi_type, ladder_dir)| {
        Some(PatrolPoint {
            origin,
            neighbors: neighbors.into_iter()
                .map(|id| ids.get(&id).copied()).collect::<Option<_>>()?,
            source_id,
            ground_class,
            ground_num,
            ground_target_name,
            moving_ground_links,
            moving_ground_frames,
            radius,
            has_trigger_hurt,
            has_breakaway,
            has_teleport,
            has_jumppad,
            has_door_trigger,
            has_water,
            poi_type,
            ladder_dir,
        })
    }).collect()
}

/// Tactical waypoint-scoring parameters from `OB_FightingPros` (`Scripts/*.map`)
/// and `AICallback_FightingPros_GetTargetsFild` (`0x100bd5e0`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FightingProsParams {
    pub vis_factor: f32,
    pub counter_weight: f32,
    pub max_water_delta_z: f32,
    pub water_z_factor: f32,
    pub z_factor: f32,
    pub max_delta_z: f32,
    pub distance_quality_weight: f32,
    pub max_enemy_rpoi_dist: f32,
    pub enemy_rpoi_factor: f32,
    pub enemy_rpoi_z_factor: f32,
    pub forward_dot_factor: f32,
    pub strafe_factor: f32,
}

impl Default for FightingProsParams {
    fn default() -> Self {
        Self {
            vis_factor: 30.0,
            counter_weight: 10.0,
            max_water_delta_z: 256.0,
            water_z_factor: 1.2,
            z_factor: 0.3,
            max_delta_z: 512.0,
            distance_quality_weight: 200.0,
            max_enemy_rpoi_dist: 1000.0,
            enemy_rpoi_factor: 0.1,
            enemy_rpoi_z_factor: 0.05,
            forward_dot_factor: 200.0,
            strafe_factor: 250.0,
        }
    }
}

impl FightingProsParams {
    /// Extract `&*OPros*` parameter overrides from `OB_FightingPros` if present.
    pub fn from_entities(entities: &[LogicEntity]) -> Self {
        fn find_suffix_f32(ent: &LogicEntity, suffix: &[u8]) -> Option<f32> {
            ent.fields.iter().rev().find(|(k, _)| {
                k.starts_with(b"&")
                    && k.len() >= suffix.len()
                    && k[k.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
            }).and_then(|(_, v)| std::str::from_utf8(v).ok()?.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
        }
        let mut p = Self::default();
        for ent in entities {
            if ent.get(b"classname").is_some_and(|c| c.eq_ignore_ascii_case(b"AI_Ideal_Objective"))
                && ent.get(b"name").is_some_and(|n| n.eq_ignore_ascii_case(b"OB_FightingPros"))
                && ent.get(b"template") != Some(b"0")
            {
                if let Some(v) = find_suffix_f32(ent, b"OProsVisFactor") { p.vis_factor = v; }
                if let Some(v) = find_suffix_f32(ent, b"OProsCounterWeight") { p.counter_weight = v; }
                if let Some(v) = find_suffix_f32(ent, b"OProsMaxWaterDeltaZ") { p.max_water_delta_z = v.max(0.0); }
                if let Some(v) = find_suffix_f32(ent, b"OProsWaterZFactor") { p.water_z_factor = v; }
                if let Some(v) = find_suffix_f32(ent, b"OProsZFactor") { p.z_factor = v; }
                if let Some(v) = find_suffix_f32(ent, b"OProsMaxDeltaZ") { p.max_delta_z = v.max(0.0); }
                if let Some(v) = find_suffix_f32(ent, b"OProsDistanceQualityWeight") { p.distance_quality_weight = v; }
                if let Some(v) = find_suffix_f32(ent, b"OProsMaxEnemyRPoiDist") { p.max_enemy_rpoi_dist = v.max(0.0); }
                if let Some(v) = find_suffix_f32(ent, b"OProsEnemyRPoiFactor") { p.enemy_rpoi_factor = v; }
                if let Some(v) = find_suffix_f32(ent, b"OProsEnemyRPoiZFactor") { p.enemy_rpoi_z_factor = v; }
                if let Some(v) = find_suffix_f32(ent, b"OProsForwardDotFactor") { p.forward_dot_factor = v; }
                if let Some(v) = find_suffix_f32(ent, b"OProsStrafeFactor") { p.strafe_factor = v; }
            }
        }
        p
    }
}

/// Select the highest-scoring tactical combat waypoint around the bot, mirroring
/// `AICallback_FightingPros_GetTargetsFild` (`0x100bd5e0`).
///
/// Performs two 12-hop, 256-node BFS sweeps from the bot's and enemy's nearest
/// reference points, scoring candidates by inverse enemy distance, reachability
/// hops, water escape, hazard avoidance, high ground, proximity, and flanking
/// angle outside `enemy_forward`.
pub fn select_fighting_pros_waypoint(
    graph: &[PatrolPoint],
    bot_pos: [f32; 3],
    bot_in_water: bool,
    enemy_pos: [f32; 3],
    enemy_forward: [f32; 3],
    params: &FightingProsParams,
) -> Option<[f32; 3]> {
    use std::collections::{HashMap, VecDeque};
    if graph.is_empty() {
        return None;
    }
    let nearest = |p: [f32; 3]| -> usize {
        graph
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let da = (a.origin[0] - p[0]).powi(2) + (a.origin[1] - p[1]).powi(2) + (a.origin[2] - p[2]).powi(2);
                let db = (b.origin[0] - p[0]).powi(2) + (b.origin[1] - p[1]).powi(2) + (b.origin[2] - p[2]).powi(2);
                da.total_cmp(&db)
            })
            .map(|(i, _)| i)
            .unwrap_or(0)
    };
    let bfs_hops = |start: usize| -> HashMap<usize, usize> {
        let mut hops = HashMap::new();
        let mut q = VecDeque::new();
        hops.insert(start, 0);
        q.push_back(start);
        while let Some(u) = q.pop_front() {
            let d = hops[&u];
            if d >= 12 {
                continue;
            }
            for &v in &graph[u].neighbors {
                if hops.len() >= 256 {
                    break;
                }
                if !hops.contains_key(&v) {
                    hops.insert(v, d + 1);
                    q.push_back(v);
                }
            }
        }
        hops
    };
    let bot_node = nearest(bot_pos);
    let enemy_node = nearest(enemy_pos);
    let bot_hops = bfs_hops(bot_node);
    let enemy_hops = bfs_hops(enemy_node);
    let bot_enemy_d2 = (bot_pos[0] - enemy_pos[0]).powi(2)
        + (bot_pos[1] - enemy_pos[1]).powi(2)
        + (bot_pos[2] - enemy_pos[2]).powi(2);
    let half_fwd = params.forward_dot_factor * 0.5;
    let mut best: Option<(f32, usize)> = None;
    for &idx in bot_hops.keys() {
        let node = &graph[idx];
        let dx = node.origin[0] - enemy_pos[0];
        let dy = node.origin[1] - enemy_pos[1];
        let dz = node.origin[2] - enemy_pos[2];
        let d2 = dx * dx + dy * dy + dz * dz;
        let denom = d2.max(10_000.0) + 10_000.0;
        let mut score = (bot_enemy_d2 / denom).min(20.0) * params.counter_weight;
        if let Some(&eh) = enemy_hops.get(&idx) {
            score += (32.0 - eh as f32) * params.counter_weight;
        } else {
            score -= 400.0;
        }
        if bot_in_water && node.origin[2] > bot_pos[2] + 40.0 {
            let rise = (node.origin[2] - (bot_pos[2] + 40.0)).min(params.max_water_delta_z);
            score += rise * params.water_z_factor;
        }
        if node.has_trigger_hurt {
            score -= 450.0;
        }
        score += ((node.origin[2] - bot_pos[2]) * params.z_factor)
            .clamp(-params.max_delta_z, params.max_delta_z);
        let d = d2.sqrt();
        if d < params.max_enemy_rpoi_dist {
            score += (params.max_enemy_rpoi_dist - d) * params.enemy_rpoi_factor;
        }
        score += dz * params.enemy_rpoi_z_factor;
        if d > 1e-4 {
            let dot = (enemy_forward[0] * dx + enemy_forward[1] * dy + enemy_forward[2] * dz) / d;
            score += (1.0 - dot) * half_fwd;
        }
        if idx == bot_node {
            score -= params.distance_quality_weight;
        }
        if best.is_none_or(|(bs, _)| score > bs) {
            best = Some((score, idx));
        }
    }
    best.map(|(_, idx)| graph[idx].origin)
}

/// Parsed per-bot personality and deviation tuning extracted from an
/// `AI_Ideal_*` script graph (`Data/Scripts/*.map`).
///
/// All five shipped bot scripts (`baster.map`, `Gregor.map`, `Lr300.map`,
/// `mario.map`, `ron.map`) share the same objective/rule/instruction graph
/// skeleton and differentiate bots via `&*` parameter overrides on
/// `OB_OTHER_Deviation`, `C_EnemyPredict`, and `OB_FightingPros`.
#[derive(Clone, Debug, PartialEq)]
pub struct BotIdealProfile {
    pub enemy_critical_dist: f32,
    pub bot_enemy_danger: f32,
    pub enemy_dist_danger: f32,
    pub enemy_vis_danger: f32,
    pub enemy_weapon_danger: f32,
    pub enemy_critical_weapon: usize,
    pub stop_jump_weight: f32,
    /// Forward, backward, then the second waypoint in each direction.
    pub trace_jump_weights: [f32; 4],
    pub breakaway_factor: f32,
    pub jump_forward_weight: f32,
    pub jump_backward_weight: f32,
    pub jump_left_weight: f32,
    pub jump_right_weight: f32,
    pub stop_weight: f32,
    pub no_change_weight: f32,
    pub enemy_predict_min_pause: f32,
    pub base_skill_override: Option<u8>,
    pub fighting_pros: FightingProsParams,
    /// Per-rule/objective procedure bindings parsed directly from `Data/Scripts/*.map`
    /// (`evaluation_procedure` / `think_procedure`), matching OG `ShineEng.dll` binding
    /// against `0x1017d280..0x1017d9a0`.
    pub base_get_item_proc: BotItemPersona,
    pub base_org_ctrl_proc: BotItemPersona,
    pub find_item_think_proc: BotItemPersona,
    pub fighting_control_proc: BotItemPersona,
    pub fighting_evas_proc: BotItemPersona,
    pub fighting_pros_proc: BotItemPersona,
    pub fighting_duel_proc: BotItemPersona,
    pub fighting_proc: BotItemPersona,
    pub take_item_proc: BotItemPersona,
}

impl Default for BotIdealProfile {
    fn default() -> Self {
        Self {
            enemy_critical_dist: 512.0,
            // OTHER_Deviation_Init descriptor defaults at 0x1017bd88.
            bot_enemy_danger: 1.0,
            enemy_dist_danger: 1.0,
            enemy_vis_danger: 0.2,
            enemy_weapon_danger: 1.0,
            enemy_critical_weapon: 6,
            stop_jump_weight: 100.0,
            trace_jump_weights: [280.0, 80.0, 180.0, 60.0],
            breakaway_factor: 1.0,
            jump_forward_weight: 50.0,
            jump_backward_weight: 50.0,
            jump_left_weight: 70.0,
            jump_right_weight: 70.0,
            stop_weight: 60.0,
            no_change_weight: 50.0,
            enemy_predict_min_pause: 2.5,
            base_skill_override: None,
            fighting_pros: FightingProsParams::default(),
            base_get_item_proc: BotItemPersona::Generic,
            base_org_ctrl_proc: BotItemPersona::Generic,
            find_item_think_proc: BotItemPersona::Generic,
            fighting_control_proc: BotItemPersona::Generic,
            fighting_evas_proc: BotItemPersona::Generic,
            fighting_pros_proc: BotItemPersona::Generic,
            fighting_duel_proc: BotItemPersona::Generic,
            fighting_proc: BotItemPersona::Generic,
            take_item_proc: BotItemPersona::Generic,
        }
    }
}

fn proc_name_to_persona(proc_name: &[u8]) -> BotItemPersona {
    let lower = proc_name.to_ascii_lowercase();
    if lower.starts_with(b"r_baster_") || lower.starts_with(b"baster_") {
        BotItemPersona::Baster
    } else if lower.starts_with(b"r_mario_") || lower.starts_with(b"mario_") {
        BotItemPersona::Mario
    } else if lower.starts_with(b"r_lr300_") || lower.starts_with(b"lr300_") {
        BotItemPersona::Lr300
    } else if lower.starts_with(b"r_ron_") || lower.starts_with(b"ron_") {
        BotItemPersona::Ron
    } else if lower.starts_with(b"r_gregor_") || lower.starts_with(b"gregor_") {
        BotItemPersona::Gregor
    } else {
        BotItemPersona::Generic
    }
}

impl BotIdealProfile {
    /// OTHER_Deviation_Think accumulates danger over visible enemies.
    pub fn deviation_danger(&self, distance: f32, targeting_me: bool, weapon: Option<usize>) -> f32 {
        let mut danger = self.enemy_vis_danger;
        if targeting_me {
            danger += self.bot_enemy_danger;
            if distance <= self.enemy_critical_dist { danger += self.enemy_dist_danger; }
            if weapon == Some(self.enemy_critical_weapon) { danger += self.enemy_weapon_danger; }
        }
        if matches!(weapon, Some(3 | 5)) { danger } else { danger * 1.5 }
    }

    /// Extract parameter overrides from parsed `AI_Ideal_*` entities.
    pub fn from_entities(entities: &[LogicEntity]) -> Self {
        fn parse_f32(ent: &LogicEntity, key: &[u8]) -> Option<f32> {
            std::str::from_utf8(ent.get(key)?).ok()?.trim().parse::<f32>().ok().filter(|v| v.is_finite())
        }
        let mut p = Self::default();
        p.fighting_pros = FightingProsParams::from_entities(entities);
        for ent in entities {
            let class = ent.get(b"classname").unwrap_or(b"");
            let name = ent.get(b"name").unwrap_or(b"");
            if class.eq_ignore_ascii_case(b"AI_Ideal_Objective")
                && name.eq_ignore_ascii_case(b"OB_OTHER_Deviation")
                && ent.get(b"template") != Some(b"0")
            {
                if let Some(v) = parse_f32(ent, b"&ENEMY_CRITICAL_DIST") { p.enemy_critical_dist = v.max(64.0); }
                if let Some(v) = parse_f32(ent, b"&BOT_ENEMY_DANGER") { p.bot_enemy_danger = v; }
                if let Some(v) = parse_f32(ent, b"&ENEMY_DIST_DANGER") { p.enemy_dist_danger = v; }
                if let Some(v) = parse_f32(ent, b"&ENEMY_VIS_DANGER") { p.enemy_vis_danger = v; }
                if let Some(v) = parse_f32(ent, b"&ENEMY_WEAPON_DANGER") { p.enemy_weapon_danger = v; }
                if let Some(v) = parse_f32(ent, b"&ENEMY_CRITICAL_WEAPON") { p.enemy_critical_weapon = v as usize; }
                if let Some(v) = parse_f32(ent, b"&STOP_AND_JUMP_WEIGHT") { p.stop_jump_weight = v.max(0.0); }
                if let Some(v) = parse_f32(ent, b"&BREAKWAY_FACTOR") { p.breakaway_factor = v.max(0.01); }
                for (slot, key) in p.trace_jump_weights.iter_mut().zip([
                    b"&JUMP_TO_TRACE_FORWARD_WEIGHT".as_slice(), b"&JUMP_TO_TRACE_BACKWARD_WEIGHT",
                    b"&JUMP_TO_TRACE_FORWARD1_WEIGHT", b"&JUMP_TO_TRACE_BACKWARD1_WEIGHT",
                ]) {
                    if let Some(v) = parse_f32(ent, key) { *slot = v.max(0.0); }
                }
                if let Some(v) = parse_f32(ent, b"&JUMP_FORWARD_WEIGHT") { p.jump_forward_weight = v.max(0.0); }
                if let Some(v) = parse_f32(ent, b"&JUMP_BACKWARD_WEIGHT") { p.jump_backward_weight = v.max(0.0); }
                if let Some(v) = parse_f32(ent, b"&JUMP_LEFT_WEIGHT") { p.jump_left_weight = v.max(0.0); }
                if let Some(v) = parse_f32(ent, b"&JUMP_RIGHT_WEIGHT") { p.jump_right_weight = v.max(0.0); }
                if let Some(v) = parse_f32(ent, b"&STOP_WEIGHT") { p.stop_weight = v.max(0.0); }
                if let Some(v) = parse_f32(ent, b"&NO_CHANGE_WEIGHT") { p.no_change_weight = v.max(0.0); }
                if let Some(v) = parse_f32(ent, b"&BASE_SKILL") {
                    p.base_skill_override = Some(v.clamp(0.0, 9.0) as u8);
                }
            } else if class.eq_ignore_ascii_case(b"AI_Ideal_Circumstance")
                && name.eq_ignore_ascii_case(b"C_EnemyPredict")
                && ent.get(b"template") != Some(b"0")
            {
                if let Some(v) = parse_f32(ent, b"min_pause") { p.enemy_predict_min_pause = v.max(0.0); }
            }
            if class.eq_ignore_ascii_case(b"AI_Ideal_Rule") {
                if let Some(eval_proc) = ent.get(b"evaluation_procedure") {
                    let persona = proc_name_to_persona(eval_proc);
                    if name.eq_ignore_ascii_case(b"R_BaseGetItem") {
                        p.base_get_item_proc = persona;
                    } else if name.eq_ignore_ascii_case(b"R_BaseOrgCtrl") {
                        p.base_org_ctrl_proc = persona;
                    } else if name.eq_ignore_ascii_case(b"R_Fighting_Control") {
                        p.fighting_control_proc = persona;
                    } else if name.eq_ignore_ascii_case(b"R_FightingEvas") {
                        p.fighting_evas_proc = persona;
                    } else if name.eq_ignore_ascii_case(b"R_FightingPros") {
                        p.fighting_pros_proc = persona;
                    } else if name.eq_ignore_ascii_case(b"R_FightingDuel") {
                        p.fighting_duel_proc = persona;
                    } else if name.eq_ignore_ascii_case(b"R_Fighting") {
                        p.fighting_proc = persona;
                    } else if name.eq_ignore_ascii_case(b"R_TakeItem") {
                        p.take_item_proc = persona;
                    }
                }
            } else if class.eq_ignore_ascii_case(b"AI_Ideal_Objective")
                && name.eq_ignore_ascii_case(b"OB_FindItem")
            {
                if let Some(think_proc) = ent.get(b"think_procedure") {
                    p.find_item_think_proc = proc_name_to_persona(think_proc);
                }
            }
        }
        p
    }
}

/// Per-bot BFS cache mirroring OG `ShineEng.dll` `RefreshBotVisibleWaypoints` (`0x100e2610`)
/// and `CollectWaypointsBfs(origin_node, out, 256, 32)` (`CIdealWorld+0x1c64..+0x2170`).
#[derive(Clone, Debug, Default)]
pub struct VisibleWaypointsCache {
    pub origin_node: Option<usize>,
    pub count: usize,
    pub hops: std::collections::HashMap<usize, u8>,
}

impl VisibleWaypointsCache {
    /// Recomputes the BFS cache when `origin_node` changes, stopping at 256 nodes or 32 hops.
    pub fn refresh(&mut self, graph: &[PatrolPoint], origin_node: usize) {
        if self.origin_node == Some(origin_node) {
            return;
        }
        self.origin_node = Some(origin_node);
        self.hops.clear();
        self.count = 0;
        if origin_node >= graph.len() {
            return;
        }
        let mut queue = std::collections::VecDeque::new();
        self.hops.insert(origin_node, 0);
        queue.push_back((origin_node, 0u8));
        self.count = 1;
        while let Some((node, d)) = queue.pop_front() {
            if self.count >= 256 || d >= 32 {
                continue;
            }
            let next_d = d + 1;
            for &nb in &graph[node].neighbors {
                if nb < graph.len() && !self.hops.contains_key(&nb) {
                    if self.count >= 256 {
                        break;
                    }
                    self.hops.insert(nb, next_d);
                    self.count += 1;
                    queue.push_back((nb, next_d));
                }
            }
        }
    }
}

/// Computes the exact `fP` priority multiplier from OG `ShineEng.dll`
/// `AICallback_FindItem_Think` (`0x100b7c90`), `AICallback_Mario_FindItem_Think` (`0x1007b350`),
/// `AICallback_Lr300_FindItem_Think` (`0x10081800`), and `RefreshBotVisibleWaypoints` (`0x100e2610`).
/// `AICallback_R_*_BaseGetItem` multiplies the item score by `(fP + 1.0)`.
pub fn find_item_fp_factor(
    visible_waypoint_count: usize,
    bot_z: f32,
    item_z: f32,
    hops_if_reachable: Option<f32>,
) -> f32 {
    find_item_fp_factor_for_persona(BotItemPersona::Generic, visible_waypoint_count, bot_z, item_z, hops_if_reachable)
}

/// Persona-aware `fP` priority multiplier matching:
/// - `Mario` (`0x1007b350`): outside-BFS drop delta clamped at `1000.0 * 0.006` (slope `0.006`), `urge * 0.7`.
/// - `Lr300` (`0x10081800`): inside-BFS linear `(52.0 - hops) * urge * 0.03`;
///   outside-BFS drop delta clamped at `1000.0 * 0.005` (slope `0.005`), `urge * 1.3`.
/// - Others (`0x100b7c90`): inside-BFS `(10.0 - sqrt(min(hops, 64.0))) * 6.0 * urge * 0.03`;
///   outside-BFS drop delta clamped at `512.0 * 0.006` (slope `0.006`), `urge * 0.7`.
pub fn find_item_fp_factor_for_persona(
    persona: BotItemPersona,
    visible_waypoint_count: usize,
    bot_z: f32,
    item_z: f32,
    hops_if_reachable: Option<f32>,
) -> f32 {
    let mut urge = visible_waypoint_count.min(256) as f32 * (1.0 / 48.0);
    if urge > 1.0 {
        urge = (urge - 1.0) * 0.4 + 1.0;
    }
    if urge > 2.0 {
        urge = (urge - 2.0) * 0.4 + 2.0;
    }
    let mut fp = -(1.0 - urge * 0.4);
    if let Some(hops) = hops_if_reachable {
        let high_start = bot_z + 140.0;
        if item_z > high_start {
            fp += ((item_z - high_start) * 0.005).clamp(0.0, 2.56);
        }
        if persona == BotItemPersona::Lr300 {
            fp += (52.0 - hops) * urge * 0.03;
        } else {
            let h = hops.clamp(0.0, 64.0);
            fp += (10.0 - h.sqrt()) * 6.0 * urge * 0.03;
        }
    } else {
        let low_start = bot_z - 100.0;
        let (slope, max_dz, urge_mult) = match persona {
            BotItemPersona::Mario => (0.006, 1000.0, 0.7),
            BotItemPersona::Lr300 => (0.005, 1000.0, 1.3),
            _ => (0.006, 512.0, 0.7),
        };
        if item_z < low_start {
            fp += ((low_start - item_z) * slope).clamp(0.0, max_dz * slope);
        }
        fp += urge * urge_mult;
    }
    fp
}

/// Character-specific `R_*_BaseGetItem` personality from `Data/Scripts/*.map` and `ShineEng.dll`:
/// - `Baster`: `R_Baster_BaseGetItem` (`0x100790a0`) → `ScoreBotItemGoalVariantA` (`0x100786e0`).
/// - `Mario`: `R_Mario_BaseGetItem` (`0x1007f4e0`) → `ScoreBotItemGoalVariantB` (`0x1007ec00`).
/// - `Lr300`: `R_Lr300_BaseGetItem` (`0x10085e60`) → `EvaluateBotItemPickupScore` (`0x10085450`).
/// - `Ron`: `R_Ron_BaseGetItem` (`0x1008b4d0`) → `ScoreBotItemGoalVariantC` (`0x1008ab50`).
/// - `Gregor`: `R_Gregor_BaseGetItem` (`0x10091190`) → `ScoreBotItemGoalVariantD` (`0x10090640`).
/// - `Generic`: fallback `AICallback_R_BaseGetItem` (`0x100c1be0`) → `EvaluateBotItemGoalScore` (`0x100c0d20`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BotItemPersona {
    Generic,
    Baster,
    Mario,
    Lr300,
    Ron,
    Gregor,
}

impl BotItemPersona {
    pub fn from_script_name(script: &[u8]) -> Self {
        if script.eq_ignore_ascii_case(b"baster") {
            Self::Baster
        } else if script.eq_ignore_ascii_case(b"mario") {
            Self::Mario
        } else if script.eq_ignore_ascii_case(b"lr300") {
            Self::Lr300
        } else if script.eq_ignore_ascii_case(b"ron") {
            Self::Ron
        } else if script.eq_ignore_ascii_case(b"gregor") {
            Self::Gregor
        } else {
            Self::Generic
        }
    }

    /// Evaluates the character-specific `R_*_BaseGetItem` score.
    /// Returns `Some(None)` when `CheckEntityNeedsItemOrAmmo` returns `false` (`-100.0` penalty),
    /// or `None` for `Generic` (caller falls back to `EvaluateBotItemGoalScore`).
    pub fn evaluate_item_goal(self, item_id: u32, s: &BotItemEvalInput) -> Option<Option<f32>> {
        match self {
            Self::Baster => Some(evaluate_bot_item_goal_baster(item_id, s)),
            Self::Mario => Some(evaluate_bot_item_goal_mario(item_id, s)),
            Self::Lr300 => Some(evaluate_bot_item_goal_lr300(item_id, s)),
            Self::Ron => Some(evaluate_bot_item_goal_ron(item_id, s)),
            Self::Gregor => Some(evaluate_bot_item_goal_gregor(item_id, s)),
            Self::Generic => None,
        }
    }
}

/// Inputs for OG `CheckEntityNeedsItemOrAmmo` (`0x100b7260`) and per-bot
/// `ScoreBotItemGoalVariantA` (`0x100786e0`) / `EvaluateBotItemPickupScore` (`0x10085450`).
#[derive(Clone, Copy, Debug)]
pub struct BotItemEvalInput {
    pub health: f32,
    pub armor: i32,
    pub has_medipack: bool,
    /// Native weapon ownership flags (`[1]=MG, [2]=SG, [3]=GL, [4]=Rifle, [5]=RL, [6]=HB, [7]=Elektra, [8]=Sonic`).
    pub owned_weapons: [bool; 9],
    /// Native ammo counts (`[1]=bullets, [2]=shells, [3]=grenades, [4]=slugs, [5]=rockets, [6]=cells, [7]=elektra`).
    pub ammo: [i32; 9],
    pub has_usable_weapon: bool,
    /// `g_flServer_game_time - C_ItemState.last_visited` (clamped to `150.0`).
    pub item_staleness: f32,
    /// `g_flServer_game_time - C_EnemyState.last_seen` (clamped to `25.0`/`50.0`).
    pub enemy_unseen_time: f32,
    /// Active `trigger_hurt` damage if linked refpoint is inside a hurt volume (`> 0`).
    pub hurt_damage: f32,
}

/// Exact OG `CheckEntityNeedsItemOrAmmo` (`0x100b7260`).
/// Preserves the 95% ammo/health thresholds; returns `false` when the bot does not need the item
/// (which causes `R_*_BaseGetItem` to apply `-100.0` and skip `ScoreBotItemGoal*`).
pub fn check_entity_needs_item_or_ammo(item_id: u32, s: &BotItemEvalInput) -> bool {
    match item_id {
        0 => !(s.health > 90.0 && s.has_medipack),
        1..=3 => s.health <= 95.0,
        4 => s.health <= 180.0,
        5 => s.ammo[1] <= 190,
        6 => (s.ammo[2] as f64) <= 47.5,
        7 => (s.ammo[5] as f64) <= 47.5,
        8 => (s.ammo[3] as f64) <= 51.3,
        9 => s.ammo[6] <= 190,
        10 => (s.ammo[4] as f64) <= 28.5,
        11 => s.ammo[7] <= 190,
        0x0e => !(s.owned_weapons[6] && s.ammo[6] > 199),
        0x0f => !(s.owned_weapons[8] && s.ammo[6] > 199),
        0x10 => !(s.owned_weapons[7] && s.ammo[7] > 199),
        0x11 => !(s.owned_weapons[1] && s.ammo[1] > 199),
        0x12 => !(s.owned_weapons[2] && s.ammo[2] > 49),
        0x14 => !(s.owned_weapons[3] && s.ammo[3] > 53),
        0x16 => !(s.owned_weapons[5] && s.ammo[5] > 49),
        0x19 => !(s.owned_weapons[4] && s.ammo[4] > 29),
        0x1d | 0x1e => s.armor <= 180,
        _ => true,
    }
}

/// Exact OG `ScoreBotItemGoalVariantA` (`0x100786e0`, used by `R_Baster_BaseGetItem` `0x100790a0`).
/// Returns `None` when `!check_entity_needs_item_or_ammo` (caller applies `-100.0`).
pub fn evaluate_bot_item_goal_baster(item_id: u32, s: &BotItemEvalInput) -> Option<f32> {
    if !check_entity_needs_item_or_ammo(item_id, s) {
        return None;
    }
    let hp = s.health;
    let unarmed = !s.has_usable_weapon;
    let ow = &s.owned_weapons;
    let a = &s.ammo;
    let mut score = match item_id {
        0 => {
            if !s.has_medipack {
                if hp < 75.0 { (80.0 - hp) * 15.0 + 1500.0 } else { 1500.0 }
            } else if hp >= 75.0 {
                -100.0
            } else {
                (80.0 - hp) * 15.0 + 700.0
            }
        }
        1..=3 => {
            let mut v = if hp < 25.0 { 300.0 } else { 0.0 };
            if hp < 95.0 { v += (100.0 - hp) * 2.5; } else { v -= 100.0; }
            v
        }
        4 => {
            let mut v = if hp < 25.0 { 600.0 } else { 0.0 };
            if hp < 180.0 { v += (250.0 - hp) * 2.5; } else { v -= 100.0; }
            v
        }
        5 => {
            let mut v = (200 - a[1]) as f32 * 0.25;
            if ow[1] {
                v *= 4.0;
                if unarmed { v += 100.0; }
            }
            v
        }
        6 => {
            let base = (50 - a[2]) as f32 * 0.5;
            if ow[2] { base * 2.0 + if unarmed { 100.0 } else { 0.0 } } else { base * 0.5 }
        }
        7 => {
            let base = if a[5] < 20 { a[5] * -3 + 170 } else { 60 - a[5] } as f32;
            if ow[5] { base * 2.0 + if unarmed { 200.0 } else { 0.0 } } else { base * 0.5 }
        }
        8 => {
            let base = if a[3] < 15 { a[3] * -3 + 170 } else { 54 - a[3] } as f32;
            if ow[3] { base * 2.5 + if unarmed { 150.0 } else { 0.0 } } else { base * 0.5 }
        }
        9 => {
            let base = (200 - a[6]) as f32;
            if ow[6] || ow[8] { base * 2.5 + if unarmed { 100.0 } else { 0.0 } } else { base * 0.5 }
        }
        10 => {
            let base = ((30 - a[4]) * 3) as f32;
            if ow[4] { base * 2.0 + if unarmed { 50.0 } else { 0.0 } } else { base * 0.7 }
        }
        11 => {
            let mut v = (200 - a[7]) as f32 * 1.4;
            if ow[7] {
                v *= 1.5;
                if unarmed { v += 100.0; }
            }
            v
        }
        0x0e => (if unarmed { 650.0 } else { 0.0 }) + if !ow[6] { 115.0 } else { (160 - a[6]) as f32 },
        0x0f => (if unarmed { 320.0 } else { 0.0 }) + if !ow[8] { 150.0 } else { (200 - a[6]) as f32 },
        0x10 => (if unarmed { 520.0 } else { 0.0 }) + if !ow[7] { 550.0 } else { ((200 - a[7]) * 2) as f32 },
        0x11 => {
            let mut v = if unarmed { 580.0 } else { 0.0 };
            if (ow[6] && a[6] >= 80) || (ow[5] && a[5] > 4) {
                v -= 10.0;
            } else if ow[3] && a[3] >= 10 {
                v -= 20.0;
            }
            if !ow[1] { v += 110.0; }
            v += (100 - a[1]) as f32;
            if !ow[4] { v += 30.0; }
            v
        }
        0x12 => {
            let v = if unarmed { 400.0 } else { 0.0 };
            if (ow[6] && a[6] >= 40) || (ow[3] && a[3] >= 5) || (ow[5] && a[5] >= 5) {
                v + 10.0
            } else if !ow[2] {
                v + 60.0
            } else {
                v + (40 - a[2]) as f32
            }
        }
        0x14 => {
            let mut v = if unarmed { 2120.0 } else { 0.0 };
            if !ow[3] {
                v += s.enemy_unseen_time.clamp(0.0, 25.0) * 240.0 + 650.0;
            } else {
                v += ((50 - a[3]) * 4) as f32;
            }
            v
        }
        0x16 => (if unarmed { 1400.0 } else { 0.0 }) + if !ow[5] { 180.0 } else { (60 - a[5]) as f32 },
        0x19 => (if unarmed { 700.0 } else { 0.0 }) + if !ow[4] { 230.0 } else { (50 - a[4]) as f32 },
        0x1d | 0x1e => {
            let mut v = if hp < 100.0 && s.armor < 180 { (100.0 - hp) * 3.0 } else { 0.0 };
            if s.armor < 200 { v += ((200 - s.armor) * 3) as f32; }
            if s.armor < 50 && (ow[5] || a[5] > 0) { v += 1000.0; }
            v
        }
        0x1f => 1500.0,
        0x20 | 0x21 | 0x24 => 500.0,
        _ => 0.0,
    };
    if s.hurt_damage > 0.0 {
        score -= s.hurt_damage * 800.0;
    } else {
        score *= s.item_staleness.clamp(0.0, 150.0) * 0.025 + 0.9;
    }
    Some(score)
}

/// Exact OG `EvaluateBotItemPickupScore` (`0x10085450`, used by `R_Lr300_BaseGetItem` `0x10085e60`).
/// Returns `None` when `!check_entity_needs_item_or_ammo` (caller applies `-100.0`).
pub fn evaluate_bot_item_goal_lr300(item_id: u32, s: &BotItemEvalInput) -> Option<f32> {
    if !check_entity_needs_item_or_ammo(item_id, s) {
        return None;
    }
    let hp = s.health;
    let unarmed = !s.has_usable_weapon;
    let ow = &s.owned_weapons;
    let a = &s.ammo;
    let mut score = match item_id {
        0 => {
            if !s.has_medipack {
                if hp < 75.0 { (80.0 - hp) * 15.0 + 1500.0 } else { 1500.0 }
            } else if hp >= 75.0 {
                -100.0
            } else {
                (80.0 - hp) * 15.0 + 700.0
            }
        }
        1..=3 => {
            let mut v = if hp < 25.0 { 400.0 } else { 0.0 };
            if hp < 100.0 { v += (100.0 - hp) * 3.6; } else { v -= 100.0; }
            v
        }
        4 => {
            let mut v = if hp < 25.0 { 800.0 } else { 0.0 };
            if hp < 190.0 { v += (270.0 - hp) * 5.0; } else { v -= 100.0; }
            v
        }
        5 => {
            let mut v = (200 - a[1]) as f32 * 0.25;
            if ow[1] {
                v *= 4.0;
                if unarmed { v += 120.0; }
            }
            v
        }
        6 => {
            let base = (50 - a[2]) as f32;
            if ow[2] { base * 1.2 + if unarmed { 100.0 } else { 0.0 } } else { base * 0.3 }
        }
        7 => {
            let base = if a[5] < 20 { a[5] * -3 + 170 } else { 60 - a[5] } as f32;
            if ow[5] { base * 1.5 + if unarmed { 200.0 } else { 0.0 } } else { base * 0.4 }
        }
        8 => {
            let base = if a[3] < 20 { a[3] * -4 + 190 } else { 54 - a[3] } as f32;
            if ow[3] { base * 1.5 + if unarmed { 100.0 } else { 0.0 } } else { base * 0.4 }
        }
        9 => {
            let base = (200 - a[6]) as f32;
            if ow[6] || ow[8] { base * 1.2 + if unarmed { 100.0 } else { 0.0 } } else { base * 0.4 }
        }
        10 => ((40 - a[4]) * 4) as f32,
        11 => {
            let mut v = (200 - a[7]) as f32 * 1.4;
            if ow[7] {
                v *= 1.5;
                if unarmed { v += 300.0; }
            }
            v
        }
        0x0e => (if unarmed { 650.0 } else { 0.0 }) + if !ow[6] { 115.0 } else { (160 - a[6]) as f32 },
        0x0f => (if unarmed { 320.0 } else { 0.0 }) + if !ow[8] { 150.0 } else { (200 - a[6]) as f32 },
        0x10 => (if unarmed { 920.0 } else { 0.0 }) + if !ow[7] { 350.0 } else { (200 - a[7]) as f32 },
        0x11 => {
            let mut v = if unarmed { 580.0 } else { 0.0 };
            if (ow[6] && a[6] >= 40) || (ow[5] && a[5] > 4) {
                v -= 10.0;
            } else if ow[3] && a[3] >= 10 {
                v -= 20.0;
            }
            if !ow[1] { v += 110.0; }
            v += (100 - a[1]) as f32;
            if !ow[4] { v += 30.0; }
            v
        }
        0x12 => {
            let v = if unarmed { 400.0 } else { 0.0 };
            if (ow[6] && a[6] >= 40) || (ow[3] && a[3] >= 5) || (ow[5] && a[5] >= 5) {
                v + 10.0
            } else if !ow[2] {
                v + 60.0
            } else {
                v + (40 - a[2]) as f32
            }
        }
        0x14 => (if unarmed { 520.0 } else { 0.0 }) + if !ow[3] { 350.0 } else { ((50 - a[3]) * 4) as f32 },
        0x16 => (if unarmed { 900.0 } else { 0.0 }) + if !ow[5] { 180.0 } else { (60 - a[5]) as f32 },
        0x19 => {
            let mut v = if unarmed { 2400.0 } else { 0.0 };
            if !ow[4] {
                v += 1400.0 + s.enemy_unseen_time.clamp(0.0, 50.0) * 100.0 + 700.0;
            } else {
                v += ((50 - a[4]) * 20) as f32;
            }
            v
        }
        0x1d | 0x1e => {
            let mut v = if hp < 100.0 && s.armor < 180 { (100.0 - hp) * 4.0 } else { 0.0 };
            if s.armor < 200 { v += ((200 - s.armor) * 5) as f32; }
            if (s.armor as f32) < hp { v += (hp - s.armor as f32) * 5.0; }
            if (s.armor < 10 && ow[5]) || a[5] > 0 { v += 1800.0; }
            if (s.armor < 200 && ow[5]) || a[5] > 0 { v += ((200 - s.armor) * 10) as f32; }
            v
        }
        0x21 => 1500.0,
        0x1f | 0x20 | 0x24 => 500.0,
        _ => 0.0,
    };
    if s.hurt_damage > 0.0 {
        score -= s.hurt_damage * 800.0;
    } else {
        score *= s.item_staleness.clamp(0.0, 150.0) * 0.025 + 0.9;
    }
    Some(score)
}

/// Exact OG `ScoreBotItemGoalVariantB` (`0x1007ec00`, used by `R_Mario_BaseGetItem` `0x1007f4e0`).
/// Returns `None` when `!check_entity_needs_item_or_ammo` (caller applies `-100.0`).
/// Note: preserves OG's `uVar5` (`usable_mask`) checks in SG/GL/Rifle and operator precedence in armor.
pub fn evaluate_bot_item_goal_mario(item_id: u32, s: &BotItemEvalInput) -> Option<f32> {
    if !check_entity_needs_item_or_ammo(item_id, s) {
        return None;
    }
    let hp = s.health;
    let unarmed = !s.has_usable_weapon;
    let ow = &s.owned_weapons;
    let a = &s.ammo;
    let usable = |i: usize| ow[i] && a[i] > 0;
    let mut score = match item_id {
        0 => {
            if !s.has_medipack {
                if hp < 75.0 { (80.0 - hp) * 15.0 + 1500.0 } else { 1500.0 }
            } else if hp >= 84.0 {
                -100.0
            } else {
                (85.0 - hp) * 15.0 + 700.0
            }
        }
        1..=3 => {
            let mut v = if hp < 25.0 { 200.0 } else { 0.0 };
            if hp < 85.0 { v += (100.0 - hp) * 1.5; } else { v -= 100.0; }
            v
        }
        4 => {
            let mut v = if hp < 25.0 { 400.0 } else { 0.0 };
            if hp < 180.0 { v += (250.0 - hp) * 1.5; } else { v -= 100.0; }
            v
        }
        5 => {
            let mut v = (200 - a[1]) as f32 * 0.25;
            if ow[1] {
                v *= 4.0;
                if unarmed { v += 100.0; }
            }
            v
        }
        6 => {
            let base = ((50 - a[2]) * 3) as f32;
            if ow[2] { base * 2.0 + if unarmed { 200.0 } else { 0.0 } } else { base * 0.5 }
        }
        7 => {
            let base = if a[5] < 30 { (66 - a[5]) * 10 } else { (60 - a[5]) * 4 } as f32;
            if ow[5] {
                base * 2.0 + if unarmed { 300.0 } else { 0.0 } + if a[5] < 20 { 200.0 } else { 0.0 }
            } else {
                base * 0.6
            }
        }
        8 => {
            let base = if a[3] < 10 { (15 - a[3]) * 2 } else { 54 - a[3] } as f32;
            if ow[3] { base * 1.5 + if unarmed { 150.0 } else { 0.0 } } else { base * 0.5 }
        }
        9 => {
            let base = (200 - a[6]) as f32;
            if ow[6] || ow[8] { base * 1.2 + if unarmed { 100.0 } else { 0.0 } } else { base * 0.4 }
        }
        10 => {
            let base = ((40 - a[4]) * 4) as f32;
            if ow[4] { base * 1.2 + if unarmed { 50.0 } else { 0.0 } } else { base * 0.25 }
        }
        11 => {
            let mut v = (200 - a[7]) as f32 * 1.4;
            if ow[7] {
                v *= 1.5;
                if unarmed { v += 400.0; }
            }
            v
        }
        0x0e => (if unarmed { 650.0 } else { 0.0 }) + if !ow[6] { 115.0 } else { (160 - a[6]) as f32 },
        0x0f => (if unarmed { 420.0 } else { 0.0 }) + if !ow[8] { 150.0 } else { (200 - a[6]) as f32 },
        0x10 => (if unarmed { 950.0 } else { 0.0 }) + if !ow[7] { 115.0 } else { (200 - a[7]) as f32 },
        0x11 => {
            let mut v = if unarmed { 500.0 } else { 0.0 };
            if (ow[6] && a[6] >= 40) || (ow[5] && a[5] > 4) { v -= 10.0; }
            if !ow[1] { v += 110.0; }
            v += (100 - a[1]) as f32;
            if !usable(4) { v += 30.0; }
            v
        }
        0x12 => {
            let mut v = if unarmed { 800.0 } else if ow[5] && a[5] > 4 { -10.0 } else { 0.0 };
            if !usable(2) { v += 260.0; } else { v += ((30 - a[2]) * 3) as f32; }
            v
        }
        0x14 => (if unarmed { 720.0 } else { 0.0 }) + if !usable(3) { 50.0 } else { ((50 - a[3]) * 4) as f32 },
        0x16 => {
            let mut v = if unarmed { 2800.0 } else { 0.0 };
            if !usable(5) { v += 200.0; }
            if !ow[5] {
                v += s.enemy_unseen_time.clamp(0.0, 70.0) * 100.0 + 480.0;
            } else if a[5] < 30 {
                v += 750.0;
            } else {
                v += ((50 - a[5]) * 35) as f32;
            }
            v
        }
        0x19 => (if unarmed { 500.0 } else { 0.0 }) + if !usable(4) { 230.0 } else { (50 - a[4]) as f32 },
        0x1d | 0x1e => {
            let mut v = if hp < 70.0 && s.armor < 100 { (90.0 - hp) * 2.5 } else { 0.0 };
            if s.armor < 200 { v += (200 - s.armor) as f32 * 1.5; }
            if (s.armor < 10 && ow[5]) || a[5] > 0 { v += 900.0; }
            v
        }
        0x1f | 0x20 | 0x21 | 0x24 => 500.0,
        _ => 0.0,
    };
    if s.hurt_damage > 0.0 {
        score -= s.hurt_damage * 800.0;
    } else {
        score *= s.item_staleness.clamp(0.0, 150.0) * 0.02 + 0.5;
    }
    Some(score)
}

/// Exact OG `ScoreBotItemGoalVariantC` (`0x1008ab50`, used by `R_Ron_BaseGetItem` `0x1008b4d0`).
/// Returns `None` when `!check_entity_needs_item_or_ammo` (caller applies `-100.0`).
pub fn evaluate_bot_item_goal_ron(item_id: u32, s: &BotItemEvalInput) -> Option<f32> {
    if !check_entity_needs_item_or_ammo(item_id, s) {
        return None;
    }
    let hp = s.health;
    let unarmed = !s.has_usable_weapon;
    let ow = &s.owned_weapons;
    let a = &s.ammo;
    let mut score = match item_id {
        0 => {
            if !s.has_medipack {
                if hp < 75.0 { (80.0 - hp) * 15.0 + 1500.0 } else { 1500.0 }
            } else if hp >= 75.0 {
                -100.0
            } else {
                (80.0 - hp) * 15.0 + 700.0
            }
        }
        1..=3 => {
            let mut v = if hp < 25.0 { 500.0 } else { 0.0 };
            if hp < 100.0 { v += (100.0 - hp) * 7.0 + 100.0; } else { v -= 100.0; }
            v
        }
        4 => {
            let mut v = if hp < 25.0 { 700.0 } else { 0.0 };
            if hp < 200.0 { v += (250.0 - hp) * 7.0; } else { v -= 100.0; }
            v
        }
        5 => {
            let mut v = (200 - a[1]) as f32 * 0.5;
            if ow[1] {
                v *= 4.0;
                if unarmed { v += 320.0; }
            }
            v
        }
        6 => {
            let base = (50 - a[2]) as f32;
            if ow[2] { base * 1.2 + if unarmed { 120.0 } else { 0.0 } } else { base * 0.3 }
        }
        7 => {
            let base = if a[5] < 20 { (45 - a[5]) * 2 } else { 60 - a[5] } as f32;
            if ow[5] { base * 1.5 + if unarmed { 320.0 } else { 0.0 } } else { base * 0.4 }
        }
        8 => {
            let base = if a[3] < 20 { (35 - a[3]) * 2 } else { 54 - a[3] } as f32;
            if ow[3] { base * 1.5 + if unarmed { 120.0 } else { 0.0 } } else { base * 0.4 }
        }
        9 => {
            let base = (200 - a[6]) as f32;
            if ow[6] || ow[8] { base * 3.2 + if unarmed { 420.0 } else { 0.0 } } else { base * 0.6 }
        }
        10 => {
            let base = ((40 - a[4]) * 8) as f32;
            if ow[4] { base * 1.5 + if unarmed { 120.0 } else { 0.0 } } else { base * 0.3 }
        }
        11 => {
            let mut v = ((200 - a[7]) * 2) as f32;
            if ow[7] {
                v *= 1.5;
                if unarmed { v += 300.0; }
            }
            v
        }
        0x0e => {
            let mut v = if unarmed { 1350.0 } else { 0.0 };
            if !ow[6] {
                v += s.enemy_unseen_time.clamp(0.0, 50.0) * 150.0 + 115.0;
            } else {
                v += (160 - a[6]) as f32;
            }
            v
        }
        0x0f => (if unarmed { 320.0 } else { 0.0 }) + if !ow[8] { 150.0 } else { (200 - a[6]) as f32 },
        0x10 => (if unarmed { 620.0 } else { 0.0 }) + if !ow[7] { 750.0 } else { ((200 - a[7]) * 4) as f32 },
        0x11 => {
            let mut v = if unarmed { 1580.0 } else { 0.0 };
            if !ow[1] {
                v += s.enemy_unseen_time.clamp(0.0, 45.0) * 40.0 + 210.0;
            }
            v + (200 - a[1]) as f32
        }
        0x12 => (if unarmed { 350.0 } else { 0.0 }) + if !ow[2] { 60.0 } else { (40 - a[2]) as f32 },
        0x14 => (if unarmed { 420.0 } else { 0.0 }) + if !ow[3] { 150.0 } else { (50 - a[3]) as f32 },
        0x16 => (if unarmed { 800.0 } else { 0.0 }) + if !ow[5] { 180.0 } else { (60 - a[5]) as f32 },
        0x19 => (if unarmed { 500.0 } else { 0.0 }) + if !ow[4] { 230.0 } else { ((50 - a[4]) * 6) as f32 },
        0x1d | 0x1e => {
            let mut v = if hp < 100.0 && s.armor < 180 { (100.0 - hp) * 4.0 } else { 0.0 };
            if s.armor < 200 { v += ((200 - s.armor) * 5) as f32; }
            if (s.armor < 10 && ow[5]) || a[5] > 0 { v += 1000.0; }
            v
        }
        0x1f => 2500.0,
        0x20 | 0x21 | 0x24 => 500.0,
        _ => 0.0,
    };
    if s.hurt_damage > 0.0 {
        score -= s.hurt_damage * 800.0;
    } else {
        score *= s.item_staleness.clamp(0.0, 150.0) * 0.025 + 0.9;
    }
    Some(score)
}

/// Exact OG `ScoreBotItemGoalVariantD` (`0x10090640`, used by `R_Gregor_BaseGetItem` `0x10091190`).
/// Returns `None` when `!check_entity_needs_item_or_ammo` (caller applies `-100.0`).
pub fn evaluate_bot_item_goal_gregor(item_id: u32, s: &BotItemEvalInput) -> Option<f32> {
    if !check_entity_needs_item_or_ammo(item_id, s) {
        return None;
    }
    let hp = s.health;
    let unarmed = !s.has_usable_weapon;
    let ow = &s.owned_weapons;
    let a = &s.ammo;
    let usable = |i: usize| ow[i] && a[i] > 0;
    let mut score = match item_id {
        0 => {
            if !s.has_medipack {
                if hp < 75.0 { (80.0 - hp) * 15.0 + 1500.0 } else { 1500.0 }
            } else if hp >= 75.0 {
                -100.0
            } else {
                (80.0 - hp) * 15.0 + 700.0
            }
        }
        1..=3 => {
            let mut v = if hp < 25.0 { 200.0 } else { 0.0 };
            if hp < 100.0 { v += (100.0 - hp) * 2.5 + 100.0; } else { v -= 100.0; }
            v
        }
        4 => {
            let mut v = if hp < 25.0 { 400.0 } else { 0.0 };
            if hp < 200.0 { v += (250.0 - hp) * 2.5; } else { v -= 100.0; }
            v
        }
        5 => {
            let mut v = (200 - a[1]) as f32 * 0.25;
            if ow[1] {
                v *= 4.0;
                if unarmed { v += 320.0; }
            }
            v
        }
        6 => {
            let base = (50 - a[2]) as f32;
            if ow[2] { base * 1.5 + if unarmed { 120.0 } else { 0.0 } } else { base * 0.4 }
        }
        7 => {
            let base = if a[5] < 20 { (71 - a[5]) * 10 } else { (50 - a[5]) * 5 } as f32;
            if ow[5] { base * 1.5 + if unarmed { 320.0 } else { 0.0 } } else { base * 0.4 }
        }
        8 => {
            let base = if a[3] < 20 { a[3] * -3 + 170 } else { 54 - a[3] } as f32;
            if ow[3] { base * 1.5 + if unarmed { 120.0 } else { 0.0 } } else { base * 0.4 }
        }
        9 => {
            let base = if a[6] < 1 { 500.0 } else { ((200 - a[6]) * 6) as f32 };
            if ow[6] || ow[8] { base * 5.2 + if unarmed { 720.0 } else { 0.0 } } else { base * 0.65 }
        }
        10 => {
            let base = ((40 - a[4]) * 4) as f32;
            if ow[4] { base * 1.5 + if unarmed { 120.0 } else { 0.0 } } else { base * 0.3 }
        }
        11 => {
            let mut v = (200 - a[7]) as f32 * 1.4;
            if ow[7] {
                v *= 1.5;
                if unarmed { v += 300.0; }
            }
            v
        }
        0x0e => {
            let mut v = if unarmed { 2000.0 } else { 0.0 };
            if usable(6) { v += 400.0; }
            if ow[6] {
                v + ((200 - a[6]) * 2) as f32
            } else {
                v + 580.0 + s.enemy_unseen_time.clamp(0.0, 70.0) * 100.0
            }
        }
        0x0f => {
            let mut v = if unarmed { 2600.0 } else { 0.0 };
            if usable(8) { v += 400.0; }
            if ow[8] {
                v + if a[6] < 1 { 800.0 } else { ((200 - a[6]) * 2) as f32 }
            } else {
                v + 780.0 + s.enemy_unseen_time.clamp(0.0, 70.0) * 100.0
            }
        }
        0x10 => (if unarmed { 900.0 } else { 0.0 }) + if !ow[7] { 230.0 } else { (200 - a[7]) as f32 * 1.4 },
        0x11 => {
            let mut v = if unarmed { 480.0 } else { 0.0 };
            if (ow[6] && a[6] >= 40) || (ow[5] && a[5] > 4) { v -= 10.0; }
            else if ow[3] && a[3] >= 10 { v -= 20.0; }
            if !ow[1] { v += 110.0; }
            v += (100 - a[1]) as f32;
            if !ow[4] { v += 30.0; }
            v
        }
        0x12 => {
            let v = if unarmed { 300.0 } else { 0.0 };
            if (ow[6] && a[6] >= 40) || (ow[3] && a[3] >= 5) || (ow[5] && a[5] >= 5) {
                v + 10.0
            } else if !ow[2] {
                v + 60.0
            } else {
                v + (40 - a[2]) as f32
            }
        }
        0x14 => {
            let mut v = if unarmed { 220.0 } else { 0.0 };
            if !ow[3] {
                v += s.enemy_unseen_time.clamp(0.0, 25.0) * 40.0 + 150.0;
            } else {
                v += ((50 - a[3]) * 4) as f32;
            }
            v
        }
        0x16 => {
            let mut v = if unarmed { 1200.0 } else { 0.0 };
            if usable(5) { v += 200.0; }
            if ow[5] {
                v + ((50 - a[5]) * 4) as f32
            } else {
                v + 480.0 + s.enemy_unseen_time.clamp(0.0, 70.0) * 100.0
            }
        }
        0x19 => (if unarmed { 700.0 } else { 0.0 }) + if !ow[4] { 230.0 } else { (50 - a[4]) as f32 },
        0x1d | 0x1e => {
            let mut v = if hp < 100.0 && s.armor < 180 { (100.0 - hp) * 10.0 } else { 0.0 };
            if s.armor < 200 {
                v += ((200 - s.armor) * 10) as f32;
                if ow[5] || a[5] > 0 { v += ((200 - s.armor) * 10) as f32; }
            }
            v
        }
        0x1f | 0x20 | 0x21 | 0x24 => 500.0,
        _ => 0.0,
    };
    if s.hurt_damage > 0.0 {
        score -= s.hurt_damage * 800.0;
    } else {
        score *= s.item_staleness.clamp(0.0, 150.0) * 0.025 + 0.9;
    }
    Some(score)
}

/// Per-bot `R_*_Fighting_Control` enemy-selection score delta:
/// - `Baster`/`Lr300`/`Ron`/`Gregor` shared (`0x1007a380`):
///   `+150.0` if targeting self, `+dist_sq * (500.0 / 300.0^2)` within `300.0u`,
///   and `(enemy_frags - my_frags) * 10.0`.
/// - `Mario` (`0x10080850`):
///   `+250.0` if targeting self, `+dist_sq * (1500.0 / 800.0^2)` within `800.0u`,
///   and `(enemy_frags - my_frags) * 20.0`.
/// - `Generic` (`0x100c3170`): falls back to [`fighting_control_enemy_score_delta`].
pub fn fighting_control_enemy_score_delta_for_persona(
    persona: BotItemPersona,
    targeting_me: bool,
    my_health: f32,
    enemy_health: f32,
    my_frags: i32,
    enemy_frags: i32,
    dz: f32,
    dist: f32,
    is_human: bool,
) -> f32 {
    match persona {
        BotItemPersona::Generic => fighting_control_enemy_score_delta(
            targeting_me,
            my_health,
            enemy_health,
            dz,
            dist,
            is_human,
        ),
        BotItemPersona::Mario => {
            let mut s = if targeting_me { 250.0 } else { 0.0 };
            if dist <= 800.0 {
                s += dist * dist * 0.00234375;
            }
            s + (enemy_frags - my_frags) as f32 * 20.0
        }
        BotItemPersona::Baster
        | BotItemPersona::Lr300
        | BotItemPersona::Ron
        | BotItemPersona::Gregor => {
            let mut s = if targeting_me { 150.0 } else { 0.0 };
            if dist <= 300.0 {
                s += dist * dist * 0.0055555557;
            }
            s + (enemy_frags - my_frags) as f32 * 10.0
        }
    }
}

/// Exact OG `Mario_FindItem_Think` (`0x1007b350`) / `Lr300_FindItem_Think` (`0x10081800`)
/// signed enemy-proximity item score term (`local_28 * local_30 * 0.01`).
/// Negative `power` repels the bot from items near enemies; positive `power` pulls it toward them.
pub fn find_item_enemy_proximity_score(
    persona: BotItemPersona,
    health: f32,
    armor: i32,
    has_usable_weapon: bool,
    has_usable_rl: bool,
    has_usable_rifle: bool,
    item_pos: [f32; 3],
    enemies: &[([f32; 3], f32, bool, bool)], // (pos, bot_dist, is_current_enemy, targets_me)
) -> f32 {
    let power = match persona {
        BotItemPersona::Mario => {
            let mut p = (health - 50.0) + (armor - 50) as f32 * 0.4;
            if !has_usable_weapon { p -= 50.0; }
            if has_usable_rl && health > 40.0 { p += 50.0; }
            p
        }
        BotItemPersona::Lr300 => {
            let mut p = (75.0 - health) + (40 - armor) as f32 * 0.25;
            if !has_usable_weapon { p -= 65.0; }
            if has_usable_rifle && health > 30.0 { p += 50.0; }
            p
        }
        _ => return 0.0,
    };
    let mut sum = 0.0f32;
    for &(epos, bot_dist, is_cur, targets_me) in enemies {
        let dx = item_pos[0] - epos[0];
        let dy = item_pos[1] - epos[1];
        let dz = item_pos[2] - epos[2];
        if dx.abs() <= 1024.0 && dy.abs() <= 1024.0 && dz.abs() <= 1024.0 {
            let d2 = dx * dx + dy * dy + dz * dz;
            if d2 <= 1_048_576.0 {
                let d = d2.sqrt();
                let weight = 1.0 + if is_cur { 1.0 } else { 0.0 } + if targets_me { 1.0 } else { 0.0 };
                let scale = if d < bot_dist { 0.1 } else { 0.05 };
                sum += weight * (1024.0 - d) * scale;
            }
        }
    }
    sum * power * 0.01
}

/// Per-bot `R_*_BaseOrgCtrl` (`Baster` `0x1007a100`, `Mario` `0x10080620`,
/// `Lr300`/`Ron`/`Gregor` shared `0x1008c500`). Unlike generic `AICallback_R_BaseOrgCtrl`
/// (`0x100c2e60`), none of the 5 shipped bot overrides apply the breakaway/ledge penalty.
pub fn base_org_ctrl_item_score_delta_for_persona(
    persona: BotItemPersona,
    dist: f32,
    bad_pos_near: bool,
    has_breakaway: bool,
    in_water: bool,
    same_rp: bool,
) -> f32 {
    if persona == BotItemPersona::Generic {
        base_org_ctrl_item_score_delta(dist, bad_pos_near, has_breakaway, in_water, same_rp)
    } else {
        let mut score = 100.0 - dist * 0.03;
        if bad_pos_near {
            score -= 400.0;
        }
        score
    }
}

/// Exact OG `R_*_BaseOrgCtrl` (`Baster` `0x1007a100`, `Mario` `0x10080620`,
/// `Lr300`/`Ron`/`Gregor` shared `0x1008c500`) airborne suppression on category-6
/// items: subtracts `20000.0` when `(CIdealWorld::dwMotion_flags & BOT_AIRBORNE) != 0`
/// (from `IsBotAirborneOrFalling` at `0x100da6c0`) and
/// `pMain_objective` is active with a script or target-field procedure.
/// Generic `AICallback_R_BaseOrgCtrl` (`0x100c2e60`) does not apply this penalty.
pub fn base_org_ctrl_airborne_item_penalty(
    persona: BotItemPersona,
    airborne_with_main_objective: bool,
) -> f32 {
    if airborne_with_main_objective && persona != BotItemPersona::Generic {
        -20_000.0
    } else {
        0.0
    }
}

/// Exact OG `R_Baster_BaseOrgCtrl` (`0x1007a100`) airborne suppression on
/// combat (`category == 1`, subtypes `2..=4`) and movement (`category == 2`,
/// subtype `!= 3`) rules: subtracts `10000.0` when `(CIdealWorld::dwMotion_flags & BOT_AIRBORNE) != 0`
/// and `pMain_objective` is active. `Mario`/`Lr300`/`Ron`/`Gregor`/`Generic`
/// do not apply this penalty on categories `1`/`2`.
pub fn base_org_ctrl_airborne_action_penalty(
    persona: BotItemPersona,
    category: u8,
    subtype: u8,
    airborne_with_main_objective: bool,
) -> f32 {
    if !airborne_with_main_objective || persona != BotItemPersona::Baster {
        return 0.0;
    }
    match category {
        1 if (2..=4).contains(&subtype) => -10_000.0,
        2 if subtype != 3 => -10_000.0,
        6 => -20_000.0,
        _ => 0.0,
    }
}

/// OG `CIdealWorld::UpdateBotMovementAndAimControls` (`0x100ce580`)
/// per-10Hz-tick yaw/pitch turn clamp for skill digit 4 (`0..=9`):
/// `((s + 2.0)^2 * 0.5 + 8.0)` degrees per `0.10s` think tick.
pub fn og_nav_turn_rate_deg(skill: u8) -> f32 {
    let s = skill.min(9) as f32;
    (s + 2.0) * (s + 2.0) * 0.5 + 8.0
}

/// Exact OG `EvaluateEnemyThreatPower` (`0x100c11e0`) distance- and elevation-weighted
/// enemy threat power score (base `100.0`).
///
/// Intentional fixes relative to OG typos noted in Ghidra:
/// - Hyperblaster active-weapon bonus checks mask bit `0x40` (not RL bit `0x20`).
/// - Elektra uses its own ammo slot (`ammo[7]`, index matching `weapon_idx == 7`).
pub fn evaluate_enemy_threat_power(
    delta: [f32; 3],
    active_weapon: usize,
    owned_weapons: &[bool; 9],
    ammo: &[i32; 9],
) -> f32 {
    let dist = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
    let has = |idx: usize| idx < 9 && owned_weapons[idx] && ammo[idx] > 0;
    let mut power = 100.0;
    // MG (1, mask 0x02)
    if has(1) {
        power += (ammo[1].min(25) * 2) as f32;
    }
    // SG (2, mask 0x04)
    if has(2) {
        power += (128.0 / (dist + 128.0)) * (ammo[2].min(10) * 3) as f32;
    }
    // GL (3, mask 0x08)
    if has(3) {
        let elev = if delta[2] <= 0.0 { 1.2 } else { 0.5 };
        power += (200.0 / (dist + 200.0)) * elev * (ammo[3].min(10) * 6) as f32;
    }
    // Sonic/Rifle (4, mask 0x10)
    if has(4) {
        power += if ammo[4] < 3 {
            (ammo[4] * 30) as f32
        } else {
            100.0
        };
    }
    // RL (5, mask 0x20)
    if has(5) {
        power += (512.0 / (dist + 512.0)) * (ammo[5].min(12) * 8) as f32;
    }
    // HB (6, mask 0x40)
    if has(6) {
        power += (512.0 / (dist + 512.0)) * ammo[6].min(100) as f32;
    }
    // Elektra / Rail (7, mask 0x80)
    if has(7) {
        power += (ammo[7].min(30) * 4) as f32;
    }
    // Extra (8, mask 0x100)
    if owned_weapons[8] {
        power += 100.0;
    }
    // Active-weapon bonus matching `0x100c11e0`.
    let active_bonus = match active_weapon {
        1 if has(1) => 50.0,
        2 if has(2) => 50.0,
        3 if has(3) => 80.0,
        4 if has(4) => 120.0,
        5 if has(5) => 120.0,
        6 if has(6) => 100.0,
        7 if has(7) => 250.0,
        8 if owned_weapons[8] => 100.0,
        _ => 0.0,
    };
    power + active_bonus
}

/// Relative enemy threat-power delta from `R_*_Fighting` (`0x100c2d22`..`0x100c2d6b`).
pub fn fighting_enemy_threat_power_delta(
    curr_power: f32,
    cand_power: f32,
    d_ratio: f32,
) -> f32 {
    if curr_power <= 1e-3 || cand_power <= 1e-3 {
        return 0.0;
    }
    if cand_power > curr_power * 1.2 {
        ((cand_power * d_ratio) / curr_power).min(6.0) * 30.0
    } else if curr_power > cand_power * 1.2 {
        -((curr_power * d_ratio) / cand_power).min(6.0) * 30.0
    } else {
        0.0
    }
}

/// Per-bot `R_*_Fighting` (`Baster` `0x10079850`, `Mario` `0x1007fd30`,
/// `Lr300` `0x100866c0`, `Ron` `0x1008bc90`, `Gregor` `0x10091900`,
/// generic `0x100c26d0`) enemy-target scoring branch (`iVar5 == 1`).
#[allow(clippy::too_many_arguments)]
pub fn fighting_enemy_score_delta_for_persona(
    persona: BotItemPersona,
    curr_d2: f32,
    cand_d2: f32,
    curr_visible: bool,
    cand_visible: bool,
    curr_targeting_me: bool,
    cand_targeting_me: bool,
    curr_frags: i32,
    cand_frags: i32,
) -> f32 {
    let (ratio_thresh, dist_num, vis_bonus, vis_slope, tgt_mult, tgt_bonus, frag_scale) =
        match persona {
            BotItemPersona::Baster => (1.4, 50.0, 150.0, 0.003, 20.0, 50.0, 12.0),
            BotItemPersona::Mario => (1.4, 40.0, 550.0, 0.008, 150.0, 150.0, 0.0),
            BotItemPersona::Lr300 => (1.5, 0.2, 550.0, 0.006, 20.0, 50.0, 0.0),
            BotItemPersona::Ron => (1.5, 0.2, 350.0, 0.004, 20.0, 50.0, 12.0),
            BotItemPersona::Gregor => (1.5, 0.2, 250.0, 0.004, 20.0, 50.0, 12.0),
            BotItemPersona::Generic => (1.5, 0.2, 250.0, 0.003, 20.0, 50.0, 0.0),
        };
    let mut score = 0.0;
    if curr_d2 > cand_d2 * ratio_thresh {
        score += (curr_d2 * dist_num) / (cand_d2 + 1000.0) + 100.0;
    } else if cand_d2 > curr_d2 * ratio_thresh {
        score -= (cand_d2 * dist_num) / (curr_d2 + 1000.0) + 100.0;
    }
    if !curr_visible && cand_visible {
        score += vis_bonus;
        if cand_d2 < 200_000.0 {
            score += (200_000.0 - cand_d2) * vis_slope;
        }
    }
    let d_ratio = if curr_d2 > 1e-3 {
        (cand_d2 / curr_d2).clamp(0.1, 10.0)
    } else {
        1.0
    };
    if cand_targeting_me {
        score += d_ratio * tgt_mult;
        if !curr_targeting_me {
            score += tgt_bonus;
        }
    }
    if !curr_targeting_me && frag_scale != 0.0 {
        score += (cand_frags - curr_frags) as f32 * frag_scale;
    }
    score
}

/// Per-bot `R_*_TakeItem` (`Baster` `0x10079460`, `Mario` `0x1007f990`,
/// `Lr300` `0x10086230`, `Ron` `0x1008b8b0`, `Gregor` `0x10091550`,
/// generic `0x100c23e0`) category-6 (`S_TakeItem`, subtype 0) competing-item
/// scoring modifier when an `OB_TakeItem` target is already active.
#[allow(clippy::too_many_arguments)]
pub fn take_item_score_delta_for_persona(
    persona: BotItemPersona,
    cur_dist: f32,
    cur_goal_score: f32,
    cur_is_health: bool,
    bot_health: f32,
    cand_dist: f32,
    cand_needed: bool,
    cand_pickup_score: f32,
    cand_fp: f32,
    cand_respawn_remaining: f32,
    direct_path: bool,
    remaining_nav_hops: i32,
) -> f32 {
    if persona == BotItemPersona::Lr300 {
        // `AICallback_R_Lr300_TakeItem` (`0x10086230`) applies the `-2000.0` unneeded
        // and respawn penalties on top of `R_Lr300_BaseGetItem` (`0x10085e60`).
        // Do NOT re-add `(cand_fp + 1.0) * cand_pickup_score` here: `sim_bots.rs`
        // already includes it in `base_score`, and adding it a second time only to
        // competing items (`p.origin != prev`) causes 30 Hz ping-ponging (267 flips/30s
        // on Cross, 262 on ruiner, 261 on scf, 120 on trial).
        if !cand_needed {
            return -2000.0;
        }
        let mut delta = 0.0;
        if cand_respawn_remaining > 5.0 {
            delta -= 1500.0;
        } else if cand_respawn_remaining > 0.0 {
            delta -= (cand_respawn_remaining + 5.0) * 100.0;
        }
        let _ = (cand_fp, cand_pickup_score);
        return delta;
    }

    let (dist_scale, hp_scale, direct_bonus, hop_scale, closer_bonus) = match persona {
        BotItemPersona::Baster => (0.015, 0.03, 200.0, 10.0, 130.0),
        BotItemPersona::Mario => (0.01, 0.03, 300.0, 5.0, 130.0),
        BotItemPersona::Ron => (0.012, 0.03, 200.0, 10.0, 100.0),
        BotItemPersona::Gregor => (0.005, 0.03, 200.0, 10.0, 150.0),
        BotItemPersona::Generic => (0.005, 0.1, 200.0, 10.0, 0.0),
        BotItemPersona::Lr300 => unreachable!(),
    };

    let mut base = if cur_dist < 1000.0 {
        let mut g = (1000.0 - cur_dist) * cur_goal_score * dist_scale;
        if persona != BotItemPersona::Generic && cur_dist < 300.0 {
            g += g;
        }
        if bot_health < 75.0 && cur_is_health {
            g *= (100.0 - bot_health) * hp_scale;
        }
        g
    } else {
        0.0
    };
    base += if direct_path {
        direct_bonus
    } else {
        (remaining_nav_hops.max(0) as f32) * hop_scale
    };

    match persona {
        BotItemPersona::Mario => -130.0,
        BotItemPersona::Generic => -2000.0 - base,
        BotItemPersona::Baster | BotItemPersona::Ron | BotItemPersona::Gregor => {
            if cand_dist < cur_dist {
                -(cur_goal_score + closer_bonus)
            } else {
                -((cand_dist / (cur_dist + 1.0)) * cur_goal_score + 130.0)
            }
        }
        BotItemPersona::Lr300 => unreachable!(),
    }
}

/// Exact OG `R_*_TakeItem` (`Baster` `0x10079460`, `Mario` `0x1007f990`, `Lr300` `0x10086230`,
/// `Ron` `0x1008b8b0`, `Gregor` `0x10091550`, generic `0x100c23e0`) category-1 (`S_NewEvas`,
/// `S_NewPros`, `S_NewDuel`, subtypes `2..=4`) score penalty while `OB_TakeItem` is active.
/// When this penalty drives `S_NewEvas`/`S_NewPros`/`S_NewDuel` below `S_DuringSooting` (`+100.0`),
/// the bot continues executing `OB_TakeItem` movement while aiming and shooting at the enemy.
#[allow(clippy::too_many_arguments)]
pub fn take_item_combat_movement_penalty_for_persona(
    persona: BotItemPersona,
    cur_dist: f32,
    cur_goal_score: f32,
    cur_item_id: i32,
    bot_health: f32,
    has_usable_weapon: bool,
    has_valid_nav: bool,
    direct_path: bool,
    remaining_nav_hops: i32,
) -> f32 {
    let (dist_scale, hp_scale, direct_bonus, hop_scale, unarmed_mult, fav_weapon, low_hp_thresh, low_hp_scale) =
        match persona {
            BotItemPersona::Baster => (0.015, 0.03, 500.0, 10.0, 4.0, Some((20, 500.0)), 75.0, 0.04),
            BotItemPersona::Mario => (0.010, 0.03, 300.0, 5.0, 1.0, Some((22, 200.0)), 40.0, 0.02),
            BotItemPersona::Lr300 => (0.022, 0.04, 550.0, 9.0, 1.0, Some((25, 100.0)), 75.0, 0.05),
            BotItemPersona::Ron => (0.012, 0.03, 500.0, 8.0, 1.0, Some((22, 100.0)), 75.0, 0.02),
            BotItemPersona::Gregor => (0.005, 0.03, 200.0, 10.0, 1.0, Some((20, 100.0)), 0.0, 0.0),
            BotItemPersona::Generic => (0.005, 0.10, 200.0, 10.0, 1.0, None, 75.0, 0.01),
        };
    let is_health = (0..=4).contains(&cur_item_id);
    let is_weapon = (13..=28).contains(&cur_item_id);
    let mut base = if cur_dist < 1000.0 {
        let mut g = (1000.0 - cur_dist) * cur_goal_score * dist_scale;
        if persona != BotItemPersona::Generic && cur_dist < 300.0 {
            g += g;
        }
        if bot_health < 75.0 && is_health {
            g *= (100.0 - bot_health) * hp_scale;
        }
        g
    } else {
        0.0
    };
    if has_valid_nav {
        base += if direct_path {
            direct_bonus
        } else {
            ((64 - remaining_nav_hops).max(0) as f32) * hop_scale
        };
    }
    let mut delta = -base;
    if !has_usable_weapon {
        if is_weapon {
            delta -= base * unarmed_mult;
        }
        if let Some((fav_id, fav_pen)) = fav_weapon {
            if cur_item_id == fav_id {
                delta -= fav_pen;
            }
        }
    }
    if is_health && bot_health < low_hp_thresh {
        delta -= (75.0 - bot_health) * base * low_hp_scale;
    }
    delta
}

/// Active CTF role passed to [`ctf_take_item_score_delta`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CtfItemRole {
    MainOnly,
    Carrier,
    BaseDefender,
    CarrierDefender,
    FlagReturn,
}

/// Inputs for exact OG `ShineEng.dll` `S_TakeItem` CTF rule scoring:
/// `AICallback_CTF_R_Main` (`0x10095f20`), `AICallback_CTF_R_Carrier` (`0x100967d0`),
/// `AICallback_CTF_R_BaseDefender` (`0x10096c60`), and `AICallback_CTF_R_FlagReturn` (`0x10097460`).
#[derive(Clone, Copy, Debug)]
pub struct CtfItemScoreParams {
    pub role: CtfItemRole,
    pub item_id: u32,
    pub is_own_flag: bool,
    pub is_enemy_flag: bool,
    pub is_dropped_flag: bool,
    pub own_flag_carried: bool,
    pub bot_carries_enemy_flag: bool,
    pub has_usable_weapon: bool,
    pub dist_to_bot: f32,
    pub dist_to_own_flag: f32,
    pub base_defender_active: bool,
    pub base_defender_is_main: bool,
    pub same_cluster_as_own_flag: bool,
    pub adj_cluster_as_own_flag: bool,
}

/// Computes the exact additive CTF `S_TakeItem` rule score delta from `ShineEng.dll`:
/// - `AICallback_CTF_R_Main` (`0x10095f20`): own/enemy flag weights and carry-time distraction gate.
/// - `AICallback_CTF_R_Carrier` (`0x100967d0`): `+4000.0` unarmed weapon boost and both-carried
///   stand-proximity pickup bonuses.
/// - `AICallback_CTF_R_BaseDefender` (`0x10096c60`): `+400.0` within `400u` of own stand,
///   `-(min(d, 1200) - 400) * 12` beyond.
/// - `AICallback_CTF_R_FlagReturn` (`0x10097460`): `+14000.0` for dropped own flag.
pub fn ctf_take_item_score_delta(p: &CtfItemScoreParams) -> f32 {
    let mut score = 0.0f32;

    // `AICallback_CTF_R_Main` (`0x10095f20`)
    if p.bot_carries_enemy_flag {
        if p.own_flag_carried && p.dist_to_own_flag < 1200.0 {
            if p.dist_to_own_flag > 400.0 {
                let d = p.dist_to_own_flag.min(1000.0);
                score -= (d - 400.0) * 2.0;
            }
        } else if !p.is_own_flag && !p.is_enemy_flag {
            // Suppress distracting pickups while running the enemy flag home.
            score -= 32000.0;
        }
    }
    if p.is_own_flag {
        if !p.is_dropped_flag {
            score -= 2000.0;
        } else {
            score += 300.0;
            if p.dist_to_bot <= 512.0 {
                score += 450.0;
            }
            if p.dist_to_bot <= 300.0 {
                score += 1450.0;
            }
        }
    }
    if p.is_enemy_flag {
        if p.bot_carries_enemy_flag {
            score -= 2100.0;
        } else {
            score += 200.0;
            if p.dist_to_bot <= 512.0 {
                score += 250.0;
            }
            if p.own_flag_carried {
                score += 5200.0;
            }
        }
    }

    // Role-specific CTF rule evaluators.
    match p.role {
        // `AICallback_CTF_R_Carrier` (`0x100967d0`)
        CtfItemRole::Carrier => {
            if !p.own_flag_carried
                && !p.bot_carries_enemy_flag
                && !p.has_usable_weapon
                && (13..=28).contains(&p.item_id)
            {
                score += 4000.0;
            }
            if p.own_flag_carried
                && p.bot_carries_enemy_flag
                && !p.is_own_flag
                && p.dist_to_own_flag <= 1200.0
            {
                let d = p.dist_to_own_flag.min(900.0);
                let mut bonus = (900.0 - d) * 10.0;
                if p.item_id <= 4 {
                    bonus *= 1.5;
                } else if (29..=30).contains(&p.item_id) {
                    bonus *= 2.0;
                }
                score += bonus;
            }
        }
        // `AICallback_CTF_R_BaseDefender` (`0x10096c60`)
        CtfItemRole::BaseDefender if p.base_defender_active => {
            if p.base_defender_is_main {
                score -= 1200.0;
            }
            if p.dist_to_own_flag < 400.0 {
                score += 400.0;
            } else {
                score -= (p.dist_to_own_flag.min(1200.0) - 400.0) * 12.0;
            }
            if p.same_cluster_as_own_flag {
                score += 200.0;
            } else if p.adj_cluster_as_own_flag {
                score += 150.0;
            }
        }
        // `AICallback_CTF_R_FlagReturn` (`0x10097460`)
        CtfItemRole::FlagReturn if p.is_own_flag && p.is_dropped_flag => {
            score += 14000.0;
        }
        _ => {}
    }

    score
}

/// Exact OG `AICallback_R_BaseOrgCtrl` (`0x100c2e60`) item pickup scoring modifier.
pub fn base_org_ctrl_item_score_delta(
    dist_to_bot: f32,
    bad_pos_near: bool,
    has_breakaway: bool,
    in_water: bool,
    same_refpoint: bool,
) -> f32 {
    let mut score = 100.0 - dist_to_bot * 0.03;
    if bad_pos_near {
        score -= 400.0;
    }
    if has_breakaway {
        score -= 100.0;
        if !in_water {
            score -= 300.0;
        }
        if !same_refpoint {
            score -= 50.0;
        }
        if dist_to_bot > 100.0 {
            score -= (dist_to_bot.min(500.0) - 100.0) * 10.0;
        }
    }
    score
}

/// Exact OG `AICallback_R_FightingEvas` (`0x100c3430`) item pickup scoring modifier
/// when evaluating pickups with an active combat enemy.
pub fn fighting_evas_item_score_delta(
    item_id: u32,
    bot_hp: f32,
    has_usable_weapon: bool,
    item_dist: f32,
    enemy_dist: f32,
    dot_to_enemy: f32,
) -> f32 {
    fighting_evas_item_score_delta_for_persona(
        BotItemPersona::Generic,
        item_id,
        bot_hp,
        has_usable_weapon,
        item_dist,
        enemy_dist,
        dot_to_enemy,
        0.0,
    )
}

/// Persona-aware `R_*_FightingEvas` item pickup scoring modifier:
/// - `Baster` (`0x1007a510`), `Lr300` (`0x10087110`), `Ron` (`0x1008c740`), and
///   `Gregor` (`0x10092160`) additionally add `(fp + 1.0) * (300.0 - item_dist / 300.0) * 0.5`
///   when `enemy_dist <= item_dist * 0.7` and `item_dist < 90000.0` (OG compares linear dist
///   against `300.0^2`).
/// - All five per-bot overrides fix medipack `hp < 25` bonus (`+200.0`) and health
///   `25 <= hp < 50` slope (`(hp - 50.0) * 4.0 + 100.0`).
pub fn fighting_evas_item_score_delta_for_persona(
    persona: BotItemPersona,
    item_id: u32,
    bot_hp: f32,
    has_usable_weapon: bool,
    item_dist: f32,
    enemy_dist: f32,
    dot_to_enemy: f32,
    fp: f32,
) -> f32 {
    let mut score = -100.0;
    if enemy_dist <= item_dist * 0.7 {
        score -= dot_to_enemy * 100.0;
        if !matches!(persona, BotItemPersona::Generic | BotItemPersona::Mario)
            && item_dist < 90_000.0
        {
            score += (fp + 1.0) * (300.0 - item_dist * 0.003_333_333_4) * 0.5;
        }
    }
    match item_id {
        0 => {
            score += 100.0;
            if bot_hp < 50.0 {
                score += 50.0;
            }
            if bot_hp < 25.0 {
                score += if persona == BotItemPersona::Generic { 10.0 } else { 200.0 };
            }
        }
        1..=4 => {
            if bot_hp < 25.0 {
                score += 200.0;
            } else if bot_hp < 50.0 {
                score += if persona == BotItemPersona::Generic {
                    100.0
                } else {
                    (bot_hp - 50.0) * 4.0 + 100.0
                };
            }
        }
        0x0e..=0x12 | 0x14 | 0x16 | 0x19 if !has_usable_weapon => {
            score += 250.0;
        }
        _ => {}
    }
    score
}

/// Exact OG `AICallback_R_FightingPros` (`0x100c3830`) and per-bot overrides
/// (`Baster` `0x1007a900`, `Mario` `0x10080dc0`, `Lr300` `0x10087500`,
/// `Ron` `0x1008cb30`, `Gregor` `0x10092550`) item pickup scoring modifier during pursuit.
pub fn fighting_pros_item_score_delta_for_persona(
    persona: BotItemPersona,
    item_score: f32,
    my_hp: f32,
    my_armor: i32,
    enemy_hp: f32,
    enemy_visible_within_window: bool,
    item_dist: f32,
    enemy_dist: f32,
    dot_to_enemy: f32,
    fp: f32,
) -> f32 {
    let mut score = -1000.0;
    if persona == BotItemPersona::Mario {
        if my_hp > 40.0 {
            score -= (my_armor as f32 + my_hp - 40.0) * 5.0;
        }
        if enemy_hp < 70.0 {
            score -= (100.0 - enemy_hp) * 12.0;
        }
        if enemy_visible_within_window {
            score -= 300.0;
        } else if enemy_dist <= item_dist * 1.7 {
            score += dot_to_enemy * item_score * 0.5;
        }
        return score;
    }
    if enemy_visible_within_window {
        score -= 300.0;
    } else if enemy_dist <= item_dist * 1.7 {
        score += dot_to_enemy * item_score;
    } else {
        return score;
    }
    if persona != BotItemPersona::Generic && item_dist < 40_000.0 {
        score += (fp + 1.0) * (200.0 - item_dist * 0.005) * 0.5;
    }
    score
}

/// Exact OG `R_*_FightingDuel` (`Baster` `0x1007abe0`, `Mario` `0x100810c0`,
/// `Lr300` `0x100877e0`, `Ron` `0x1008ce10`, `Gregor` `0x10092830`) item pickup scoring
/// modifier during duel strafing (prefers perpendicular flanking items).
pub fn fighting_duel_item_score_delta_for_persona(
    persona: BotItemPersona,
    enemy_visible_within_window: bool,
    item_dist: f32,
    enemy_dist: f32,
    dot_to_enemy: f32,
    fp: f32,
) -> f32 {
    let mut score = -500.0;
    if enemy_visible_within_window {
        score -= 200.0;
    } else if enemy_dist <= item_dist * 2.2 || item_dist <= 100.0 {
        score += (1.0 - dot_to_enemy * dot_to_enemy) * 200.0;
    } else {
        return score;
    }
    if !matches!(persona, BotItemPersona::Generic | BotItemPersona::Mario)
        && item_dist < 250_000.0
    {
        score += (fp + 1.0) * (500.0 - item_dist * 0.002) * 0.4;
    }
    score
}

/// Exact OG `R_*_Fighting` (`Baster` `0x10079850`, `Mario` `0x1007fd30`,
/// `Lr300` `0x100866c0`, `Ron` `0x1008bc90`, `Gregor` `0x10091900`) item pickup scoring
/// modifier when an enemy is active (`iVar5 == 6`).
#[allow(clippy::too_many_arguments)]
pub fn fighting_item_score_delta_for_persona(
    persona: BotItemPersona,
    item_id: u32,
    current_enemy_hp: f32,
    active_weapon_slot: usize,
    owned_weapons: &[bool; 9],
    has_usable_weapon: bool,
    ammo: &[i32; 9],
) -> f32 {
    if persona == BotItemPersona::Generic {
        return 0.0;
    }
    let mut score = -(80.0 - current_enemy_hp) * 8.0;
    if persona == BotItemPersona::Mario && current_enemy_hp > 70.0 && item_id == 0x16 {
        if !has_usable_weapon {
            score += 200.0;
        }
        if !owned_weapons[5] {
            score += 350.0;
        }
    }
    let has_any_owned = (1..=8).any(|i| owned_weapons[i]);
    let total_ammo_score = i32::from(owned_weapons[3]) * ammo[3] * 7
        + i32::from(owned_weapons[4]) * ammo[4] * 8
        + i32::from(owned_weapons[5]) * ammo[5] * 10
        + i32::from(owned_weapons[6]) * ammo[6]
        + i32::from(owned_weapons[1]) * ammo[1]
        + i32::from(owned_weapons[2]) * ammo[2];
    match item_id {
        5 if active_weapon_slot == 1 => {
            if ammo[1] < 80 {
                score += (80 - ammo[1]) as f32;
            }
            if !has_usable_weapon && persona == BotItemPersona::Baster {
                score += 180.0;
            } else if !has_usable_weapon && persona == BotItemPersona::Mario {
                score += 100.0;
            }
        }
        6 if active_weapon_slot == 2 => {
            if ammo[2] < 10 {
                score += ((10 - ammo[2]) * 4) as f32;
            }
            if !has_usable_weapon && matches!(persona, BotItemPersona::Baster | BotItemPersona::Mario) {
                score += 100.0;
            }
        }
        7 if active_weapon_slot == 5 => {
            if ammo[5] < 17 {
                score += ((17 - ammo[5]) * 10) as f32;
            }
            if !has_usable_weapon && persona == BotItemPersona::Baster {
                score += 380.0;
            } else if !has_usable_weapon && persona == BotItemPersona::Mario {
                score += 100.0;
            }
        }
        8 if active_weapon_slot == 3 => {
            if ammo[3] < 7 {
                score += ((7 - ammo[3]) * 10) as f32;
            }
            if !has_usable_weapon && persona == BotItemPersona::Baster {
                score += 480.0;
            } else if !has_usable_weapon && persona == BotItemPersona::Mario {
                score += 100.0;
            }
        }
        9 if active_weapon_slot == 6 => {
            if ammo[6] < 120 {
                score += ((120 - ammo[6]) * 2) as f32;
            }
            if !has_usable_weapon && persona == BotItemPersona::Baster {
                score += 180.0;
            } else if !has_usable_weapon && persona == BotItemPersona::Mario {
                score += 100.0;
            }
        }
        10 if active_weapon_slot == 4 => {
            if ammo[4] < 5 {
                score += ((5 - ammo[4]) * 10) as f32;
            }
            if !has_usable_weapon && persona == BotItemPersona::Baster {
                score += 180.0;
            } else if !has_usable_weapon && persona == BotItemPersona::Mario {
                score += 100.0;
            }
        }
        0x0b if active_weapon_slot == 7 => {
            let cap = if persona == BotItemPersona::Ron { 100 } else { 50 };
            let mul = if persona == BotItemPersona::Ron { 7 } else { 10 };
            if ammo[7] < cap {
                score += ((cap - ammo[7]) * mul) as f32;
            }
            if !has_usable_weapon && persona == BotItemPersona::Baster {
                score += 480.0;
            } else if !has_usable_weapon && persona == BotItemPersona::Mario {
                score += 100.0;
            }
        }
        0x0e | 0x0f | 0x10 | 0x11 | 0x12 | 0x14 | 0x16 | 0x19 => {
            if persona == BotItemPersona::Baster && item_id == 0x10 {
                return score;
            }
            let unarmed = if persona == BotItemPersona::Gregor {
                !has_any_owned
            } else {
                !has_usable_weapon
            };
            if unarmed {
                score += match persona {
                    BotItemPersona::Baster => 850.0,
                    BotItemPersona::Mario | BotItemPersona::Lr300 => 1250.0,
                    BotItemPersona::Ron => 1500.0,
                    BotItemPersona::Gregor => 250.0,
                    BotItemPersona::Generic => 0.0,
                };
            } else if (total_ammo_score as f32) < 120.0 {
                score += 120.0 - total_ammo_score as f32;
            }
        }
        _ => {}
    }
    score
}

/// Exact OG `AICallback_DOM_R_PointsDefender` (`0x1009b8d0`) item pickup scoring modifier.
pub fn dom_points_defender_item_score_delta(dist_to_defended_point: f32) -> f32 {
    if dist_to_defended_point < 400.0 {
        200.0
    } else {
        -(dist_to_defended_point.min(1000.0) - 400.0) * 14.0
    }
}

/// Exact OG `AICallback_R_Fighting_Control` (`0x100c3170`) enemy target scoring modifier.
pub fn fighting_control_enemy_score_delta(
    targeting_me: bool,
    my_hp: f32,
    enemy_hp: f32,
    enemy_dz: f32,
    dist: f32,
    is_human_target: bool,
) -> f32 {
    let mut score = 0.0;
    if targeting_me {
        score += 150.0;
    }
    score += (my_hp - enemy_hp) * 4.0;
    if enemy_dz > 100.0 {
        score -= 150.0;
    } else if enemy_dz < -100.0 {
        score += 150.0;
    }
    score += (1000.0 - dist.min(1000.0)) * 0.25;
    if is_human_target {
        score += 400.0;
    }
    score
}

/// Exact OG `AICallback_DOM_R_OWNER_DEFENDER` (`0x1009bee0`) enemy target scoring modifier.
///
/// Exact OG `AICallback_DOM_FREE_WALKER_Think` (`0x100995b0`) score for a candidate
/// unowned/enemy `team_cpoint` (`DOM_S_Check_Point`) competing against `OB_FindItem` (`S_TakeItem`)
/// when `DOM_OB_Check_Point` is not yet active (`DOM_R_CHECK_POINT` `0x1009be30` suppresses
/// category-6 actions by `-36000.0` only while `DOM_OB_Check_Point` is active).
pub fn dom_free_walker_point_score(
    own_owned: usize,
    unowned_count: usize,
    is_neutral: bool,
    dist3: f32,
    hops_if_visible: Option<u8>,
    is_recent: bool,
    hurt_damage: i32,
) -> f32 {
    let mut score = if own_owned < unowned_count { 1500.0 } else { 500.0 };
    if is_neutral {
        score += 300.0;
    }
    if dist3 <= 1024.0 {
        score += dist3 * 2.0;
    }
    if dist3 <= 512.0 {
        score += 1200.0;
    }
    if dist3 <= 260.0 {
        score += 5800.0;
    }
    if !is_recent {
        if let Some(hops) = hops_if_visible {
            score += (64i32 - i32::from(hops)).max(0) as f32 * 180.0;
        }
    }
    if is_recent {
        score -= 1000.0;
    }
    if hurt_damage > 1 {
        score -= hurt_damage as f32 * 800.0;
    }
    score
}

/// Category 1 (enemy): `+200` if targeting any teammate, `+800` if targeting the escorted
/// owner else `-300`; optional combat subtype adjustments (`2 => +200` owner, `3 => +300` owner,
/// `4 => -300`).
pub fn dom_owner_defender_enemy_score_delta(
    targeting_teammate: bool,
    targeting_owner: bool,
    subtype: u8,
) -> f32 {
    let mut score = if targeting_teammate { 200.0 } else { 0.0 };
    score += if targeting_owner { 800.0 } else { -300.0 };
    match subtype {
        2 if targeting_owner => score += 200.0,
        3 if targeting_owner => score += 300.0,
        4 => score -= 300.0,
        _ => {}
    }
    score
}

/// Exact OG `AICallback_DOM_R_OWNER_DEFENDER` (`0x1009bee0`) item pickup penalty.
pub const DOM_OWNER_DEFENDER_ITEM_PENALTY: f32 = -900.0;

/// Exact OG `AICallback_OriginControl_event_entry` (`0x100bada0`) horizontal separation nudge.
///
/// When airborne (`!on_ground`), adds `dir * 60.0` to `velocity.xy` and damps all velocity
/// components by `0.75`. When standing on `other` (`standing_on_other && unstuck_active`),
/// uses scale `160.0` and damps by `0.75`.
pub fn origin_control_separation_velocity(
    bot_origin: [f32; 3],
    other_center: [f32; 3],
    velocity: [f32; 3],
    on_ground: bool,
    standing_on_other: bool,
    unstuck_active: bool,
) -> Option<[f32; 3]> {
    let scale = if !on_ground {
        60.0
    } else if standing_on_other && unstuck_active {
        160.0
    } else {
        return None;
    };
    let dx = other_center[0] - bot_origin[0];
    let dy = other_center[1] - bot_origin[1];
    let len_sq = dx * dx + dy * dy;
    let (nx, ny) = if len_sq > 1e-6 {
        let inv = len_sq.sqrt().recip();
        (dx * inv, dy * inv)
    } else {
        (0.0, 0.0)
    };
    Some([
        (velocity[0] + nx * scale) * 0.75,
        (velocity[1] + ny * scale) * 0.75,
        velocity[2] * 0.75,
    ])
}

/// Exact OG `AICallback_SlimPolish_Check` (`0x100c0710`) `trigger_hurt` waypoint detour.
///
/// Inspects up to 5 upcoming waypoints starting at `cursor + 1`. When a waypoint maps to a
/// `has_trigger_hurt` refpoint, finds the next distinct waypoint `after_rp` and searches
/// `prev_rp.neighbors` for a non-`trigger_hurt` bridge node that is also linked to `after_rp`.
/// If found, splices out the hurt waypoint(s) and inserts the bridge node's origin.
/// Returns `true` if a detour was applied.
pub fn slim_polish_trigger_hurt_detour(
    graph: &[PatrolPoint],
    path: &mut Vec<[f32; 3]>,
    cursor: usize,
) -> bool {
    if graph.is_empty() || path.len() < 3 || cursor + 1 >= path.len() {
        return false;
    }
    let nearest_rp = |pos: [f32; 3]| -> Option<usize> {
        graph
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let da = (a.origin[0] - pos[0]).powi(2)
                    + (a.origin[1] - pos[1]).powi(2)
                    + (a.origin[2] - pos[2]).powi(2);
                let db = (b.origin[0] - pos[0]).powi(2)
                    + (b.origin[1] - pos[1]).powi(2)
                    + (b.origin[2] - pos[2]).powi(2);
                da.total_cmp(&db)
            })
            .map(|(i, _)| i)
    };

    let limit = (cursor + 5).min(path.len());
    for i in (cursor + 1)..limit {
        let Some(curr_rp) = nearest_rp(path[i]) else {
            continue;
        };
        if !graph[curr_rp].has_trigger_hurt {
            continue;
        }
        let Some(prev_rp) = nearest_rp(path[i - 1]) else {
            continue;
        };
        let mut after_idx = i + 1;
        let mut after_rp = None;
        while after_idx < path.len() {
            if let Some(rp) = nearest_rp(path[after_idx])
                && rp != curr_rp
            {
                after_rp = Some(rp);
                break;
            }
            after_idx += 1;
        }
        let Some(after_rp) = after_rp else {
            continue;
        };
        if let Some(&bridge_rp) = graph[prev_rp].neighbors.iter().find(|&&nbr| {
            !graph[nbr].has_trigger_hurt && graph[after_rp].neighbors.contains(&nbr)
        }) {
            path.drain(i..after_idx);
            path.insert(i, graph[bridge_rp].origin);
            return true;
        }
    }
    false
}

/// Evaluates `AICallback_CTF_R_BaseDefender` (`0x10096c60`) for `sent_type == 1` combat operations.
pub fn ctf_base_defender_enemy_score_delta(
    sent_subtype: i32,
    dist_enemy_to_own_flag: f32,
    dist_bot_to_own_flag: f32,
    same_cluster: bool,
    adj_cluster: bool,
    enemy_carries_own_flag: bool,
    bot_has_armor: bool,
) -> f32 {
    let mut delta = 0.0f32;
    if dist_enemy_to_own_flag < 1000.0 {
        delta += dist_enemy_to_own_flag * 0.35;
    }
    if same_cluster {
        delta += 200.0;
    } else if adj_cluster {
        delta += 150.0;
    }
    if enemy_carries_own_flag {
        delta += 1000.0;
    }
    match sent_subtype {
        1 => {
            if !bot_has_armor {
                delta -= 100.0;
            }
        }
        2 => {
            if dist_enemy_to_own_flag > 700.0 {
                let d = (dist_enemy_to_own_flag - 700.0) * 0.5;
                delta += if d > 300.0 { 300.0 - d } else { d };
            }
        }
        3 => {
            if dist_enemy_to_own_flag < 1000.0 {
                delta += dist_enemy_to_own_flag * 0.2;
            }
        }
        4 => {
            if dist_bot_to_own_flag > 600.0 {
                delta += ((dist_bot_to_own_flag - 600.0) * 0.5).min(700.0);
            }
        }
        _ => {}
    }
    delta
}

/// Evaluates `AICallback_CTF_R_CarrierDefender` (`0x10097280`) for `sent_type == 1` operations.
///
/// Rewards escorting teammates (`+200`), opposing-flag carriers (`+200`), and the assigned
/// friendly flag carrier (`+600` matching, `-300` otherwise), with subtype bonuses (`+200` for
/// subtype 2 when non-matching, `+200` for subtype 3 when matching).
pub fn ctf_carrier_defender_enemy_score_delta(
    sent_subtype: i32,
    is_teammate: bool,
    carrying_enemy_flag: bool,
    matches_assigned_carrier: bool,
) -> f32 {
    let mut delta = 0.0;
    if is_teammate {
        delta += 200.0;
    }
    if carrying_enemy_flag {
        delta += 200.0;
    }
    if matches_assigned_carrier {
        delta += 600.0;
    } else {
        delta -= 300.0;
    }
    if sent_subtype == 2 && !matches_assigned_carrier {
        delta += 200.0;
    } else if sent_subtype == 3 && matches_assigned_carrier {
        delta += 200.0;
    }
    delta
}

/// Evaluates `AICallback_DOM_R_OtherAttacker` (`0x1009c080`).
///
/// Boosts the assigned enemy (`+500` vs `-150` for subtype 1), subtypes 2 (`+200`) and 3
/// (`+300`), and penalizes subtype 4 (`-300`), `sent_type == 2` (`-300`), and `sent_type == 6`
/// (`-500`).
pub fn dom_other_attacker_score_delta(
    sent_type: i32,
    sent_subtype: i32,
    is_assigned_enemy: bool,
) -> f32 {
    match sent_type {
        1 => match sent_subtype {
            1 => {
                if is_assigned_enemy {
                    500.0
                } else {
                    -150.0
                }
            }
            2 => 200.0,
            3 => 300.0,
            4 => -300.0,
            _ => 0.0,
        },
        2 => -300.0,
        6 => -500.0,
        _ => 0.0,
    }
}

/// Evaluates `AICallback_R_Landing` (`0x100c3370`).
///
/// Penalizes enemy objectives subtype 1 (`-100`), subtypes 2..=4 (`-13000`), and non-enemy
/// sentence types 2..=6 (`-16000`).
pub fn r_landing_score_delta(sent_type: i32, sent_subtype: i32) -> f32 {
    match sent_type {
        1 => match sent_subtype {
            1 => -100.0,
            2..=4 => -13000.0,
            _ => 0.0,
        },
        2..=6 => -16000.0,
        _ => 0.0,
    }
}

/// Evaluates `AICallback_ASS_R_Carrier` (`0x1009ef50`).
///
/// Penalizes enemy objectives (`-50` for subtype 1, `-700` for subtypes 2..=4), adjusts
/// `sent_type == 2` by `-200 + flag_count * 200`, and boosts `sent_type == 6` by
/// `flag_count * 400`.
pub fn ass_carrier_score_delta(sent_type: i32, sent_subtype: i32, flag_count: i32) -> f32 {
    match sent_type {
        1 => match sent_subtype {
            1 => -50.0,
            2..=4 => -700.0,
            _ => 0.0,
        },
        2 => -200.0 + (flag_count.saturating_mul(200)) as f32,
        6 => (flag_count.saturating_mul(400)) as f32,
        _ => 0.0,
    }
}

/// Evaluates `AICallback_ASS_R_CarrierDefender` (`0x1009f6d0`) for `sent_type == 1` operations.
///
/// Uses the same scoring formula as `AICallback_CTF_R_CarrierDefender` (`0x10097280`), with
/// Assault's team powerup slots (`TEAM_RED => 2`, `TEAM_BLUE => 3`).
pub fn ass_carrier_defender_enemy_score_delta(
    sent_subtype: i32,
    is_teammate: bool,
    carrying_enemy_flag: bool,
    matches_assigned_carrier: bool,
) -> f32 {
    ctf_carrier_defender_enemy_score_delta(
        sent_subtype,
        is_teammate,
        carrying_enemy_flag,
        matches_assigned_carrier,
    )
}

/// Evaluates `AICallback_ASS_R_FlagReturn` (`0x1009f860`).
///
/// Covers `sent_type == 1` (enemy flag carrier/target), `sent_type == 2` (walk/navigation),
/// and `sent_type == 6` (item/dropped flag pickup) branches.
#[allow(clippy::too_many_arguments)]
pub fn ass_flag_return_score_delta(
    sent_type: i32,
    sent_subtype: i32,
    overlay_mode_active: bool,
    is_main_objective: bool,
    is_fighting_pros: bool,
    nav_stuck: bool,
    carrying_target_flag: bool,
    matches_assigned_enemy: bool,
    is_own_dropped_flag: bool,
    is_enemy_flag_on_stand: bool,
) -> f32 {
    let mut delta = 0.0;
    match sent_type {
        1 => {
            if carrying_target_flag && sent_subtype == 3 {
                delta += 4800.0;
            } else {
                delta -= 1100.0;
            }
            if is_fighting_pros && matches_assigned_enemy {
                delta += if nav_stuck { 400.0 } else { -4000.0 };
            }
            if !nav_stuck {
                delta += if matches_assigned_enemy { 800.0 } else { -800.0 };
            }
        }
        2 => {
            if overlay_mode_active {
                delta -= 3100.0;
            }
            if is_main_objective {
                delta -= if nav_stuck { 300.0 } else { 1100.0 };
            }
            if is_fighting_pros {
                delta -= if nav_stuck { 400.0 } else { 1400.0 };
            }
        }
        6 => {
            if overlay_mode_active {
                if is_enemy_flag_on_stand {
                    delta -= 3100.0;
                } else if matches_assigned_enemy {
                    if is_fighting_pros && !nav_stuck {
                        delta -= 5400.0;
                    } else if is_own_dropped_flag {
                        delta += 15400.0;
                    } else {
                        delta -= 14000.0;
                    }
                }
            }
        }
        _ => {}
    }
    delta
}

#[cfg(test)]
mod tests {
    #[test]
    fn ctf_carrier_defender_dom_other_attacker_and_r_landing_match_og() {
        // AICallback_CTF_R_BaseDefender (0x10096c60) combat branches
        assert!(
            (super::ctf_base_defender_enemy_score_delta(1, 500.0, 200.0, true, false, false, false)
                - (500.0 * 0.35 + 200.0 - 100.0))
                .abs()
                < 1e-4
        );
        assert!(
            (super::ctf_base_defender_enemy_score_delta(1, 1200.0, 200.0, false, true, true, true)
                - (150.0 + 1000.0))
                .abs()
                < 1e-4
        );
        assert!(
            (super::ctf_base_defender_enemy_score_delta(2, 900.0, 200.0, false, false, false, true)
                - (900.0 * 0.35 + 100.0))
                .abs()
                < 1e-4
        );
        assert!(
            (super::ctf_base_defender_enemy_score_delta(2, 1500.0, 200.0, false, false, false, true)
                - (-100.0))
                .abs()
                < 1e-4
        );
        assert!(
            (super::ctf_base_defender_enemy_score_delta(3, 500.0, 200.0, false, false, false, true)
                - (500.0 * 0.35 + 500.0 * 0.2))
                .abs()
                < 1e-4
        );
        assert!(
            (super::ctf_base_defender_enemy_score_delta(4, 1200.0, 1200.0, false, false, false, true)
                - 300.0)
                .abs()
                < 1e-4
        );
        assert!(
            (super::ctf_base_defender_enemy_score_delta(4, 1200.0, 3000.0, false, false, false, true)
                - 700.0)
                .abs()
                < 1e-4
        );

        // AICallback_CTF_R_CarrierDefender (0x10097280)
        assert_eq!(super::ctf_carrier_defender_enemy_score_delta(1, true, true, true), 1000.0);
        assert_eq!(super::ctf_carrier_defender_enemy_score_delta(3, true, false, true), 1000.0);
        assert_eq!(super::ctf_carrier_defender_enemy_score_delta(2, true, false, false), 100.0);
        assert_eq!(super::ctf_carrier_defender_enemy_score_delta(1, false, false, false), -300.0);

        // AICallback_DOM_R_OtherAttacker (0x1009c080)
        assert_eq!(super::dom_other_attacker_score_delta(1, 1, true), 500.0);
        assert_eq!(super::dom_other_attacker_score_delta(1, 1, false), -150.0);
        assert_eq!(super::dom_other_attacker_score_delta(1, 2, false), 200.0);
        assert_eq!(super::dom_other_attacker_score_delta(1, 3, false), 300.0);
        assert_eq!(super::dom_other_attacker_score_delta(1, 4, false), -300.0);
        assert_eq!(super::dom_other_attacker_score_delta(2, 0, false), -300.0);
        assert_eq!(super::dom_other_attacker_score_delta(6, 0, false), -500.0);
        assert_eq!(super::dom_other_attacker_score_delta(3, 0, false), 0.0);

        // AICallback_R_Landing (0x100c3370)
        assert_eq!(super::r_landing_score_delta(1, 1), -100.0);
        assert_eq!(super::r_landing_score_delta(1, 2), -13000.0);
        assert_eq!(super::r_landing_score_delta(1, 4), -13000.0);
        assert_eq!(super::r_landing_score_delta(1, 5), 0.0);
        assert_eq!(super::r_landing_score_delta(2, 0), -16000.0);
        assert_eq!(super::r_landing_score_delta(6, 0), -16000.0);
        assert_eq!(super::r_landing_score_delta(7, 0), 0.0);

        // AICallback_ASS_R_Carrier (0x1009ef50) & ASS_R_CarrierDefender (0x1009f6d0)
        assert_eq!(super::ass_carrier_score_delta(1, 1, 2), -50.0);
        assert_eq!(super::ass_carrier_score_delta(1, 3, 2), -700.0);
        assert_eq!(super::ass_carrier_score_delta(2, 0, 3), 400.0);
        assert_eq!(super::ass_carrier_score_delta(6, 0, 2), 800.0);
        assert_eq!(super::ass_carrier_score_delta(4, 0, 2), 0.0);
        assert_eq!(super::ass_carrier_defender_enemy_score_delta(3, true, true, true), 1200.0);

        // AICallback_ASS_R_FlagReturn (0x1009f860)
        assert_eq!(
            super::ass_flag_return_score_delta(1, 3, false, false, false, false, true, true, false, false),
            5600.0
        );
        assert_eq!(
            super::ass_flag_return_score_delta(2, 0, true, true, true, false, false, false, false, false),
            -5600.0
        );
        assert_eq!(
            super::ass_flag_return_score_delta(6, 0, true, false, false, false, false, true, true, false),
            15400.0
        );
        assert_eq!(
            super::ass_flag_return_score_delta(6, 0, true, false, true, false, false, true, false, false),
            -5400.0
        );
    }

    #[test]
    fn mining_mover_frames_keep_floor_links_separate() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let path = std::path::Path::new(&dir).join("BotMaps/mining_rmp.map");
        let graph = super::patrol_graph(&std::fs::read(path).unwrap()).unwrap();
        let mover = graph.iter().find(|p| p.source_id == 510).unwrap();
        assert_eq!(mover.ground_class.as_deref(), Some(b"func_door".as_slice()));
        assert_eq!(mover.ground_num, Some(9));
        assert_eq!(mover.ground_target_name.as_deref(), Some(b"l4".as_slice()));
        assert_eq!(mover.moving_ground_frames.len(), 4);
        assert_eq!(mover.moving_ground_frames[0].target_ids, [293, 369, 372]);
        assert_eq!(mover.moving_ground_frames[2].values[5], 176.0);
        assert_eq!(mover.moving_ground_frames[2].target_ids, [366, 367, 371]);
        let approach = graph.iter().find(|p| p.source_id == 47).unwrap();
        assert_eq!(approach.moving_ground_links, [super::MovingGroundLink {
            target_id: 512,
            frame_index: 2,
        }]);
    }
    use super::*;

    #[test]
    fn preserves_records_and_bytes() {
        let entities = parse(b"// comment\n{ \"classname\" \"AI_Ideal_Rule\" \"name\" \"a//b\" \"NAME\" \"\xff\" }").unwrap();
        assert_eq!(entities[0].get(b"CLASSNAME"), Some(&b"AI_Ideal_Rule"[..]));
        assert_eq!(entities[0].get(b"name"), Some(&b"\xff"[..]));
        assert_eq!(entities[0].fields.len(), 3);
    }

    #[test]
    fn base_org_ctrl_and_fighting_evas_and_dom_points_defender_match_og() {
        // `AICallback_R_BaseOrgCtrl` (`0x100c2e60`)
        assert!((base_org_ctrl_item_score_delta(100.0, false, false, false, true) - 97.0).abs() < 1e-3);
        assert!((base_org_ctrl_item_score_delta(100.0, true, false, false, true) - (-303.0)).abs() < 1e-3);
        let brk = base_org_ctrl_item_score_delta(300.0, false, true, false, false);
        assert!((brk - (91.0 - 100.0 - 300.0 - 50.0 - 2000.0)).abs() < 1e-3);

        // `AICallback_R_FightingEvas` (`0x100c3430`)
        assert!((fighting_evas_item_score_delta(0, 20.0, true, 500.0, 200.0, 1.0) - (-40.0)).abs() < 1e-3);
        assert!((fighting_evas_item_score_delta(2, 20.0, true, 500.0, 450.0, 1.0) - 100.0).abs() < 1e-3);
        assert!((fighting_evas_item_score_delta(0x11, 100.0, false, 500.0, 450.0, 1.0) - 150.0).abs() < 1e-3);

        // `AICallback_DOM_R_PointsDefender` (`0x1009b8d0`)
        assert_eq!(dom_points_defender_item_score_delta(250.0), 200.0);
        assert!((dom_points_defender_item_score_delta(600.0) - (-2800.0)).abs() < 1e-3);
        assert!((dom_points_defender_item_score_delta(1500.0) - (-8400.0)).abs() < 1e-3);

        // `AICallback_R_Fighting_Control` (`0x100c3170`)
        // targeting_me (+150), (100-50)*4 (+200), dz=-120 (+150), dist=200 (+200), human (+400) = 1100
        assert!((fighting_control_enemy_score_delta(true, 100.0, 50.0, -120.0, 200.0, true) - 1100.0).abs() < 1e-3);
        // not targeting, (40-80)*4 (-160), dz=120 (-150), dist=1500 (+0), bot (+0) = -310
        assert!((fighting_control_enemy_score_delta(false, 40.0, 80.0, 120.0, 1500.0, false) - (-310.0)).abs() < 1e-3);
    }

    #[test]
    fn slim_polish_detours_around_trigger_hurt_via_common_neighbor() {
        let mk = |origin, neighbors: Vec<usize>, has_trigger_hurt| PatrolPoint {
            origin,
            neighbors,
            radius: 0.0,
            has_trigger_hurt,
            has_breakaway: false,
            has_teleport: false,
            has_jumppad: false,
            has_door_trigger: false,
            has_water: false,
            poi_type: 0,
            ladder_dir: None,
            ..Default::default()
        };
        let graph = vec![
            mk([0.0, 0.0, 0.0], vec![1, 3], false),     // 0: prev
            mk([100.0, 0.0, 0.0], vec![0, 2], true),    // 1: trigger_hurt
            mk([200.0, 0.0, 0.0], vec![1, 3], false),   // 2: after
            mk([100.0, 100.0, 0.0], vec![0, 2], false), // 3: safe bridge
        ];
        let mut path = vec![graph[0].origin, graph[1].origin, graph[2].origin];
        assert!(slim_polish_trigger_hurt_detour(&graph, &mut path, 0));
        assert_eq!(path, vec![graph[0].origin, graph[3].origin, graph[2].origin]);
        // Second call finds no hurt waypoint remaining.
        assert!(!slim_polish_trigger_hurt_detour(&graph, &mut path, 0));
    }

    #[test]
    fn origin_control_separation_velocity_matches_og() {
        // Airborne: scale 60, damp 0.75.
        let v = origin_control_separation_velocity(
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [40.0, 0.0, 20.0],
            false,
            false,
            false,
        )
        .unwrap();
        assert!((v[0] - 75.0).abs() < 1e-3);
        assert!((v[1] - 0.0).abs() < 1e-3);
        assert!((v[2] - 15.0).abs() < 1e-3);

        // On ground and not standing on other: no change.
        assert!(origin_control_separation_velocity(
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            true,
            false,
            true,
        )
        .is_none());

        // Standing on other with unstuck active: scale 160, damp 0.75.
        let v2 = origin_control_separation_velocity(
            [0.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
            [0.0, 0.0, 0.0],
            true,
            true,
            true,
        )
        .unwrap();
        assert!((v2[1] - 120.0).abs() < 1e-3);
    }

    #[test]
    fn dom_owner_defender_enemy_score_delta_matches_og() {
        assert_eq!(dom_owner_defender_enemy_score_delta(true, true, 0), 1000.0);
        assert_eq!(dom_owner_defender_enemy_score_delta(true, true, 3), 1300.0);
        assert_eq!(dom_owner_defender_enemy_score_delta(false, false, 0), -300.0);
        assert_eq!(dom_owner_defender_enemy_score_delta(true, false, 4), -400.0);
        assert_eq!(DOM_OWNER_DEFENDER_ITEM_PENALTY, -900.0);
    }

    #[test]
    fn rejects_incomplete_records() {
        for input in [&b"{"[..], &b"{ \"key\" }"[..], &b"{ \"key\" \"value"[..], &b"garbage"[..]] {
            assert!(parse(input).is_err());
        }
    }

    #[test]
    fn clearing_mover_frames_preserves_shared_static_edges() {
        let data = br#"
            { "classname" "refpoint" "num" "1" "origin" "0 0 0"
              "nofneis" "1" "referenceneis" "2"
              "nmgmframes" "1" "mgmframe0" "0 0 0 0 0 0 0 2 2 3" }
            { "classname" "refpoint" "num" "2" "origin" "1 0 0" "nofneis" "0" }
            { "classname" "refpoint" "num" "3" "origin" "2 0 0" "nofneis" "0" }
        "#;
        assert_eq!(super::patrol_graph(data).unwrap()[0].neighbors, [1, 2]);
        let cleared = super::patrol_graph_with_frames(data, false).unwrap();
        assert_eq!(cleared[0].neighbors, [1]);
        assert!(cleared[0].moving_ground_frames.is_empty());
    }

    #[test]
    fn patrol_graph_resolves_ids_and_rejects_broken_links() {
        let data = b"{ \"classname\" \"refpoint\" \"num\" \"9\" \"origin\" \"1 2 3\" \"nofneis\" \"1\" \"referenceneis\" \"2 999\" }\
                     { \"classname\" \"REFPOINT\" \"num\" \"2\" \"origin\" \"4 5 6\" \"nofneis\" \"1\" \"referenceneis\" \"9\" }";
        let graph = patrol_graph(data).unwrap();
        assert_eq!(graph[0].neighbors, [1]);
        assert_eq!(graph[1].neighbors, [0]);
        assert!(patrol_graph(b"{ \"classname\" \"refpoint\" \"num\" \"1\" \"origin\" \"0 0 0\" \"nofneis\" \"1\" \"referenceneis\" \"8\" }").is_none());
        assert!(patrol_graph(b"{ \"classname\" \"refpoint\" \"num\" \"1\" \"origin\" \"0 0 0\" \"nofneis\" \"1\" }").is_none());
        let links = format!("{} 999", "1 ".repeat(30));
        let input = format!("{{ \"classname\" \"refpoint\" \"num\" \"1\" \"origin\" \"0 0 0\" \"nofneis\" \"31\" \"referenceneis\" \"{links}\" }}");
        assert_eq!(patrol_graph(input.as_bytes()).unwrap()[0].neighbors.len(), 30);
    }

    #[test]
    fn reads_enter_patrol_graph_when_assets_are_available() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let bytes = std::fs::read(std::path::Path::new(&dir).join("BotMaps/enter_rmp.map")).unwrap();
        let graph = patrol_graph(&bytes).unwrap();
        assert_eq!(graph.len(), 551);
        assert_eq!(graph[0].neighbors, [1, 13, 14]);
        let af_bytes = std::fs::read(std::path::Path::new(&dir).join("BotMaps/af_rmp.map")).unwrap();
        let af_graph = patrol_graph(&af_bytes).unwrap();
        assert!(af_graph.iter().any(|p| p.has_trigger_hurt), "af_rmp.map should tag trigger_hurt refpoints");
        assert!(af_graph.iter().any(|p| p.radius > 0.0), "af_rmp.map should parse refpoint radius");
        let af_clusters = refpoint_clusters(&af_bytes).unwrap();
        assert!(!af_clusters.is_empty(), "af_rmp.map should parse refpointcluster entries");
    }

    #[test]
    fn reads_shipped_patrol_graphs_when_assets_are_available() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let mut count = 0;
        for entry in std::fs::read_dir(std::path::Path::new(&dir).join("BotMaps")).unwrap() {
            let path = entry.unwrap().path();
            if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("map")) { continue; }
            let bytes = std::fs::read(&path).unwrap();
            assert!(patrol_graph(&bytes).is_some(), "invalid graph: {}", path.display());
            count += 1;
        }
        assert!(count > 0);
    }

    #[test]
    fn roster_fields_preserve_unknown_options() {
        let bot = BotRosterEntry::parse(b"Mario t=1 s=9 m=lr300 n=Instructor c=1").unwrap();
        assert_eq!(bot.logic, b"Mario");
        assert_eq!(bot.option(b"M"), Some(&b"lr300"[..]));
        assert_eq!(bot.option(b"n"), Some(&b"Instructor"[..]));
        assert!(BotRosterEntry::parse(b"Mario broken").is_none());
        let bot = BotRosterEntry::parse(b"Mario m=rock_ray n=Rock Ray c=2").unwrap();
        assert_eq!(bot.option(b"n"), Some(&b"Rock Ray"[..]));
        assert_eq!(bot.option(b"c"), Some(&b"2"[..]));
    }

    #[test]
    fn instruction_slots_are_registered_by_type_and_subtype() {
        let records = parse(b"{ \"classname\" \"AI_Ideal_Instruction\" \"eventtypes\" \"6 8\" \
            \"event0subtypes\" \"0 1\" \"event1subtypes\" \"3\" }").unwrap();
        assert_eq!(instruction_subscriptions(&records[0]).unwrap(), vec![
            InstructionSubscription { event_type: 6, subtypes: vec![0, 1] },
            InstructionSubscription { event_type: 8, subtypes: vec![3] },
        ]);
        let bad = parse(b"{ \"classname\" \"AI_Ideal_Instruction\" \"eventtypes\" \"1 2 3 4 5 6 7\" }").unwrap();
        assert!(instruction_subscriptions(&bad[0]).is_none());
    }

    #[test]
    fn event_router_delivers_only_exact_registered_pairs() {
        let records = parse(b"{ \"classname\" \"AI_Ideal_Instruction\" \"eventtypes\" \"6 8\" \
            \"event0subtypes\" \"0 1\" \"event1subtypes\" \"3\" } \
            { \"classname\" \"AI_Ideal_Instruction\" \"eventtypes\" \"6\" \"event0subtypes\" \"0\" } \
            { \"classname\" \"worldspawn\" }").unwrap();
        let router = InstructionEventRouter::from_entities(&records).unwrap();
        let mut hits = Vec::new();
        router.dispatch(6, 0, |i| hits.push(i));
        assert_eq!(hits, [0, 1]);
        hits.clear();
        router.dispatch(8, 0, |i| hits.push(i));
        assert!(hits.is_empty());
        router.dispatch(8, 3, |i| hits.push(i));
        assert_eq!(hits, [0]);
    }

    #[test]
    fn ai_attack_button_latches_press_and_release() {
        let mut state = 0x80;
        update_command_button(&mut state, true);
        assert_eq!(state, 0x83);
        assert_eq!(consume_attack_command(&mut state), 1);
        assert_eq!(state, 0x81);
        update_command_button(&mut state, true);
        assert_eq!(consume_attack_command(&mut state), 1);
        update_command_button(&mut state, false);
        assert_eq!(state, 0x84);
        assert_eq!(consume_attack_command(&mut state), 0);
        update_command_button(&mut state, true);
        assert_eq!(state, 0x87);
        assert_eq!(consume_attack_command(&mut state), 1);
        assert_eq!(state, 0x85);
    }

    #[test]
    fn shipped_respawn_subscription_can_be_dispatched_when_available() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let bytes = std::fs::read(std::path::Path::new(&dir).join("Scripts/mario.map")).unwrap();
        let entities = parse(&bytes).unwrap();
        let router = InstructionEventRouter::from_entities(&entities).unwrap();
        let mut hits = Vec::new();
        router.dispatch(6, 0, |i| hits.push(i));
        assert!(hits.iter().any(|&i| entities[i].get(b"name") == Some(&b"I_Respawn"[..])));
    }

    #[test]
    fn parses_shipped_logic_when_assets_are_available() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        for name in ["mario.map", "baster.map", "Gregor.map", "Lr300.map", "ron.map"] {
            let data = std::fs::read(std::path::Path::new(&dir).join("Scripts").join(name)).unwrap();
            let entities = parse(&data).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            assert!(entities.iter().any(|e| e.get(b"classname") == Some(&b"AI_Ideal_Instruction"[..])), "{name}");
            for entity in entities.iter().filter(|e| e.get(b"classname") == Some(&b"AI_Ideal_Instruction"[..])) {
                assert!(instruction_subscriptions(entity).is_some(), "{name}: {entity:?}");
            }
        }
        let load = |name: &str| {
            let data = std::fs::read(std::path::Path::new(&dir).join("Scripts").join(name)).unwrap();
            BotIdealProfile::from_entities(&parse(&data).unwrap())
        };
        assert_eq!(load("Gregor.map").enemy_critical_dist, 800.0);
        assert_eq!(load("Lr300.map").enemy_critical_dist, 256.0);
        assert_eq!(load("Lr300.map").base_skill_override, Some(9));
        assert_eq!(load("Lr300.map").enemy_predict_min_pause, 0.7);
        assert_eq!(load("mario.map").enemy_critical_dist, 1024.0);
        assert_eq!(load("mario.map").jump_forward_weight, 330.0);
        assert_eq!(load("mario.map").trace_jump_weights, [220.0, 70.0, 180.0, 80.0]);
        assert_eq!(load("mario.map").stop_jump_weight, 40.0);
        assert_eq!(load("mario.map").breakaway_factor, 2.0);
        assert_eq!(load("baster.map").jump_backward_weight, 350.0);
        assert_eq!(load("ron.map").enemy_critical_dist, 400.0);
        assert_eq!(load("baster.map").fighting_pros.forward_dot_factor, 200.0);
        assert_eq!(load("baster.map").fighting_pros.strafe_factor, 250.0);
    }

    #[test]
    fn fighting_pros_prefers_flanking_high_ground_and_avoids_hurt() {
        let mk = |origin, neighbors: Vec<usize>, has_trigger_hurt| PatrolPoint {
            origin,
            neighbors,
            radius: 32.0,
            has_trigger_hurt,
            has_breakaway: false,
            has_teleport: false,
            has_jumppad: false,
            has_door_trigger: false,
            has_water: false,
            poi_type: 0,
            ladder_dir: None,
            ..Default::default()
        };
        // Node 0 = bot start; 1 = in front of enemy (+X); 2 = behind enemy (-X); 3 = hurt behind enemy
        let enemy = [200.0, 0.0, 0.0];
        let enemy_fwd = [-1.0, 0.0, 0.0]; // Enemy faces toward bot (-X)
        let graph = vec![
            mk([0.0, 0.0, 0.0], vec![1, 2, 3], false),
            mk([100.0, 0.0, 0.0], vec![0], false), // In front of enemy (dot = +1)
            mk([300.0, 0.0, 64.0], vec![0], false), // Behind enemy + high ground (dot = -1)
            mk([300.0, 20.0, 64.0], vec![0], true), // Same spot but trigger_hurt (-450)
        ];
        let chosen = select_fighting_pros_waypoint(
            &graph,
            [0.0, 0.0, 0.0],
            false,
            enemy,
            enemy_fwd,
            &FightingProsParams::default(),
        );
        assert_eq!(chosen, Some([300.0, 0.0, 64.0]));
    }

    #[test]
    fn find_item_fp_factor_matches_og_find_item_think() {
        // On open maps like `af`, `nVisible_waypoint_count` saturates at 256 -> urge ~= 2.293.
        let fp_near = find_item_fp_factor(256, 276.0, 293.0, Some(6.0));
        assert!((fp_near - 3.03).abs() < 0.05, "expected ~3.03 (KC37.log 3.1), got {fp_near}");
        // Same-level unreachable item falls back to `urge * 0.7`.
        let fp_unreach = find_item_fp_factor(256, 276.0, 293.0, None);
        assert!((fp_unreach - 1.52).abs() < 0.05, "expected ~1.52, got {fp_unreach}");
        // High-ground bonus caps at +2.56; low-ground unreachable bonus caps at +3.072.
        let fp_high = find_item_fp_factor(256, 0.0, 1000.0, Some(6.0));
        assert!((fp_high - (fp_near + 2.56)).abs() < 1e-4);
        let fp_low = find_item_fp_factor(256, 1000.0, 0.0, None);
        assert!((fp_low - (fp_unreach + 3.072)).abs() < 1e-4);
    }

    #[test]
    fn ctf_take_item_score_delta_matches_og_rules() {
        let base = CtfItemScoreParams {
            role: CtfItemRole::Carrier,
            item_id: 18, // weapon_shotgun
            is_own_flag: false,
            is_enemy_flag: false,
            is_dropped_flag: false,
            own_flag_carried: false,
            bot_carries_enemy_flag: false,
            has_usable_weapon: false,
            dist_to_bot: 200.0,
            dist_to_own_flag: 300.0,
            base_defender_active: false,
            base_defender_is_main: false,
            same_cluster_as_own_flag: false,
            adj_cluster_as_own_flag: false,
        };
        // `CTF_R_Carrier`: unarmed weapon boost when own flag is safe.
        assert_eq!(ctf_take_item_score_delta(&base), 4000.0);
        // No +4000 once armed or when own flag is carried.
        assert_eq!(ctf_take_item_score_delta(&CtfItemScoreParams { has_usable_weapon: true, ..base }), 0.0);
        assert_eq!(ctf_take_item_score_delta(&CtfItemScoreParams { own_flag_carried: true, ..base }), 0.0);
        // `CTF_R_Main`: own flag at base is penalized -2000; dropped own flag + FlagReturn gets +14000 + proximity.
        assert_eq!(
            ctf_take_item_score_delta(&CtfItemScoreParams {
                is_own_flag: true,
                item_id: 34,
                ..base
            }),
            -2000.0
        );
        assert_eq!(
            ctf_take_item_score_delta(&CtfItemScoreParams {
                role: CtfItemRole::FlagReturn,
                is_own_flag: true,
                is_dropped_flag: true,
                dist_to_bot: 250.0,
                item_id: 34,
                ..base
            }),
            300.0 + 450.0 + 1450.0 + 14000.0
        );
        // `CTF_R_Main`: carrying enemy flag suppresses distracting pickups outside stand standoff.
        assert_eq!(
            ctf_take_item_score_delta(&CtfItemScoreParams {
                bot_carries_enemy_flag: true,
                own_flag_carried: false,
                ..base
            }),
            -32000.0
        );
        // `CTF_R_Carrier`: both flags carried near own stand boosts health x1.5 and armor x2.0.
        let both_carried = ctf_take_item_score_delta(&CtfItemScoreParams {
            role: CtfItemRole::Carrier,
            item_id: 2, // health
            bot_carries_enemy_flag: true,
            own_flag_carried: true,
            dist_to_own_flag: 500.0,
            ..base
        });
        assert_eq!(both_carried, -(500.0 - 400.0) * 2.0 + (900.0 - 500.0) * 10.0 * 1.5);
        // `CTF_R_BaseDefender`: +400 inside 400u, -(min(d,1200)-400)*12 outside.
        assert_eq!(
            ctf_take_item_score_delta(&CtfItemScoreParams {
                role: CtfItemRole::BaseDefender,
                base_defender_active: true,
                dist_to_own_flag: 300.0,
                same_cluster_as_own_flag: true,
                ..base
            }),
            600.0
        );
        assert_eq!(
            ctf_take_item_score_delta(&CtfItemScoreParams {
                role: CtfItemRole::BaseDefender,
                base_defender_active: true,
                dist_to_own_flag: 800.0,
                adj_cluster_as_own_flag: true,
                ..base
            }),
            -(800.0 - 400.0) * 12.0 + 150.0
        );
        // `base_defender_is_main = true` adds -1200.0 (`0x10096c60` lines 90-92).
        assert_eq!(
            ctf_take_item_score_delta(&CtfItemScoreParams {
                role: CtfItemRole::BaseDefender,
                base_defender_active: true,
                base_defender_is_main: true,
                dist_to_own_flag: 1200.0,
                ..base
            }),
            -10800.0
        );
        assert_eq!(
            ctf_take_item_score_delta(&CtfItemScoreParams {
                role: CtfItemRole::BaseDefender,
                base_defender_active: true,
                base_defender_is_main: true,
                dist_to_own_flag: 300.0,
                ..base
            }),
            -800.0
        );
    }

    #[test]
    fn per_bot_item_goal_scores_match_og_baster_and_lr300_logs() {
        let mut s = BotItemEvalInput {
            health: 100.0,
            armor: 0,
            has_medipack: false,
            owned_weapons: [true, false, false, false, false, false, false, false, false],
            ammo: [0; 9],
            has_usable_weapon: false,
            item_staleness: 1.5,
            enemy_unseen_time: 0.0,
            hurt_damage: 0.0,
        };
        // Full health: `CheckEntityNeedsItemOrAmmo` returns false -> None (-100.0 penalty).
        assert_eq!(evaluate_bot_item_goal_baster(2, &s), None);
        assert_eq!(evaluate_bot_item_goal_lr300(2, &s), None);
        // Baster (`enter` DM frame 5, staleness=1.5 -> mult=0.9375):
        // GL = (2120 + 650) * 0.9375 = 2596.875; megahealth = 150 * 2.5 * 0.9375 = 351.5625
        // ammo_shells = 50 * 0.5 * 0.5 * 0.9375 = 11.71875 (OG log: 41.3 / 3.5 = 11.8)
        assert!((evaluate_bot_item_goal_baster(0x14, &s).unwrap() - 2596.875).abs() < 1e-3);
        assert!((evaluate_bot_item_goal_baster(4, &s).unwrap() - 351.5625).abs() < 1e-3);
        assert!((evaluate_bot_item_goal_baster(6, &s).unwrap() - 11.71875).abs() < 1e-3);
        // LR300 (`enter` DM frame 73, staleness=8.3 -> mult=1.1075):
        // ammo_slugs = 40 * 4 * 1.1075 = 177.2; megahealth = 170 * 5 * 1.1075 = 941.375
        // ammo_grenades = 190 * 0.4 * 1.1075 = 84.17 (OG log: 274.3 / 3.3 = 83.1)
        s.item_staleness = 8.3;
        assert!((evaluate_bot_item_goal_lr300(10, &s).unwrap() - 177.2).abs() < 1e-3);
        assert!((evaluate_bot_item_goal_lr300(4, &s).unwrap() - 941.375).abs() < 1e-3);
        assert!((evaluate_bot_item_goal_lr300(8, &s).unwrap() - 84.17).abs() < 1e-3);
        // Mario (`0x1007ec00`, staleness=0 -> mult=0.5): RL = (2800 + 200 + 480) * 0.5 = 1740.0
        s.item_staleness = 0.0;
        assert!((evaluate_bot_item_goal_mario(0x16, &s).unwrap() - 1740.0).abs() < 1e-3);
        // Ron (`0x1008ab50`, staleness=0 -> mult=0.9): MG = (1580 + 210 + 200) * 0.9 = 1791.0; powerup = 2250.0
        assert!((evaluate_bot_item_goal_ron(0x11, &s).unwrap() - 1791.0).abs() < 1e-3);
        assert!((evaluate_bot_item_goal_ron(0x1f, &s).unwrap() - 2250.0).abs() < 1e-3);
        // Gregor (`0x10090640`, staleness=0 -> mult=0.9): Sonic = (2600 + 780) * 0.9 = 3042.0
        assert!((evaluate_bot_item_goal_gregor(0x0f, &s).unwrap() - 3042.0).abs() < 1e-3);
        // Per-bot `R_*_BaseOrgCtrl` (`0x1007a100`/`0x10080620`/`0x1008c500`) skips breakaway penalty.
        assert_eq!(
            base_org_ctrl_item_score_delta_for_persona(BotItemPersona::Baster, 200.0, false, true, false, false),
            100.0 - 200.0 * 0.03
        );
        assert!(
            base_org_ctrl_item_score_delta_for_persona(BotItemPersona::Generic, 200.0, false, true, false, false)
                < -1000.0
        );
        // `Lr300_FindItem_Think` (`0x10081800`) uses linear `(52 - hops) * urge * 0.03` inside BFS
        // and `clamp(dz * 0.005, 0, 5.0) + urge * 1.3` outside BFS.
        let lr_in = find_item_fp_factor_for_persona(BotItemPersona::Lr300, 48, 0.0, 0.0, Some(10.0));
        assert!((lr_in - (-0.6 + 42.0 * 0.03)).abs() < 1e-5);
        let lr_out = find_item_fp_factor_for_persona(BotItemPersona::Lr300, 48, 1200.0, 0.0, None);
        assert!((lr_out - (-0.6 + 5.0 + 1.3)).abs() < 1e-5);
        // `Mario_FindItem_Think` (`0x1007b350`) clamps outside-BFS drop delta at `1000 * 0.006 = 6.0`.
        let ma_out = find_item_fp_factor_for_persona(BotItemPersona::Mario, 48, 1200.0, 0.0, None);
        assert!((ma_out - (-0.6 + 6.0 + 0.7)).abs() < 1e-5);
        // `R_Baster_Fighting_Control` (`0x1007a380`) & `R_Mario_Fighting_Control` (`0x10080850`).
        let baster_fc = fighting_control_enemy_score_delta_for_persona(
            BotItemPersona::Baster, true, 100.0, 100.0, 2, 5, 0.0, 200.0, false,
        );
        assert!((baster_fc - (150.0 + 40000.0 * 0.0055555557 + 30.0)).abs() < 1e-3);
        let mario_fc = fighting_control_enemy_score_delta_for_persona(
            BotItemPersona::Mario, true, 100.0, 100.0, 2, 5, 0.0, 400.0, false,
        );
        assert!((mario_fc - (250.0 + 160000.0 * 0.00234375 + 60.0)).abs() < 1e-3);
        // `Mario_FindItem_Think` (`0x1007b350`) enemy proximity score term:
        let prox = find_item_enemy_proximity_score(
            BotItemPersona::Mario, 100.0, 50, true, true, false,
            [0.0, 0.0, 0.0],
            &[([512.0, 0.0, 0.0], 800.0, true, true)],
        );
        // power = 50 + 0 + 50 = 100; weight = 3; scale = 0.1; sum = 3 * 512 * 0.1 = 153.6; * 100 * 0.01 = 153.6
        assert!((prox - 153.6).abs() < 1e-3);
        // `R_Baster_FightingPros` (`0x1007a900`) & `R_Mario_FightingPros` (`0x10080dc0`).
        let baster_fp = fighting_pros_item_score_delta_for_persona(
            BotItemPersona::Baster, 200.0, 100.0, 0, 100.0, false, 400.0, 500.0, 0.5, 1.0,
        );
        assert!((baster_fp - (-1000.0 + 100.0 + 2.0 * (200.0 - 2.0) * 0.5)).abs() < 1e-3);
        let mario_fp = fighting_pros_item_score_delta_for_persona(
            BotItemPersona::Mario, 200.0, 100.0, 20, 50.0, false, 400.0, 500.0, 0.5, 1.0,
        );
        assert!((mario_fp - (-1000.0 - 400.0 - 600.0 + 50.0)).abs() < 1e-3);
        // `R_Baster_FightingDuel` (`0x1007abe0`) & `R_Mario_FightingDuel` (`0x100810c0`).
        let baster_duel = fighting_duel_item_score_delta_for_persona(
            BotItemPersona::Baster, false, 500.0, 600.0, 0.0, 1.0,
        );
        assert!((baster_duel - (-500.0 + 200.0 + 2.0 * (500.0 - 1.0) * 0.4)).abs() < 1e-3);
        let mario_duel = fighting_duel_item_score_delta_for_persona(
            BotItemPersona::Mario, false, 500.0, 600.0, 0.0, 1.0,
        );
        assert!((mario_duel - (-500.0 + 200.0)).abs() < 1e-3);
        // `R_*_Fighting` (`0x10079850`..`0x10091900`) item scoring branch (`iVar5 == 6`).
        let zero_ammo = [0i32; 9];
        let no_weapons = [false; 9];
        let baster_fi = fighting_item_score_delta_for_persona(
            BotItemPersona::Baster, 0x16, 75.0, 0, &no_weapons, false, &zero_ammo,
        );
        assert!((baster_fi - (-40.0 + 850.0)).abs() < 1e-3);
        let mario_fi = fighting_item_score_delta_for_persona(
            BotItemPersona::Mario, 0x16, 75.0, 0, &no_weapons, false, &zero_ammo,
        );
        assert!((mario_fi - (-40.0 + 200.0 + 350.0 + 1250.0)).abs() < 1e-3);
        let ron_fi = fighting_item_score_delta_for_persona(
            BotItemPersona::Ron, 0x16, 75.0, 0, &no_weapons, false, &zero_ammo,
        );
        assert!((ron_fi - (-40.0 + 1500.0)).abs() < 1e-3);
        let gregor_fi = fighting_item_score_delta_for_persona(
            BotItemPersona::Gregor, 0x16, 75.0, 0, &no_weapons, false, &zero_ammo,
        );
        assert!((gregor_fi - (-40.0 + 250.0)).abs() < 1e-3);
        // `R_*_TakeItem` (`0x10079460`..`0x10091550` / `0x100c23e0`) category-6 competing items.
        assert!(
            (take_item_score_delta_for_persona(
                BotItemPersona::Baster, 500.0, 100.0, false, 100.0, 300.0, true, 0.0, 0.0, 0.0, true, 0
            ) - (-230.0))
                .abs()
                < 1e-3
        );
        assert!(
            (take_item_score_delta_for_persona(
                BotItemPersona::Ron, 500.0, 100.0, false, 100.0, 300.0, true, 0.0, 0.0, 0.0, true, 0
            ) - (-200.0))
                .abs()
                < 1e-3
        );
        assert!(
            (take_item_score_delta_for_persona(
                BotItemPersona::Gregor, 500.0, 100.0, false, 100.0, 300.0, true, 0.0, 0.0, 0.0, true, 0
            ) - (-250.0))
                .abs()
                < 1e-3
        );
        assert!(
            (take_item_score_delta_for_persona(
                BotItemPersona::Mario, 500.0, 100.0, false, 100.0, 800.0, true, 0.0, 0.0, 0.0, true, 0
            ) - (-130.0))
                .abs()
                < 1e-3
        );
        assert!(
            (take_item_score_delta_for_persona(
                BotItemPersona::Lr300, 500.0, 100.0, false, 100.0, 800.0, false, 50.0, 0.5, 0.0, true, 0
            ) - (-2000.0))
                .abs()
                < 1e-3
        );
        assert!(
            (take_item_score_delta_for_persona(
                BotItemPersona::Lr300, 500.0, 100.0, false, 100.0, 800.0, true, 50.0, 0.5, 2.0, true, 0
            ) - (-700.0))
                .abs()
                < 1e-3
        );
        // `R_*_Fighting` (`0x10079850`..`0x10091900` / `0x100c26d0`) enemy-target branch (`iVar5 == 1`).
        let b_en = fighting_enemy_score_delta_for_persona(
            BotItemPersona::Baster, 10_000.0, 10_000.0, false, true, false, false, 1, 4,
        );
        assert!((b_en - (150.0 + 190_000.0 * 0.003 + 36.0)).abs() < 1e-3);
        let m_en = fighting_enemy_score_delta_for_persona(
            BotItemPersona::Mario, 10_000.0, 10_000.0, true, true, false, true, 1, 4,
        );
        assert!((m_en - (150.0 + 150.0)).abs() < 1e-3);
        let l_en = fighting_enemy_score_delta_for_persona(
            BotItemPersona::Lr300, 10_000.0, 10_000.0, false, true, false, false, 1, 4,
        );
        assert!((l_en - (550.0 + 190_000.0 * 0.006)).abs() < 1e-3);
        // `EvaluateEnemyThreatPower` (`0x100c11e0`) & relative delta (`0x100c2d22`).
        let mut ow = [false; 9];
        let mut am = [0i32; 9];
        let p_base = evaluate_enemy_threat_power([0.0, 0.0, 0.0], 0, &ow, &am);
        assert!((p_base - 100.0).abs() < 1e-3);
        ow[5] = true;
        am[5] = 12;
        let p_rl = evaluate_enemy_threat_power([0.0, 0.0, 0.0], 5, &ow, &am);
        assert!((p_rl - (100.0 + 96.0 + 120.0)).abs() < 1e-3);
        let td = fighting_enemy_threat_power_delta(100.0, 200.0, 1.0);
        assert!((td - 60.0).abs() < 1e-3);
        // `UpdateBotMovementAndAimControls` (`0x100ce580`) turn clamp.
        assert!((og_nav_turn_rate_deg(0) - 10.0).abs() < 1e-3);
        assert!((og_nav_turn_rate_deg(9) - 68.5).abs() < 1e-3);
        // `R_*_BaseOrgCtrl` airborne suppression (`0x1007a100`/`0x10080620`/`0x1008c500`).
        assert!((base_org_ctrl_airborne_item_penalty(BotItemPersona::Baster, true) - (-20_000.0)).abs() < 1e-3);
        assert!((base_org_ctrl_airborne_item_penalty(BotItemPersona::Lr300, true) - (-20_000.0)).abs() < 1e-3);
        assert!((base_org_ctrl_airborne_item_penalty(BotItemPersona::Baster, false) - 0.0).abs() < 1e-3);
        assert!((base_org_ctrl_airborne_item_penalty(BotItemPersona::Generic, true) - 0.0).abs() < 1e-3);
        assert!((base_org_ctrl_airborne_action_penalty(BotItemPersona::Baster, 1, 2, true) - (-10_000.0)).abs() < 1e-3);
        assert!((base_org_ctrl_airborne_action_penalty(BotItemPersona::Baster, 1, 1, true) - 0.0).abs() < 1e-3);
        assert!((base_org_ctrl_airborne_action_penalty(BotItemPersona::Baster, 2, 0, true) - (-10_000.0)).abs() < 1e-3);
        assert!((base_org_ctrl_airborne_action_penalty(BotItemPersona::Baster, 2, 3, true) - 0.0).abs() < 1e-3);
        assert!((base_org_ctrl_airborne_action_penalty(BotItemPersona::Baster, 6, 0, true) - (-20_000.0)).abs() < 1e-3);
        assert!((base_org_ctrl_airborne_action_penalty(BotItemPersona::Lr300, 1, 2, true) - 0.0).abs() < 1e-3);
        // `R_*_TakeItem` case-1 combat-movement suppression (`0x10079460` / `0x10086230`):
        // Matches OG `Requiem` TDM `LR300` frame `00049.1` (`d = -342.0` at >1000u from railgun, 50.5 hops).
        let lr_far = take_item_combat_movement_penalty_for_persona(
            BotItemPersona::Lr300,
            1200.0,
            800.0,
            25,
            100.0,
            false,
            true,
            false,
            51,
        );
        // `(64 - 51) * 9 = 117`; unarmed weapon -> `-2 * 117 - 100 = -334`.
        assert!((lr_far - (-334.0)).abs() < 1e-3);
        // `Baster` unarmed within 1000u of weapon: `5x` base (`-base - 4*base`).
        let ba_mid = take_item_combat_movement_penalty_for_persona(
            BotItemPersona::Baster,
            500.0,
            600.0,
            25,
            100.0,
            false,
            true,
            false,
            10,
        );
        // `base = 500 * 600 * 0.015 + (64 - 10) * 10 = 4500 + 540 = 5040`; `-5 * 5040 = -25200`.
        assert!((ba_mid - (-25_200.0)).abs() < 1e-2);
        // `DOM_FREE_WALKER_Think` (`0x100995b0`): matches OG `tmm_dom` `LR300` frame `00005.0`:
        // distant neutral points score `1800.0`, point at `dist=543.1` outside BFS scores `2886.2`.
        assert!((dom_free_walker_point_score(0, 3, true, 1800.0, None, false, 0) - 1800.0).abs() < 1e-3);
        assert!((dom_free_walker_point_score(0, 3, true, 543.1, None, false, 0) - 2886.2).abs() < 1e-2);
        assert!((dom_free_walker_point_score(0, 3, true, 200.0, Some(4), false, 0) - (1800.0 + 400.0 + 1200.0 + 5800.0 + 60.0 * 180.0)).abs() < 1e-2);
    }
}

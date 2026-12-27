//! Reader for the entity-based AI definitions in `Data/Scripts/*.map`.
//!
//! These records describe original-engine behavior; parsing them does not
//! execute the instruction, rule, objective, or procedure graph.

use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

// 0 = unset (fall back to SHINE_AI_LEGACY_OG_BUGS env var), 1 = force false, 2 = force true.
static LEGACY_OG_BUGS_OVERRIDE: AtomicU8 = AtomicU8::new(0);
static LEGACY_OG_BUGS_ENV: OnceLock<bool> = OnceLock::new();

thread_local! {
    static LEGACY_OG_BUGS_TLS: Cell<Option<bool>> = const { Cell::new(None) };
}

fn parse_legacy_og_bugs_env() -> bool {
    std::env::var("SHINE_AI_LEGACY_OG_BUGS").ok().is_some_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        )
    })
}

/// Returns `true` when parity testing mode simulating verified OG `ShineEng.dll`
/// AI bugs is enabled via `SHINE_AI_LEGACY_OG_BUGS=1`, `--legacy-og-bugs`, or
/// [`ScopedLegacyOgBugs`]. Defaults to `false`.
pub fn legacy_og_bugs_enabled() -> bool {
    if let Some(tls) = LEGACY_OG_BUGS_TLS.with(Cell::get) {
        return tls;
    }
    match LEGACY_OG_BUGS_OVERRIDE.load(Ordering::Relaxed) {
        1 => false,
        2 => true,
        _ => *LEGACY_OG_BUGS_ENV.get_or_init(parse_legacy_og_bugs_env),
    }
}

/// Overrides [`legacy_og_bugs_enabled`] process-wide (used by `--legacy-og-bugs`).
pub fn set_legacy_og_bugs(enabled: bool) {
    LEGACY_OG_BUGS_OVERRIDE.store(if enabled { 2 } else { 1 }, Ordering::Relaxed);
}

/// Thread-local guard enabling or disabling OG legacy bug simulation for the
/// current thread without racing parallel unit tests.
pub struct ScopedLegacyOgBugs(Option<bool>);

impl ScopedLegacyOgBugs {
    pub fn enter(enabled: bool) -> Self {
        let prev = LEGACY_OG_BUGS_TLS.with(|slot| slot.replace(Some(enabled)));
        Self(prev)
    }
}

impl Drop for ScopedLegacyOgBugs {
    fn drop(&mut self) {
        let prev = self.0;
        LEGACY_OG_BUGS_TLS.with(|slot| slot.set(prev));
    }
}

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
                            && (f & 0xc3) != 0
                        {
                            ef.push((base + j, f as u8));
                        }
                    }
                }
            }
        }
        let (ledge_points, jump_edge_points) = if !ef.is_empty() {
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
            let mut jump_pts = Vec::with_capacity(ef.len());
            let mut ledge_pts = Vec::new();
            for (idx, flags) in ef {
                if let Some(&origin) = ep.get(&idx) {
                    jump_pts.push(origin);
                    if has_breakaway && (flags & 3) == 3 {
                        ledge_pts.push(LedgeDropPoint {
                            origin,
                            facing_bits: flags & 0xc0,
                        });
                    }
                }
            }
            (ledge_pts, jump_pts)
        } else {
            (Vec::new(), Vec::new())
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
            poi_type,
            ladder_dir,
            env_point_count,
            ledge_points,
            jump_edge_points,
        ));
    }
    if pending.is_empty() { return None; }
    let graph: Vec<PatrolPoint> = pending.into_iter().map(|(source_id, origin, neighbors, static_neighbor_count, ground_class, ground_num, ground_target_name, cargo_origin, moving_ground_links, moving_ground_frames, radius, has_trigger_hurt, has_breakaway, has_teleport, has_jumppad, has_door_trigger, has_water, water_level, poi_type, ladder_dir, env_point_count, ledge_points, jump_edge_points)| {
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
            poi_type,
            ladder_dir,
            env_point_count,
            ledge_points,
            jump_edge_points,
            cluster_idx: None,
        })
    }).collect::<Option<_>>()?;
    Some((graph, ids))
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
    /// Per-bot objective procedure bindings from `OB_Fighting*` entities in `Data/Scripts/*.map`.
    pub fighting_check_proc: BotItemPersona,
    pub fighting_targets_proc: BotItemPersona,
    pub fighting_check_child_proc: BotItemPersona,
    pub fighting_evas_targets_proc: BotItemPersona,
    pub fighting_pros_targets_proc: BotItemPersona,
    pub fighting_duel_targets_proc: BotItemPersona,
    pub fighting_control_think_proc: BotItemPersona,
    pub fighting_control_event_proc: BotItemPersona,
    /// `OB_PolishTrace` check procedure (`Polish1A` Mario, `Polish1B` others, `Polish1C` if bound).
    pub polish_check_proc: PolishProc,
    /// `OB_PolishTrace` `&PolishQuality` keyed by skill digit 4 tier (`0`, `1`, `2..=3`, `4..=9`).
    pub polish_quality: [f32; 4],
    /// `OB_*_Fire` skill-tiered weapon check procedure bindings from `Data/Scripts/*.map`.
    pub weapon_fire_procs: Vec<WeaponFireBinding>,
    /// True when the bot `.map` script defines `EE_OB_Main` (`0x100a1c00`).
    pub has_ee_main: bool,
}

/// Path-polishing callback selector bound on `OB_PolishTrace` (`Data/Scripts/*.map`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PolishProc {
    #[default]
    Polish1B,
    Polish1A,
    Polish1C,
}

/// One `OB_<WEAPON>_Fire` skill-range binding parsed from `Data/Scripts/*.map`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeaponFireBinding {
    pub weapon_idx: usize,
    pub skill_min: u8,
    pub skill_max: u8,
    pub variant: u8,
}

impl WeaponFireBinding {
    pub fn matches_skill(self, skill: u8) -> bool {
        (self.skill_min..=self.skill_max).contains(&skill.min(9))
    }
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
            fighting_check_proc: BotItemPersona::Generic,
            fighting_targets_proc: BotItemPersona::Generic,
            fighting_check_child_proc: BotItemPersona::Generic,
            fighting_evas_targets_proc: BotItemPersona::Generic,
            fighting_pros_targets_proc: BotItemPersona::Generic,
            fighting_duel_targets_proc: BotItemPersona::Generic,
            fighting_control_think_proc: BotItemPersona::Generic,
            fighting_control_event_proc: BotItemPersona::Generic,
            polish_check_proc: PolishProc::Polish1B,
            polish_quality: [1.0, 2.0, 4.0, 7.0],
            weapon_fire_procs: Vec::new(),
            has_ee_main: false,
        }
    }
}

fn parse_skill_pair_range(token: &[u8]) -> (u8, u8) {
    if token.len() >= 2 && token[0].is_ascii_digit() && token[1].is_ascii_digit() {
        ((token[0] - b'0').min(9), (token[1] - b'0').min(9))
    } else {
        (0, 9)
    }
}

fn parse_weapon_fire_binding(name: &[u8], proc_name: &[u8], skill_str: Option<&[u8]>) -> Option<WeaponFireBinding> {
    let weapon_idx = if name.eq_ignore_ascii_case(b"OB_PISTOL_Fire") { 0 }
        else if name.eq_ignore_ascii_case(b"OB_MACHINEGUN_Fire") { 1 }
        else if name.eq_ignore_ascii_case(b"OB_SHOTGUN_Fire") { 2 }
        else if name.eq_ignore_ascii_case(b"OB_GLAUNCHER_Fire") { 3 }
        else if name.eq_ignore_ascii_case(b"OB_RIFLE_Fire") { 4 }
        else if name.eq_ignore_ascii_case(b"OB_RLAUNCHER_Fire") { 5 }
        else if name.eq_ignore_ascii_case(b"OB_HYPERBLASTER_Fire") { 6 }
        else if name.eq_ignore_ascii_case(b"OB_ELEKTRA_Fire") { 7 }
        else if name.eq_ignore_ascii_case(b"OB_SUPERSONIC_Fire") { 8 }
        else { return None; };
    let (skill_min, skill_max) = skill_str
        .and_then(|s| s.split(|&b| b == b'_').next())
        .map(parse_skill_pair_range)
        .unwrap_or((0, 9));
    let variant = if proc_name.ends_with(b"_1") { 1 }
        else if proc_name.ends_with(b"_2") { 2 }
        else if proc_name.ends_with(b"_3") { 3 }
        else { 0 };
    Some(WeaponFireBinding { weapon_idx, skill_min, skill_max, variant })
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
        let legacy = legacy_og_bugs_enabled();
        let mut danger = self.enemy_vis_danger;
        if targeting_me {
            danger += self.bot_enemy_danger;
            if distance <= self.enemy_critical_dist { danger += self.enemy_dist_danger; }
            let weapon_cmp = if legacy { weapon.map(|w| 1usize << w) } else { weapon };
            if weapon_cmp == Some(self.enemy_critical_weapon) { danger += self.enemy_weapon_danger; }
        }
        if legacy {
            // Exact OG `OTHER_Deviation_Think` (`0x100ac8a0`) bug: compares weapon bitmask
            // against indices 3/5, which never matches a power-of-two bitmask.
            let weapon_mask = weapon.map(|w| 1usize << w);
            if matches!(weapon_mask, Some(3 | 5)) { danger } else { danger * 1.5 }
        } else if matches!(weapon, Some(3 | 5)) {
            danger
        } else {
            danger * 1.5
        }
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
                if let Some(v) = parse_f32(ent, b"&ENEMY_CRITICAL_DIST") { p.enemy_critical_dist = v; }
                if let Some(v) = parse_f32(ent, b"&BOT_ENEMY_DANGER") { p.bot_enemy_danger = v; }
                if let Some(v) = parse_f32(ent, b"&ENEMY_DIST_DANGER") { p.enemy_dist_danger = v; }
                if let Some(v) = parse_f32(ent, b"&ENEMY_VIS_DANGER") { p.enemy_vis_danger = v; }
                if let Some(v) = parse_f32(ent, b"&ENEMY_WEAPON_DANGER") { p.enemy_weapon_danger = v; }
                if let Some(v) = parse_f32(ent, b"&ENEMY_CRITICAL_WEAPON") { p.enemy_critical_weapon = v as usize; }
                if let Some(v) = parse_f32(ent, b"&STOP_AND_JUMP_WEIGHT") { p.stop_jump_weight = v.max(0.0); }
                if let Some(v) = parse_f32(ent, b"&BREAKWAY_FACTOR") { p.breakaway_factor = v.max(0.01); }
                // Note: all 5 Data/Scripts/*.map files spell this key `&JUMP_TO_TRACE_FORWARD1_WEIGTH`,
                // but `ShineEng.dll` (`0x17befc`) parses `WEIGHT` and falls back to `180.0`, so keeping
                // `WEIGHT` here is exact OG parity.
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
            } else if class.eq_ignore_ascii_case(b"AI_Ideal_Objective") {
                if name.eq_ignore_ascii_case(b"OB_FindItem") {
                    if let Some(think_proc) = ent.get(b"think_procedure") {
                        p.find_item_think_proc = proc_name_to_persona(think_proc);
                    }
                } else if name.eq_ignore_ascii_case(b"OB_Fighting") {
                    if let Some(v) = ent.get(b"check_procedure") {
                        p.fighting_check_proc = proc_name_to_persona(v);
                    }
                    if let Some(v) = ent.get(b"gettargetsfild_procedure") {
                        p.fighting_targets_proc = proc_name_to_persona(v);
                    }
                    if let Some(v) = ent.get(b"check_child_procedure") {
                        p.fighting_check_child_proc = proc_name_to_persona(v);
                    }
                } else if name.eq_ignore_ascii_case(b"OB_FightingEvas") {
                    if let Some(v) = ent.get(b"gettargetsfild_procedure") {
                        p.fighting_evas_targets_proc = proc_name_to_persona(v);
                    }
                } else if name.eq_ignore_ascii_case(b"OB_FightingPros") {
                    if let Some(v) = ent.get(b"gettargetsfild_procedure") {
                        p.fighting_pros_targets_proc = proc_name_to_persona(v);
                    }
                } else if name.eq_ignore_ascii_case(b"OB_FightingDuel") {
                    if let Some(v) = ent.get(b"gettargetsfild_procedure") {
                        p.fighting_duel_targets_proc = proc_name_to_persona(v);
                    }
                } else if name.eq_ignore_ascii_case(b"OB_Fighting_Control") {
                    if let Some(v) = ent.get(b"think_procedure") {
                        p.fighting_control_think_proc = proc_name_to_persona(v);
                    }
                    if let Some(v) = ent.get(b"event_entry_procedure") {
                        p.fighting_control_event_proc = proc_name_to_persona(v);
                    }
                } else if name.eq_ignore_ascii_case(b"OB_PolishTrace")
                    && ent.get(b"template") != Some(b"0")
                {
                    if let Some(cp) = ent.get(b"check_procedure") {
                        p.polish_check_proc = if cp.eq_ignore_ascii_case(b"Polish1A_Check") {
                            PolishProc::Polish1A
                        } else if cp.eq_ignore_ascii_case(b"Polish1C_Check") {
                            PolishProc::Polish1C
                        } else {
                            PolishProc::Polish1B
                        };
                    }
                    if let Some(q) = parse_f32(ent, b"&PolishQuality") {
                        let slot = ent.get(b"skill")
                            .and_then(|s| s.split(|&b| b == b'_').nth(4))
                            .map(parse_skill_pair_range);
                        match slot {
                            Some((0, 0)) => p.polish_quality[0] = q.clamp(1.0, 8.0),
                            Some((1, 1)) => p.polish_quality[1] = q.clamp(1.0, 8.0),
                            Some((2, 3)) => p.polish_quality[2] = q.clamp(1.0, 8.0),
                            Some((4, 9)) => p.polish_quality[3] = q.clamp(1.0, 8.0),
                            _ => {}
                        }
                    }
                } else if name.eq_ignore_ascii_case(b"EE_OB_Main") {
                    p.has_ee_main = true;
                } else if ent.get(b"template") != Some(b"0")
                    && let Some(cp) = ent.get(b"check_procedure")
                    && let Some(binding) = parse_weapon_fire_binding(name, cp, ent.get(b"skill"))
                {
                    p.weapon_fire_procs.push(binding);
                }
            }
        }
        p
    }

    /// Returns the `OB_PolishTrace` `&PolishQuality` value for skill digit 4 (`0..=9`).
    pub fn polish_quality_for_skill(&self, skill: u8) -> f32 {
        match skill.min(9) {
            0 => self.polish_quality[0],
            1 => self.polish_quality[1],
            2..=3 => self.polish_quality[2],
            _ => self.polish_quality[3],
        }
    }

    /// Resolves the `OB_<WEAPON>_Fire` variant (`0..=3`) for `(weapon_idx, skill)` from
    /// parsed `Data/Scripts/*.map` bindings, falling back to canonical OG tier defaults.
    pub fn weapon_fire_variant(&self, weapon_idx: usize, skill: u8) -> u8 {
        let s = skill.min(9);
        if let Some(b) = self.weapon_fire_procs.iter().rev()
            .find(|b| b.weapon_idx == weapon_idx && b.matches_skill(s))
        {
            return b.variant;
        }
        match weapon_idx {
            0 | 8 => 0,
            1 | 2 | 3 | 4 | 7 => u8::from(s >= 5),
            6 => if s <= 3 { 0 } else if s <= 7 { 1 } else { 2 },
            5 => if s <= 3 { 0 } else if s <= 7 { 2 } else { 3 },
            _ => 0,
        }
    }
}

/// Exact OG `AICallback_Swimming_Think` (`0x100bf2c0`).
/// Exact OG `CWaypointNode::ComputeWaypointNodeCost` (`0x1010efa0`) used by
/// `SearchReachableWaypointGraph` (`0x1010d5e0`) when `ai_besttrace` (`0x10186128`,
/// default `"1"`) is nonzero.
pub fn compute_og_waypoint_node_cost(pt: &PatrolPoint) -> f32 {
    let mut cost = 0.0f32;
    if pt.has_water {
        let depth = pt.water_level.unwrap_or(pt.origin[2]) - pt.origin[2];
        cost = if depth <= 32.0 {
            ((depth + 30.0) * 0.0625 + 1.0).max(1.0)
        } else {
            5.0
        };
    }
    if pt.has_trigger_hurt {
        cost += 2.5;
    }
    match pt.poi_type {
        6 => {
            cost = cost + pt.radius * (1.0 / 384.0) + 0.5;
            if pt.has_teleport {
                cost * 0.1
            } else if pt.has_jumppad {
                cost * 0.2
            } else {
                cost
            }
        }
        7 => cost + 4.5,
        8 => cost + 0.2,
        _ => cost + 1.0,
    }
}

/// Requests jump/ascend while deeply submerged (`water_level >= 3`) with `>= 2.0s` air left.
pub fn swimming_should_ascend(
    water_level: u8,
    air_timer: f32,
    nav_stuck: bool,
    has_target: bool,
    target_dist_xy_or_3d: f32,
    on_ladder_node: bool,
    direct_path: bool,
) -> bool {
    if water_level < 3 || air_timer < 2.0 {
        return false;
    }
    nav_stuck
        || !has_target
        || (target_dist_xy_or_3d > 128.0 && (direct_path || !on_ladder_node))
}

/// Exact OG `AICallback_OriginControl_Check` (`0x100ba8f0`) trigger for `S_Landing`.
pub fn origin_control_should_land(
    airborne: bool,
    vel_z: f32,
    gravity: f32,
    has_main_objective: bool,
    nav_stuck_or_no_target: bool,
) -> bool {
    airborne && has_main_objective && nav_stuck_or_no_target && vel_z.abs() > gravity * 0.3
}

/// Exact OG `BotUpdatePartialGroundFlag` (`0x10067a80`) ledge-edge detector (`FL_PARTIALGROUND`, `0x400`).
///
/// `trace_box(start, end, mins, maxs)` returns `Some((start_solid, fraction, end_z, normal_z))`.
/// Traces a `[-2, -2, -0.5]..[2, 2, 0.5]` box from `feet.z + 1.0` down to `feet.z - 19.0`.
/// If the center trace starts solid or misses (`fraction >= 1.0`), probes the 4 XY AABB corners
/// `(feet.x ± half_extent_xy, feet.y ± half_extent_xy)` down to `feet.z - 43.0`; returns `true`
/// if any corner is non-solid and misses or drops by more than `18.0 + 24.0 * normal_z`.
pub fn og_update_partial_ground_flag<F>(
    feet: [f32; 3],
    on_ground: bool,
    half_extent_xy: f32,
    mut trace_box: F,
) -> bool
where
    F: FnMut([f32; 3], [f32; 3], [f32; 3], [f32; 3]) -> Option<(bool, f32, f32, f32)>,
{
    if !on_ground {
        return false;
    }
    let mins = [-2.0, -2.0, -0.5];
    let maxs = [2.0, 2.0, 0.5];
    let z_start = feet[2] + 1.0;
    let z_center_end = feet[2] - 19.0;
    let center = trace_box(
        [feet[0], feet[1], z_start],
        [feet[0], feet[1], z_center_end],
        mins,
        maxs,
    );
    let center_unsupported = match center {
        Some((start_solid, fraction, _, _)) => start_solid || fraction >= 1.0,
        None => true,
    };
    if !center_unsupported {
        return false;
    }
    let z_corner_end = z_center_end - 24.0;
    for cx in [feet[0] - half_extent_xy, feet[0] + half_extent_xy] {
        for cy in [feet[1] - half_extent_xy, feet[1] + half_extent_xy] {
            if let Some((start_solid, fraction, end_z, normal_z)) =
                trace_box([cx, cy, z_start], [cx, cy, z_corner_end], mins, maxs)
                && !start_solid
                && (fraction >= 1.0 || feet[2] - end_z > 18.0 + 24.0 * normal_z)
            {
                return true;
            }
        }
    }
    false
}

/// Default bot names from OG `PTR_s_Gregor_10177d18` in `Bin/ShineEng.dll`.
pub const OG_BOT_DEFAULT_NAMES: &[&str] = &["Gregor", "LR300", "Baster", "Ron", "Mario"];

/// Exact OG `BotChooseRandomUnusedName` (`0x10067780`) name selector.
///
/// Samples `floor((rand & 0x7fff) * 3.051851e-5 * (len - 0.15))` and retries up to
/// 4 times when the chosen name matches an active bot name (`strcmp`).
pub fn og_choose_random_unused_bot_name<F>(used_names: &[&str], mut next_rand15: F) -> &'static str
where
    F: FnMut() -> u32,
{
    let len = OG_BOT_DEFAULT_NAMES.len();
    let mut retries = 0u32;
    loop {
        let r = next_rand15() & 0x7fff;
        let raw = (r as f32 * 3.051851e-5 * (len as f32 - 0.15)).floor() as isize;
        let idx = raw.clamp(0, len as isize - 1) as usize;
        let candidate = OG_BOT_DEFAULT_NAMES[idx];
        let in_use = used_names.iter().any(|&name| name == candidate);
        if !in_use || retries > 3 {
            return candidate;
        }
        retries += 1;
    }
}

/// Exact OG `AICallback_OriginControl_Think` (`0x100baa90`) 0.3s anti-stuck watchdog.
/// Returns `Some(([kick_vx, kick_vy], should_jump))` when stationary `> 8` ticks (`> 2.4s`)
/// or nav-stuck `> 4` ticks (`> 1.2s`). Suppresses the 20% random jump when `partial_ground`
/// (`FL_PARTIALGROUND`, `0x400`) is set.
pub fn origin_control_anti_stuck_kick(
    stationary_ticks: u32,
    stuck_ticks: u32,
    partial_ground: bool,
    max_speed: f32,
    r_jump: f32,
    r_x: f32,
    r_y: f32,
) -> Option<([f32; 2], bool)> {
    if stationary_ticks <= 8 && stuck_ticks <= 4 {
        return None;
    }
    let vx = (r_x - 0.5) * 2.0 * max_speed;
    let vy = (r_y - 0.5) * 2.0 * max_speed;
    Some(([vx, vy], r_jump > 0.8 && !partial_ground))
}

/// Exact OG `AICallback_Landing_GetTargetsFild` (`0x100bb0f0`) airborne waypoint scorer.
/// Samples ballistic trajectory steps `1..=16` (`dt = 0.1s`) and picks the best reachable
/// landing waypoint near the arc.
pub fn select_landing_waypoint(
    graph: &[PatrolPoint],
    origin: [f32; 3],
    velocity: [f32; 3],
    gravity: f32,
) -> Option<[f32; 3]> {
    if graph.is_empty() {
        return None;
    }
    let mut best: Option<(f32, usize)> = None;
    for i_sample in 1..=16 {
        let t = i_sample as f32 * 0.1;
        let sx = origin[0] + velocity[0] * t;
        let sy = origin[1] + velocity[1] * t;
        let sz = origin[2] + velocity[2] * t - 0.5 * gravity * t * t;
        let sample_vz = velocity[2] - gravity * t;
        for (idx, wp) in graph.iter().enumerate() {
            let dx = sx - wp.origin[0];
            let dy = sy - wp.origin[1];
            let dz = sz - wp.origin[2];
            let d2 = dx * dx + dy * dy + dz * dz;
            if d2 > 256.0 * 256.0 {
                continue;
            }
            let dist = d2.sqrt();
            let mut score = sample_vz - (dist / i_sample as f32) * 5.0;
            if wp.poi_type == 7 {
                score -= 200.0;
            }
            if wp.neighbors.is_empty() {
                score -= 2000.0;
            } else {
                score += (wp.neighbors.len() * 80) as f32;
            }
            if wp.env_point_count == 0 {
                score -= 1000.0;
            } else {
                score += (wp.env_point_count * 8) as f32;
            }
            if wp.has_trigger_hurt {
                score -= 900.0;
            }
            if wp.has_water {
                score -= 500.0;
            }
            if best.is_none_or(|(bs, _)| score > bs) {
                best = Some((score, idx));
            }
        }
    }
    best.map(|(_, idx)| graph[idx].origin)
}

/// Path smoothing/polishing pass mirroring OG `AICallback_Polish1A_Check` (`0x100bf560`),
/// `AICallback_Polish1B_Check` (`0x100bfd50`), and `AICallback_Polish1C_Check` (`0x100c0510`).
/// Inspects up to 4 upcoming non-ladder waypoints ahead of `cursor` and removes redundant
/// intermediate nodes when `los_clear(prev, next)` holds within the same floor band.
pub fn polish_nav_path_nodes(
    _proc: PolishProc,
    quality: f32,
    graph: &[PatrolPoint],
    path: &mut Vec<[f32; 3]>,
    cursor: usize,
    mut los_clear: impl FnMut([f32; 3], [f32; 3]) -> bool,
) -> usize {
    if path.len() < 3 || cursor + 2 >= path.len() {
        return 0;
    }
    let max_checks = quality.clamp(1.0, 8.0) as usize;
    let is_special_node = |pos: [f32; 3]| -> bool {
        graph.iter().any(|n| {
            (n.poi_type == 7
                || n.has_breakaway
                || n.has_jumppad
                || n.has_teleport
                || n.ground_class.is_some())
                && (n.origin[0] - pos[0]).hypot(n.origin[1] - pos[1]) <= 24.0
                && (n.origin[2] - pos[2]).abs() <= 48.0
        })
    };
    let mut removed = 0usize;
    let mut checks = 0usize;
    let mut i = cursor + 1;
    while i + 1 < path.len() && i < cursor + 5 && checks < max_checks {
        checks += 1;
        let prev = path[i - 1];
        let mid = path[i];
        let next = path[i + 1];
        if !is_special_node(mid)
            && (prev[2] - next[2]).abs() <= 48.0
            && (mid[2] - prev[2]).abs() <= 48.0
            && los_clear(prev, next)
        {
            path.remove(i);
            removed += 1;
        } else {
            i += 1;
        }
    }
    removed
}

/// Exact OG `AICallback_SlimPolish_Think` (`0x100c0a20`): when standing on a `trigger_hurt`
/// node with active damage `> 0`, invalidate the active path and request a jump.
pub fn slim_polish_hurt_escape(
    graph: &[PatrolPoint],
    bot_feet: [f32; 3],
    in_active_hurt: bool,
) -> bool {
    if in_active_hurt {
        return true;
    }
    graph.iter().any(|n| {
        n.has_trigger_hurt
            && (n.origin[0] - bot_feet[0]).hypot(n.origin[1] - bot_feet[1]) <= n.radius.max(32.0)
            && (n.origin[2] - bot_feet[2]).abs() <= 64.0
    })
}

/// Bot taunt lines parsed from `Data/Scripts/<bot>.ini` (`AICallback_Say_Init` `0x100c3e10` /
/// `AICallback_Say_event_entry` `0x100c42a0` / `AICallback_C_BotSay_Init` `0x100c4530`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BotSayBank {
    pub kic: Vec<String>,
}

impl BotSayBank {
    /// Parses `KIC "<text>"` entries from raw CP1251/ASCII bytes.
    pub fn parse_ini(input: &[u8]) -> Self {
        let mut kic = Vec::new();
        for raw_line in input.split(|&b| b == b'\n' || b == b'\r') {
            let line = raw_line.trim_ascii();
            if line.len() >= 4 && line[..3].eq_ignore_ascii_case(b"KIC")
                && line[3].is_ascii_whitespace()
            {
                let rest = line[3..].trim_ascii();
                if let Some(stripped) = rest.strip_prefix(b"\"").and_then(|s| s.strip_suffix(b"\"")) {
                    let s = String::from_utf8_lossy(stripped).trim().to_string();
                    if !s.is_empty() {
                        kic.push(s);
                    }
                }
            }
        }
        Self { kic }
    }

    /// Selects a kill taunt obeying OG `Say_event_entry` (`0x100c42a0`) throttle:
    /// allowed when `now >= last_say_time + 5.0` OR `burst_count < 3`.
    pub fn try_pick_kill_line(
        &self,
        now: f32,
        last_say_time: &mut f32,
        burst_count: &mut u32,
        rand_unit: f32,
    ) -> Option<String> {
        if self.kic.is_empty() {
            return None;
        }
        if now >= *last_say_time + 5.0 {
            *burst_count = 0;
        } else if *burst_count >= 3 {
            return None;
        }
        let idx = ((rand_unit.clamp(0.0, 0.9999) * self.kic.len() as f32) as usize)
            .min(self.kic.len() - 1);
        if *burst_count == 0 {
            *last_say_time = now;
        }
        *burst_count = burst_count.saturating_add(1);
        Some(self.kic[idx].clone())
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
            let pt = &graph[node];
            let mut visit = |nb: usize| -> bool {
                if nb < graph.len() && !self.hops.contains_key(&nb) {
                    self.hops.insert(nb, next_d);
                    self.count += 1;
                    queue.push_back((nb, next_d));
                    if self.count >= 256 {
                        return true;
                    }
                }
                false
            };
            // Exact OG `CollectWaypointsBfs` (`0x1010cc20`) 3-phase traversal:
            // 1. Static `apNeighbors` (`referenceneis`).
            for &nb in pt.static_neighbors() {
                if visit(nb) {
                    return;
                }
            }
            // 2. `pMgm_links`: skip `func_door` (`0x4d`) targets when frame `state != 1`.
            for &(nb, frame_idx) in &pt.resolved_mgm_links {
                if nb < graph.len() {
                    let cand = &graph[nb];
                    let is_func_door = cand
                        .ground_class
                        .as_deref()
                        .is_some_and(|c| c.eq_ignore_ascii_case(b"func_door"));
                    if is_func_door
                        && frame_idx >= 0
                        && cand
                            .moving_ground_frames
                            .get(frame_idx as usize)
                            .is_some_and(|f| f.state != 1)
                    {
                        continue;
                    }
                }
                if visit(nb) {
                    return;
                }
            }
            // 3. All `pMgm_frames` targets regardless of `state`.
            for &nb in &pt.resolved_mgm_frame_targets {
                if visit(nb) {
                    return;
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
        match persona {
            BotItemPersona::Lr300 => fp += (52.0 - hops) * urge * 0.03,
            BotItemPersona::Mario => fp += (85.0 - hops) * urge * 0.02,
            _ => {
                let h = hops.clamp(0.0, 64.0);
                fp += (10.0 - h.sqrt()) * 6.0 * urge * 0.03;
            }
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
    /// Configured `w_sonic_shot_size` (`ammo[6]` cells required to fire Supersonic `8`).
    pub sonic_shot_size: i32,
}

/// Exact OG `CheckEntityNeedsItemOrAmmo` (`0x100b7260`).
/// Preserves the 95% ammo/health thresholds; returns `false` when the bot does not need the item
/// (which causes `R_*_BaseGetItem` to apply `-100.0` and skip `ScoreBotItemGoal*`).
pub fn check_entity_needs_item_or_ammo(item_id: u32, s: &BotItemEvalInput) -> bool {
    if legacy_og_bugs_enabled() && matches!(item_id, 0x0e | 0x0f | 0x11 | 0x10) {
        // Exact OG `CheckEntityNeedsItemOrAmmo` (`0x100b7260`) missing-`break` fallthrough:
        // 0x0e -> 0x0f -> 0x11 -> 0x10 -> 0x12.
        let hb_full = s.owned_weapons[6] && s.ammo[6] > 199;
        let sonic_full = s.owned_weapons[8] && s.ammo[6] > 199;
        let mg_full = s.owned_weapons[1] && s.ammo[1] > 199;
        let elektra_full = s.owned_weapons[7] && s.ammo[7] > 199;
        let sg_full = s.owned_weapons[2] && s.ammo[2] > 49;
        return match item_id {
            0x0e => !(hb_full || sonic_full || mg_full || elektra_full || sg_full),
            0x0f => !(sonic_full || mg_full || elektra_full || sg_full),
            0x11 => !(mg_full || elektra_full || sg_full),
            0x10 => !(elektra_full || sg_full),
            _ => unreachable!(),
        };
    }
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
            if !(ow[4] && a[4] > 0) {
                v += 1400.0;
            }
            if !ow[4] {
                v += s.enemy_unseen_time.clamp(0.0, 50.0) * 100.0 + 700.0;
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
    let usable = |i: usize| ow[i] && if i == 8 { a[6] > s.sonic_shot_size } else { a[i] > 0 };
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
    let usable = |i: usize| ow[i] && if i == 8 { a[6] > s.sonic_shot_size } else { a[i] > 0 };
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
            let base = if a[6] < s.sonic_shot_size { 500.0 } else { ((200 - a[6]) * 6) as f32 };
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
                v + if a[6] < s.sonic_shot_size { 800.0 } else { ((200 - a[6]) * 2) as f32 }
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
    enemy_visible: bool,
) -> f32 {
    match persona {
        BotItemPersona::Generic => fighting_control_enemy_score_delta(
            targeting_me,
            my_health,
            enemy_health,
            dz,
            dist,
            enemy_visible,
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
    bot_pos: [f32; 3],
    item_pos: [f32; 3],
    enemies: &[([f32; 3], bool, bool)], // (pos, is_current_enemy, targets_me)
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
    for &(epos, is_cur, targets_me) in enemies {
        let bx = epos[0] - bot_pos[0];
        let by = epos[1] - bot_pos[1];
        let mut bz = epos[2] - bot_pos[2];
        if (power <= 0.0 && epos[2] > bot_pos[2]) || (power > 0.0 && epos[2] < bot_pos[2]) {
            bz *= 0.7;
        }
        let bot_dist = (bx * bx + by * by + bz * bz).sqrt();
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

/// Exact OG `CIdealWorld::HasBotReachedPathDescriptor` (`0x100d6fd0:26-30, 102-135`)
/// proximity test for standard floor/envpoint navigation waypoints (`CHANGE_BY_ENVPOINT`).
///
/// Waypoints sit at `floor_z + 30.0` (`_DAT_10156410 = 30.0`):
/// - Vertical window on `dz = (wp[2] - 30.0) - feet[2]`:
///   - `z_up = 20.0` (OG uses `18.0` flat / `20.0` sloped when `maxz_off - minz_off > 1.0`).
///   - `z_down = -20.0` when `on_ground`, `-64.0` when airborne.
///   - When `in_water`, clamps negative `dz` to `0.0` (`0x100d6fd0:103-108`).
/// - Horizontal radius `32.0u` (`0x42000000`), or `20.0u` (`0x41a00000`) when
///   `partial_ground` (`FL_PARTIALGROUND`, `0x400`) is set, tested at current `feet`
///   and back-projected `feet - vel * 0.067` / `feet - vel * 0.033` (`r * 0.99`).
pub fn og_has_bot_reached_nav_point(
    feet: [f32; 3],
    vel: [f32; 3],
    wp: [f32; 3],
    on_ground: bool,
    in_water: bool,
    partial_ground: bool,
) -> bool {
    let mut dz = (wp[2] - 30.0) - feet[2];
    if in_water && dz < 0.0 {
        dz = 0.0;
    }
    let z_up = 20.0f32;
    let z_down = if on_ground { -z_up } else { -64.0f32 };
    if dz >= z_up || dz <= z_down {
        return false;
    }
    let r = if partial_ground { 20.0f32 } else { 32.0f32 };
    let r_sq = r * r;
    let dx0 = feet[0] - wp[0];
    let dy0 = feet[1] - wp[1];
    if dx0.abs() <= r && dy0.abs() <= r && dx0 * dx0 + dy0 * dy0 <= r_sq {
        return true;
    }
    let r_back = r * 0.99;
    let r_back_sq = r_back * r_back;
    for back_dt in [0.067f32, 0.033f32] {
        let bx = (feet[0] - vel[0] * back_dt) - wp[0];
        let by = (feet[1] - vel[1] * back_dt) - wp[1];
        if bx.abs() <= r_back && by.abs() <= r_back && bx * bx + by * by <= r_back_sq {
            return true;
        }
    }
    false
}

/// Exact OG `CIdealWorld::TraceAndSlideBotStep` (`0x100e1b20`) downward ledge-support
/// probe segment for a grounded bot (`t_probe = 0.8s` when `FL_PARTIALGROUND` `0x400`
/// is set, else `0.15s`).
///
/// Returns `(probe_start, down_end)` to sweep with hull `[-16, -16, 0]..[16, 16, 64]`.
/// A step is `BOT_STEP_UNSUPPORTED` only when `!start_solid && !all_solid && fraction >= 1.0`.
pub fn og_trace_and_slide_step_segment(
    feet: [f32; 3],
    vel: [f32; 3],
    move_dir_xy: [f32; 2],
    pl_accelerate: f32,
    pl_maxspeed: f32,
    sv_gravity: f32,
    partial_ground: bool,
) -> ([f32; 3], [f32; 3]) {
    let dir_len = move_dir_xy[0].hypot(move_dir_xy[1]);
    let dir = if dir_len > 1e-4 {
        [move_dir_xy[0] / dir_len, move_dir_xy[1] / dir_len]
    } else {
        [0.0, 0.0]
    };
    let vel_mag3 = (vel[0] * vel[0] + vel[1] * vel[1] + vel[2] * vel[2]).sqrt();
    let probe_speed = pl_maxspeed.max(vel_mag3);
    let accel_step = (128.0 * pl_accelerate * 0.1).min(probe_speed);
    let bx = dir[0] * accel_step * 9.0 + vel[0];
    let by = dir[1] * accel_step * 9.0 + vel[1];
    let bz = vel[2];
    let b_len = (bx * bx + by * by + bz * bz).sqrt();
    let probe_vel = if b_len > 1e-4 {
        [
            bx / b_len * probe_speed,
            by / b_len * probe_speed,
            bz / b_len * probe_speed,
        ]
    } else {
        [0.0; 3]
    };
    let t_probe = if partial_ground { 0.8f32 } else { 0.15f32 };
    let probe_start = [
        feet[0] + probe_vel[0] * t_probe,
        feet[1] + probe_vel[1] * t_probe,
        feet[2] + probe_vel[2] * t_probe + 18.0,
    ];
    let trace_depth = sv_gravity * 0.05 + 36.0;
    let down_end = [probe_start[0], probe_start[1], probe_start[2] - trace_depth];
    (probe_start, down_end)
}

/// Exact OG `CIdealWorld::UpdateBotMovementAndAimControls` (`0x100ce580:1118-1635`)
/// 8-way yaw-relative steering and corner-braking controller with optional
/// `TraceAndSlideBotStep` (`0x100e1b20`) downward ledge-support probing (`step_supported`).
///
/// Maps a world-space desired horizontal direction into one of the 8 compass directions
/// relative to `yaw_deg` (`fwd_left`, `fwd`, `fwd_right`, `right`, and their negatives).
/// When grounded at speed > `pl_accelerate * 128.0 * 0.1 * 0.5` (`64.0 u/s` at default
/// `pl_accelerate = 10.0`; halved when `slow_mode`) and velocity deviates by more than
/// `acos(0.995) ≈ 5.7°` from `desired_xy`, enters OG's drift-cancellation branch
/// (`vu <= local_ac && vu <= du`), scoring by `vu` when `|local_ac| > 0.25 || slow_mode`
/// and `1.0 - (local_ac - du)` otherwise (`0x1015ab50 = 0.995`, `0x10156490 = 0.25`,
/// `0x10156634 = 16.0`, `0x10156644 = 128.0`).
pub fn og_select_8way_move_wish_with_step_probe<F>(
    yaw_deg: f32,
    desired_xy: [f32; 2],
    vel: [f32; 3],
    airborne: bool,
    slow_mode: bool,
    pl_accelerate: f32,
    mut step_supported: F,
) -> [f32; 2]
where
    F: FnMut([f32; 2]) -> bool,
{
    let d_len = desired_xy[0].hypot(desired_xy[1]);
    if d_len <= 1e-4 {
        return [0.0, 0.0];
    }
    let desired = [desired_xy[0] / d_len, desired_xy[1] / d_len];
    let (sin_y, cos_y) = yaw_deg.to_radians().sin_cos();
    let fwd = [cos_y, sin_y];
    let right = [sin_y, -cos_y];
    let inv_sqrt2 = std::f32::consts::FRAC_1_SQRT_2;
    let axes = [
        [(fwd[0] - right[0]) * inv_sqrt2, (fwd[1] - right[1]) * inv_sqrt2],
        fwd,
        [(fwd[0] + right[0]) * inv_sqrt2, (fwd[1] + right[1]) * inv_sqrt2],
        right,
    ];
    let vel_sq3 = vel[0] * vel[0] + vel[1] * vel[1] + vel[2] * vel[2];
    let (vel_dir, vel_mag) = if vel_sq3 >= 16.0 {
        let h_mag = vel[0].hypot(vel[1]);
        if h_mag > 1e-4 {
            ([vel[0] / h_mag, vel[1] / h_mag], h_mag)
        } else {
            (fwd, 0.0)
        }
    } else {
        (fwd, 0.0)
    };
    let dot2 = |a: [f32; 2], b: [f32; 2]| a[0] * b[0] + a[1] * b[1];
    let local_ac = dot2(desired, vel_dir);
    let base_thresh = pl_accelerate * 128.0 * 0.1 * 0.5;
    let accel_thresh = if slow_mode {
        base_thresh * 0.5
    } else {
        base_thresh
    };
    if local_ac >= 0.995 || airborne || vel_mag <= accel_thresh {
        let mut best_score = -1.0f32;
        let mut best_dir: Option<[f32; 2]> = None;
        let mut fb_score = -1.0f32;
        let mut fb_dir: Option<[f32; 2]> = None;
        let mut unprobed_best = -1.0f32;
        let mut unprobed_dir = desired;
        for u in axes {
            let du = dot2(desired, u);
            let mag = du.abs();
            let primary = if du >= 0.0 { u } else { [-u[0], -u[1]] };
            if mag > unprobed_best {
                unprobed_best = mag;
                unprobed_dir = primary;
            }
            if mag > best_score {
                if airborne || step_supported(primary) {
                    best_score = mag;
                    best_dir = Some(primary);
                } else if best_dir.is_none() && mag > fb_score {
                    let opp = [-primary[0], -primary[1]];
                    if step_supported(opp) {
                        fb_score = mag;
                        fb_dir = Some(opp);
                    }
                }
            }
        }
        return best_dir.or(fb_dir).unwrap_or(unprobed_dir);
    }

    let mut best_score = -1.0f32;
    let mut best_dir: Option<[f32; 2]> = None;
    let mut fb_score = -1.0f32;
    let mut fb_dir: Option<[f32; 2]> = None;
    for u in axes {
        let du = dot2(desired, u);
        let vu = dot2(vel_dir, u);
        for (cand, c_du, c_vu) in [(u, du, vu), ([-u[0], -u[1]], -du, -vu)] {
            if c_vu <= local_ac && c_vu <= c_du {
                let score = if local_ac.abs() > 0.25 || slow_mode {
                    c_vu
                } else {
                    1.0 - (local_ac - c_du)
                };
                if score > best_score && step_supported(cand) {
                    best_score = score;
                    best_dir = Some(cand);
                }
            }
        }
        if best_dir.is_none() && du.abs() > fb_score {
            let primary = if du >= 0.0 { u } else { [-u[0], -u[1]] };
            if step_supported(primary) {
                fb_score = du.abs();
                fb_dir = Some(primary);
            }
        }
    }
    best_dir.or(fb_dir).unwrap_or_else(|| {
        og_select_8way_move_wish(yaw_deg, desired_xy, vel, airborne, slow_mode, pl_accelerate)
    })
}

/// Exact OG `CIdealWorld::UpdateBotMovementAndAimControls` (`0x100ce580:1118-1635`)
/// 8-way yaw-relative steering and corner-braking controller without step probing.
pub fn og_select_8way_move_wish(
    yaw_deg: f32,
    desired_xy: [f32; 2],
    vel: [f32; 3],
    airborne: bool,
    slow_mode: bool,
    pl_accelerate: f32,
) -> [f32; 2] {
    og_select_8way_move_wish_with_step_probe(
        yaw_deg,
        desired_xy,
        vel,
        airborne,
        slow_mode,
        pl_accelerate,
        |_| true,
    )
}

/// Exact OG `CheckDistanceWithinSkillThreshold` (`0x100c55f0`) aim-ray cone check
/// called by `AICallback_S_CheckAttack` (`0x100c56c0`) on weapon fire event `0x16`.
///
/// Constants verified against `Bin/ShineEng.dll`:
/// - `0x10156368 = 64.0f`
/// - `0x10156644 = 128.0f`
/// - `0x1015a430 = 4_000_000.0f`
/// - `0x10159918 = 16_384.0f`
/// - `0x1015a428 = 2e-7`
pub fn og_check_attack_aim_hit(dist: f32, aim_dot: f32) -> bool {
    if dist < 64.0 {
        return true;
    }
    if dist < 128.0 && aim_dot > 0.0 {
        return true;
    }
    let dist_sq = (dist * dist).min(4_000_000.0);
    ((dist_sq - 16_384.0) * 2e-7_f32) < aim_dot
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
    let legacy = legacy_og_bugs_enabled();
    let dist = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
    let elektra_ammo = if legacy { ammo[5] } else { ammo[7] };
    let has = |idx: usize| {
        idx < 9
            && owned_weapons[idx]
            && match idx {
                7 => elektra_ammo > 0,
                8 => ammo[6] > 0,
                _ => ammo[idx] > 0,
            }
    };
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
        power += (elektra_ammo.min(30) * 4) as f32;
    }
    // Extra (8, mask 0x100)
    if has(8) {
        power += 100.0;
    }
    // Active-weapon bonus matching `0x100c11e0`.
    let active_bonus = match active_weapon {
        1 if has(1) => 50.0,
        2 if has(2) => 50.0,
        3 if has(3) => 80.0,
        4 if has(4) => 120.0,
        5 if has(5) => 120.0,
        6 if if legacy { has(5) } else { has(6) } => 100.0,
        7 if has(7) => 250.0,
        8 if has(8) => 100.0,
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
            BotItemPersona::Mario => (1.4, 40.0, 550.0, 0.008, 150.0, 150.0, 40.0),
            BotItemPersona::Lr300 => (1.5, 0.2, 550.0, 0.006, 20.0, 50.0, 12.0),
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
    has_valid_nav: bool,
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
        if legacy_og_bugs_enabled() {
            delta += (cand_fp + 1.0) * cand_pickup_score;
        }
        if cand_respawn_remaining > 5.0 {
            delta -= 1500.0;
        } else if cand_respawn_remaining > 0.0 {
            delta -= (cand_respawn_remaining + 5.0) * 100.0;
        }
        return delta;
    }

    let (dist_scale, hp_scale, direct_bonus, hop_scale, closer_bonus) = match persona {
        BotItemPersona::Baster => (0.015, 0.03, 500.0, 10.0, 130.0),
        BotItemPersona::Mario => (0.01, 0.03, 300.0, 5.0, 130.0),
        BotItemPersona::Ron => (0.012, 0.03, 500.0, 8.0, 100.0),
        BotItemPersona::Gregor => (0.005, 0.03, 200.0, 10.0, 150.0),
        BotItemPersona::Generic => (0.005, 0.1, 200.0, 10.0, 0.0),
        BotItemPersona::Lr300 => unreachable!(),
    };

    let eff_cur_goal = if cur_dist < 1000.0 { cur_goal_score } else { 0.0 };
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
    if has_valid_nav {
        base += if direct_path {
            direct_bonus
        } else {
            ((64 - remaining_nav_hops).max(0) as f32) * hop_scale
        };
    }

    match persona {
        BotItemPersona::Mario => -130.0,
        BotItemPersona::Generic => -2000.0 - base,
        BotItemPersona::Baster | BotItemPersona::Ron | BotItemPersona::Gregor => {
            if cand_dist < cur_dist {
                -(eff_cur_goal + closer_bonus)
            } else {
                -((cand_dist / (cur_dist + 1.0)) * eff_cur_goal + 130.0)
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
    has_any_owned_weapon: bool,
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
    let unarmed = if persona == BotItemPersona::Generic {
        !has_any_owned_weapon
    } else {
        !has_usable_weapon
    };
    if unarmed {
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
    pub own_flag_home: bool,
    pub bot_carries_enemy_flag: bool,
    pub has_usable_weapon: bool,
    pub bot_armor: i32,
    pub carrier_stuck_count: i32,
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

    // `AICallback_CTF_R_Main` (`0x10095f20:239-280`)
    if p.bot_carries_enemy_flag {
        if p.own_flag_carried && p.dist_to_own_flag < 1200.0 {
            if p.dist_to_own_flag > 400.0 {
                let d = p.dist_to_own_flag.min(1000.0);
                score -= (d - 400.0) * 2.0;
            }
        } else {
            // Suppress ALL items while running the enemy flag home (flag deltas follow below).
            score -= 32000.0;
            if (29..=30).contains(&p.item_id) {
                score -= ((p.bot_armor + 10) * 200) as f32;
            }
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
        // `AICallback_CTF_R_Carrier` (`0x100967d0:115-122`)
        CtfItemRole::Carrier => {
            score += (p.carrier_stuck_count * 400) as f32;
            if p.own_flag_home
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
        // `AICallback_CTF_R_FlagReturn` (`0x10097460:55-68`)
        CtfItemRole::FlagReturn => {
            if p.is_own_flag && p.is_dropped_flag {
                score += 14000.0;
            } else {
                score -= 700.0;
            }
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
    has_medipack: bool,
    has_any_owned_weapon: bool,
    item_dist: f32,
    enemy_dist: f32,
    dot_to_enemy: f32,
) -> f32 {
    fighting_evas_item_score_delta_for_persona(
        BotItemPersona::Generic,
        item_id,
        bot_hp,
        has_medipack,
        has_any_owned_weapon,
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
#[allow(clippy::too_many_arguments)]
pub fn fighting_evas_item_score_delta_for_persona(
    persona: BotItemPersona,
    item_id: u32,
    bot_hp: f32,
    has_medipack: bool,
    has_any_owned_weapon: bool,
    item_dist: f32,
    enemy_dist: f32,
    dot_to_enemy: f32,
    fp: f32,
) -> f32 {
    let mut score = -100.0;
    if enemy_dist > item_dist * 0.7 {
        return score;
    }
    score -= dot_to_enemy * 100.0;
    if !matches!(persona, BotItemPersona::Generic | BotItemPersona::Mario)
        && item_dist < 90_000.0
    {
        score += (fp + 1.0) * (300.0 - item_dist * 0.003_333_333_4) * 0.5;
    }
    match item_id {
        0 if !has_medipack => {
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
        0x0e..=0x12 | 0x14 | 0x16 | 0x19 if !has_any_owned_weapon => {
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
    let mut score = if persona == BotItemPersona::Generic {
        0.0
    } else {
        -(80.0 - current_enemy_hp) * 8.0
    };
    if persona == BotItemPersona::Mario && current_enemy_hp > 70.0 && item_id == 0x16 {
        if !has_usable_weapon {
            score += 200.0;
        }
        if !(owned_weapons[5] && ammo[5] > 0) {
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
            let cap = if persona == BotItemPersona::Ron {
                100
            } else if persona == BotItemPersona::Generic {
                75
            } else {
                50
            };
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
            if matches!(persona, BotItemPersona::Baster | BotItemPersona::Generic)
                && item_id == 0x10
            {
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
                    BotItemPersona::Gregor | BotItemPersona::Generic => 250.0,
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
    enemy_visible: bool,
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
    if enemy_visible {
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
    if let Some(hops) = hops_if_visible {
        score += (64i32 - i32::from(hops)).max(0) as f32 * 180.0;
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

/// Exact OG `AICallback_DOM_R_OWNER_DEFENDER` (`0x1009bee0:69-77`) item pickup penalty (`senttype == 6`).
pub const DOM_OWNER_DEFENDER_ITEM_PENALTY: f32 = -800.0;
/// Exact OG `AICallback_DOM_R_OWNER_DEFENDER` (`0x1009bee0:69-77`) walk penalty (`senttype == 2`).
pub const DOM_OWNER_DEFENDER_WALK_PENALTY: f32 = -900.0;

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
    bot_has_owned_weapons: bool,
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
            if !bot_has_owned_weapons {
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
/// `sent_type == 2` by `-200 + nav_stuck_count * 200`, and boosts `sent_type == 6` by
/// `nav_stuck_count * 400`.
pub fn ass_carrier_score_delta(sent_type: i32, sent_subtype: i32, nav_stuck_count: i32) -> f32 {
    match sent_type {
        1 => match sent_subtype {
            1 => -50.0,
            2..=4 => -700.0,
            _ => 0.0,
        },
        2 => -200.0 + (nav_stuck_count.saturating_mul(200)) as f32,
        6 => (nav_stuck_count.saturating_mul(400)) as f32,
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

/// Exact OG `ScoreWeaponRangeEffectiveness` (`0x100bf0a0`) piecewise linear range effectiveness
/// for weapons `0..=8`, used by per-bot `FightingPros` / `FightingDuel` target selectors.
pub fn score_weapon_range_effectiveness(weapon_id: usize, distance: f32) -> f32 {
    let d = distance.max(0.0);
    match weapon_id {
        0 => {
            if d >= 2000.0 {
                0.0
            } else if d > 1000.0 {
                (2000.0 - d) * 0.001
            } else {
                d * 0.001
            }
        }
        1 => {
            if d < 1000.0 {
                (1000.0 - d) * 0.001
            } else {
                0.0
            }
        }
        2 | 3 => {
            if d < 500.0 {
                (500.0 - d) * 0.002
            } else {
                0.0
            }
        }
        4 => {
            if d >= 1000.0 {
                1.0
            } else {
                d * 0.001
            }
        }
        5 => {
            if d >= 2500.0 {
                0.0
            } else if d > 500.0 {
                (2500.0 - d) * 0.0005
            } else {
                d * 0.002
            }
        }
        6 => {
            if d < 3000.0 {
                (3000.0 - d) * 0.00033
            } else {
                0.0
            }
        }
        7 => {
            if d >= 6000.0 {
                0.0
            } else if d <= 1000.0 {
                1.0
            } else {
                (6000.0 - d) * 0.0002
            }
        }
        8 => {
            if d >= 3000.0 {
                0.0
            } else if d > 1000.0 {
                (3000.0 - d) * 0.0005
            } else {
                d * 0.001
            }
        }
        _ => 0.0,
    }
}

/// Tactical combat sub-objective selected by `EvaluateBotFightingWeaponScores` (`0x100b9760`)
/// and per-bot `BotSelectCombatWeapons_*` (`0x10075d60`..`0x1008dd40`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CombatSubMode {
    /// `OB_FightingDuel` (`S_NewDuel`, profile slot 0)
    Duel,
    /// `OB_FightingPros` (`S_NewPros`, profile slot 1)
    Pros,
    /// `OB_FightingEvas` (`S_NewEvas`, profile slot 2)
    Evas,
}

/// Inputs for `evaluate_bot_combat_weapons_and_profiles`.
#[derive(Clone, Copy, Debug)]
pub struct CombatWeaponEvalInput {
    pub persona: BotItemPersona,
    pub health: f32,
    pub distance: f32,
    /// `bot.z - enemy.z` (`> 0` means bot holds high ground!).
    pub dz_bot_minus_enemy: f32,
    pub visible: bool,
    pub active_weapon: usize,
    pub owned_weapons: [bool; 9],
    /// Native ammo slots (`[1]=MG, [2]=SG, [3]=GL, [4]=Rifle, [5]=RL, [6]=HB/Sonic, [7]=Elektra`).
    pub ammo: [i32; 9],
    pub skill: u8,
    pub gravity: f32,
    pub sonic_shot_size: i32,
    pub pistol_hspread: i32,
    pub pistol_vspread: i32,
    pub shotgun_hspread: i32,
    pub shotgun_vspread: i32,
    pub max_lead_dist: f32,
}

/// Result of `evaluate_bot_combat_weapons_and_profiles`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CombatWeaponEvalResult {
    /// `[Duel, Pros, Evas]` tactical profile base scores.
    pub profile_scores: [f32; 3],
    /// `[Duel, Pros, Evas]` winning weapon IDs.
    pub profile_weapons: [usize; 3],
    pub selected_profile: CombatSubMode,
    pub selected_weapon: usize,
}

/// Exact OG `EvaluateBotFightingWeaponScores` (`0x100b9760`) and all 5 per-bot
/// `BotSelectCombatWeapons_*` (`0x10075d60` Baster, `0x1007c870` Mario,
/// `0x10082c40` Lr300, `0x100886f0` Ron, `0x1008dd40` Gregor) plus
/// `SelectBotFightingWeapon` (`0x100bbd70`) profile arbitration.
///
/// Preserves the intentional Elektra ID fix (`7` instead of Generic `100b9760`'s typo `6`;
/// all 5 per-bot evaluators already emit `7`).
pub fn evaluate_bot_combat_weapons_and_profiles(inp: &CombatWeaponEvalInput) -> CombatWeaponEvalResult {
    let d = inp.distance.max(0.0);
    let dz = inp.dz_bot_minus_enemy;
    let z_ratio = if d > 1e-4 { dz / d } else { 0.0 };
    let hp = inp.health;
    let s = inp.skill.min(9) as f32;
    let sonic_sz = inp.sonic_shot_size.max(1) as f32;
    let active_has_ammo = match inp.active_weapon {
        0 => true,
        8 => inp.ammo[6] > inp.sonic_shot_size,
        w if w < 9 => inp.ammo[w] > 0,
        _ => false,
    };
    let is_per_bot = inp.persona != BotItemPersona::Generic;
    let apply_hyst = |w: usize, vals: &mut [f32; 3], keep: [f32; 3], switch_pen: f32, sg_ok: bool| {
        if !is_per_bot || !inp.visible {
            return;
        }
        let holding_this = inp.active_weapon == w && (w != 2 || sg_ok);
        if holding_this {
            for i in 0..3 { vals[i] += keep[i]; }
        } else if inp.active_weapon != 0 && (inp.persona == BotItemPersona::Gregor || active_has_ammo) {
            for i in 0..3 { vals[i] -= switch_pen; }
        }
    };

    // Profile base scores: [Duel, Pros, Evas].
    let mut base = [0.0f32; 3];
    match inp.persona {
        BotItemPersona::Generic => {
            if d < 512.0 {
                if hp <= 50.0 { base[2] = 20.0; } else { base[1] = ((hp - 50.0) * 10.0 + 70.0).trunc(); }
            } else if d < 1024.0 {
                base[0] = 10.0;
                if hp < 20.0 { base[2] = 30.0; }
            } else if hp >= 20.0 {
                base[0] = 20.0;
            } else {
                base[2] = 40.0;
            }
        }
        BotItemPersona::Baster => {
            if d < 300.0 {
                base[1] = if hp <= 50.0 { base[2] = 25.0; 100.0 } else { 900.0 };
            } else if d < 1024.0 {
                base[0] = 10.0;
                if hp < 20.0 { base[2] = 35.0; }
            } else if hp >= 20.0 {
                base[0] = 20.0;
            } else {
                base[2] = 45.0;
            }
        }
        BotItemPersona::Mario => {
            if d < 512.0 {
                base[1] = if hp <= 30.0 { base[2] = 25.0; 180.0 } else { 1180.0 };
            } else if d < 1024.0 {
                base[0] = 10.0;
                base[1] = 80.0;
                if hp < 20.0 { base[2] = 35.0; }
            } else if hp >= 20.0 {
                base[0] = 20.0;
            } else {
                base[2] = 45.0;
            }
        }
        BotItemPersona::Lr300 => {
            if d < 200.0 {
                if hp <= 50.0 {
                    base[0] = 40.0;
                    base[1] = 100.0;
                    if hp < 30.0 { base[2] = 25.0; }
                } else {
                    base[1] = 800.0;
                }
            } else if d <= 512.0 || d >= 1024.0 {
                if hp >= 60.0 { base[0] = 60.0; } else { base[0] = 40.0; base[2] = 130.0; }
            } else {
                base[0] = 40.0;
                if hp < 60.0 { base[2] = ((60.0 - hp) * 3.0 + 35.0).trunc(); }
            }
        }
        BotItemPersona::Ron => {
            if d < 400.0 {
                base[1] = if hp <= 50.0 { base[2] = 25.0; 100.0 } else { 600.0 };
            } else if d < 1024.0 {
                base[0] = 10.0;
                if hp < 20.0 { base[2] = 35.0; }
            } else if hp >= 20.0 {
                base[0] = 20.0;
            } else {
                base[2] = 45.0;
            }
        }
        BotItemPersona::Gregor => {
            if d < 200.0 {
                base[1] = if hp <= 50.0 { base[2] = 25.0; 100.0 } else { 600.0 };
            } else if d <= 512.0 || d >= 1024.0 {
                if hp >= 20.0 { base[0] = 20.0; } else { base[2] = 45.0; }
            } else {
                base[0] = 10.0;
                if hp < 20.0 { base[2] = 35.0; }
            }
        }
    }
    if z_ratio > 0.0 {
        base[0] += 10.0;
        if inp.persona == BotItemPersona::Mario { base[1] += 40.0; }
    }
    if z_ratio > 0.5 {
        base[0] += if inp.persona == BotItemPersona::Ron { 40.0 } else { 10.0 };
        if inp.persona == BotItemPersona::Mario { base[1] += 35.0; }
    }
    if z_ratio > 0.7 {
        base[0] += if inp.persona == BotItemPersona::Ron { 110.0 } else { 10.0 };
        if inp.persona == BotItemPersona::Mario { base[1] += 25.0; }
    }

    let max_lead = inp.max_lead_dist.max(1.0);
    let pistol_base = if is_per_bot {
        if d <= max_lead {
            let denom = d * 4.0 * inp.pistol_hspread as f32 * inp.pistol_vspread as f32 * 0.00012207 + 1.0;
            let att = (2048.0 / denom).min(1.0);
            let f = 1.0 - d / max_lead;
            f * f * att * -2000.0 - 300.0
        } else {
            -10300.0
        }
    } else {
        -300.0
    };
    let mut best_s = if is_per_bot { [pistol_base; 3] } else { [-300.0, -500.0, -200.0] };
    let mut best_w = [0usize; 3];
    let mut consider = |w: usize, vals: [f32; 3], allow: [bool; 3]| {
        for i in 0..3 {
            if allow[i] && best_s[i] < base[i] + vals[i] {
                best_s[i] = base[i] + vals[i];
                best_w[i] = w;
            }
        }
    };

    // Rifle (4)
    if inp.owned_weapons[4] && inp.ammo[4] > 0 {
        let a = inp.ammo[4];
        let mut v = if inp.persona == BotItemPersona::Lr300 {
            if a > 2 { [145.0, 40.0, 85.0] } else { [120.0, 35.0, 75.0] }
        } else if a > 5 {
            [30.0, 20.0, 20.0]
        } else {
            [20.0, 15.0, 10.0]
        };
        if inp.persona == BotItemPersona::Lr300 {
            if d <= 512.0 {
                let pen = (550.0 - d) * (10.0 - s) * 0.1;
                for x in &mut v { *x -= pen; }
            } else {
                v[0] += (d.min(2000.0) - 512.0) * 0.2 + 90.0;
                v[1] += 12.0;
                v[2] += 10.0;
            }
            apply_hyst(4, &mut v, [700.0, 400.0, 500.0], 50.0, true);
        } else {
            if d > 512.0 { v[0] += 10.0; v[1] += 5.0; v[2] += 10.0; }
            if d > 1024.0 { v[0] += 20.0; }
            if d > 2048.0 { v[0] += 40.0; }
            apply_hyst(4, &mut v, [100.0; 3], 100.0, true);
        }
        consider(4, v, [true; 3]);
    }

    // Shotgun (2)
    if inp.owned_weapons[2] && inp.ammo[2] > 0 {
        let a = inp.ammo[2];
        if is_per_bot {
            let (sg_a, sg_b, keep, c_base, l_base, e_base) = match inp.persona {
                BotItemPersona::Baster => (75.0, 180.0, 100.0, 10.0, 5.0, 2.0),
                BotItemPersona::Mario => (80.0, 100.0, 180.0, 25.0, 15.0, 12.0),
                BotItemPersona::Lr300 => (30.0, 170.0, 100.0, 10.0, 5.0, 2.0),
                BotItemPersona::Ron => (80.0, 300.0, 120.0, 10.0, 5.0, 2.0),
                BotItemPersona::Gregor => (100.0, 400.0, 100.0, 10.0, 5.0, 2.0),
                BotItemPersona::Generic => unreachable!(),
            };
            let sg_base = if d <= max_lead {
                let denom = d * 4.0 * inp.shotgun_hspread as f32 * inp.shotgun_vspread as f32 * 0.00012207 + 1.0;
                let att = (2048.0 / denom).min(1.0);
                let f = 1.0 - d / max_lead;
                sg_a - (1.0 - f * f * att) * sg_b
            } else {
                -10000.0
            };
            let mut v = [
                sg_base + l_base,
                if a < 11 { sg_base + c_base } else { sg_base * 0.5 + c_base },
                sg_base + e_base,
            ];
            if d < 512.0 { v[1] += if inp.persona == BotItemPersona::Mario { 25.0 } else { 10.0 }; }
            if a > 10 { v[1] += 10.0; }
            if d < 256.0 {
                v[1] += if inp.persona == BotItemPersona::Mario { 90.0 } else { 30.0 };
                v[2] += 20.0;
                v[0] += 15.0;
            }
            if d < 160.0 {
                v[1] += if inp.persona == BotItemPersona::Mario { 130.0 } else { 30.0 };
            }
            if inp.persona == BotItemPersona::Mario && d < 100.0 { v[1] += 50.0; }
            apply_hyst(2, &mut v, [keep; 3], 100.0, sg_base > 0.0);
            consider(2, v, [true; 3]);
        } else {
            let mut c = if d < 1024.0 { 20.0 } else { 10.0 };
            if a > 10 { c += 10.0; }
            let (mut l, mut e) = (5.0, 2.0);
            if d < 512.0 { c += 30.0; l = 20.0; e = 22.0; }
            if d < 200.0 { c += 30.0; }
            consider(2, [l, c, e], [true; 3]);
        }
    }

    // Supersonic (8, shares ammo[6])
    if inp.owned_weapons[8] && inp.ammo[6] as f32 > sonic_sz {
        let a = inp.ammo[6] as f32;
        let (mut l, mut e) = if inp.persona == BotItemPersona::Gregor {
            let l0 = if a > sonic_sz * 3.0 { 300.0 } else { 200.0 };
            let mut e0 = if a > sonic_sz * 2.0 { 125.0 } else { 25.0 };
            if a > sonic_sz * 3.0 { e0 += 150.0; }
            (l0, e0)
        } else {
            let l0 = if a > sonic_sz * (if is_per_bot { 3.0 } else { 2.0 }) { 30.0 } else { 20.0 };
            let mut e0 = if a > sonic_sz * 2.0 { 35.0 } else { 25.0 };
            if a > sonic_sz * 3.0 { e0 += if is_per_bot { 15.0 } else { 10.0 }; }
            (l0, e0)
        };
        if inp.persona == BotItemPersona::Gregor {
            if d < 512.0 { l -= 130.0; }
            if d > 512.0 { l += 140.0; }
            if d > 1024.0 { l += 150.0; }
            if d > 2048.0 { l += 120.0; }
            if d < 256.0 { e -= 120.0; }
            if d > 256.0 { e += 140.0; }
            if d > 512.0 { e += 150.0; }
            if d > 1024.0 { e += 130.0; }
        } else if is_per_bot {
            if d < 512.0 { l -= 30.0; }
            if d > 512.0 { l += 40.0; }
            if d > 1024.0 { l += 50.0; }
            if d > 2048.0 { l += 20.0; }
            if d < 256.0 { e -= 20.0; }
            if d > 256.0 { e += 40.0; }
            if d > 512.0 { e += 50.0; }
            if d > 1024.0 { e += 30.0; }
        } else {
            if d < 512.0 { l -= 30.0; }
            if d > 512.0 { l += 30.0; }
            if d > 1024.0 { l += 30.0; }
            if d > 2048.0 { l += 30.0; }
            if d < 256.0 { e -= 20.0; }
            if d > 256.0 { e += 30.0; }
            if d > 512.0 { e += 30.0; }
            if d > 1024.0 { e += 30.0; }
        }
        let mut v = [l, 0.0, e];
        if matches!(inp.persona, BotItemPersona::Baster | BotItemPersona::Mario | BotItemPersona::Gregor) {
            apply_hyst(8, &mut v, [100.0; 3], 100.0, true);
        } else if inp.persona == BotItemPersona::Ron && inp.visible {
            if inp.active_weapon == 8 { v[2] += 100.0; }
            else if inp.active_weapon != 0 && active_has_ammo { v[2] -= 100.0; }
        }
        consider(8, v, [true, false, true]);
    }

    // Rocket Launcher (5)
    if inp.owned_weapons[5] && inp.ammo[5] > 0 {
        let a = inp.ammo[5];
        let mut v = match inp.persona {
            BotItemPersona::Baster if !inp.visible => [30.0, 40.0, 50.0],
            BotItemPersona::Gregor if !inp.visible => [80.0, 90.0, 50.0],
            BotItemPersona::Gregor => [25.0, 20.0, 25.0],
            BotItemPersona::Mario => [15.0, 70.0, 15.0],
            BotItemPersona::Lr300 => [15.0, 10.0, 35.0],
            _ => [15.0, 20.0, 25.0],
        };
        if is_per_bot {
            let z_adj = if z_ratio > 0.0 {
                z_ratio * if inp.persona == BotItemPersona::Mario { 70.0 } else { 50.0 }
            } else if z_ratio < -0.4 {
                if inp.persona == BotItemPersona::Mario { -100.0 } else { -150.0 }
            } else {
                0.0
            };
            if inp.persona == BotItemPersona::Lr300 {
                v[0] += z_adj; v[1] += z_adj * 0.7; v[2] += z_adj;
            } else {
                for x in &mut v { *x += z_adj; }
            }
            if a > 5 {
                v[0] += if inp.persona == BotItemPersona::Gregor { 35.0 } else { 15.0 };
                v[2] += 10.0;
                if inp.persona == BotItemPersona::Mario { v[1] += 45.0; } else { v[1] = 10.0; }
            }
            if d >= 150.0 {
                let t = d * 0.0025;
                let arc = (t * 400.0 - 0.5 * inp.gravity * t * t) - d * z_ratio;
                if d < 512.0 {
                    v[0] += arc + 15.0;
                    if arc <= 0.0 {
                        v[1] += arc + if inp.persona == BotItemPersona::Mario { 30.0 } else { 20.0 };
                    } else {
                        v[1] += if inp.persona == BotItemPersona::Mario { 80.0 } else { 20.0 };
                    }
                    v[2] += arc + if inp.persona == BotItemPersona::Lr300 { 70.0 } else { 50.0 };
                } else if d >= 1024.0 {
                    v[0] -= 100.0;
                    v[1] -= if inp.persona == BotItemPersona::Mario { 60.0 } else { 100.0 };
                    v[2] -= 100.0;
                } else if arc > 0.0 {
                    v[0] += 10.0;
                    v[2] += if inp.persona == BotItemPersona::Lr300 { 40.0 } else { 20.0 };
                }
            } else {
                v[0] -= 30.0;
                v[1] -= if inp.persona == BotItemPersona::Mario { 40.0 } else { 30.0 };
                v[2] += if inp.persona == BotItemPersona::Lr300 { 15.0 } else { 5.0 };
            }
            let sw = match inp.persona {
                BotItemPersona::Baster => 30.0,
                BotItemPersona::Ron => 50.0,
                BotItemPersona::Mario => 70.0,
                BotItemPersona::Lr300 => 80.0,
                BotItemPersona::Gregor => 300.0,
                BotItemPersona::Generic => 0.0,
            };
            apply_hyst(5, &mut v, [300.0; 3], sw, true);
        } else {
            let mut z = 0.0;
            if z_ratio > 0.0 { z += 10.0; }
            if z_ratio > 0.5 { z += 10.0; }
            if z_ratio > 0.7 { z += 10.0; }
            v = [z + 15.0, z + 20.0, z + 15.0];
            if a > 5 { v[0] += 15.0; v[2] += 5.0; v[1] = 10.0; }
            if d < 150.0 { v[0] -= 30.0; v[1] -= 30.0; }
            else if d < 512.0 { v[0] += 30.0; v[1] += 30.0; v[2] += 50.0; }
            else if d < 1024.0 { v[0] += 10.0; v[2] += 20.0; }
            else { v[0] -= 20.0; }
        }
        consider(5, v, [true; 3]);
    }

    // Grenade Launcher (3)
    if inp.owned_weapons[3] && inp.ammo[3] > 0 && (inp.persona != BotItemPersona::Baster || d < 1024.0) {
        let a = inp.ammo[3];
        let mut z = 0.0;
        if z_ratio < 0.0 {
            if inp.persona == BotItemPersona::Baster {
                z = z_ratio * 0.5 - 10.0;
                if d > 150.0 { z -= d * 15.0; }
            } else {
                z = if d > 200.0 { -30.0 } else { -10.0 };
            }
        }
        if z_ratio > 0.0 { z += if inp.persona == BotItemPersona::Lr300 { 10.0 } else { 30.0 }; }
        if z_ratio > 0.5 { z += if inp.persona == BotItemPersona::Lr300 { 25.0 } else { 45.0 }; }
        if z_ratio > 0.7 { z += if inp.persona == BotItemPersona::Lr300 { 20.0 } else { 40.0 }; }
        let mut v = match inp.persona {
            BotItemPersona::Baster if !inp.visible => [75.0 + z, 20.0 + z, 185.0 + z],
            BotItemPersona::Baster => [35.0 + z, 10.0 + z, 95.0 + z],
            BotItemPersona::Gregor if !inp.visible => [35.0 + z, 10.0 + z, 95.0 + z],
            _ => [15.0 + z, z, 45.0 + z],
        };
        if a > 5 { v[0] += 10.0; v[2] += 20.0; }
        if d < 256.0 { v[0] += 10.0; v[2] += if inp.persona == BotItemPersona::Lr300 { 55.0 } else { 75.0 }; }
        else if d < 512.0 { v[2] += 15.0; }
        else if d < 1024.0 { v[0] -= 10.0; }
        else if inp.persona == BotItemPersona::Lr300 { v[0] -= 200.0; v[2] -= 150.0; }
        else { v[0] -= 20.0; v[2] -= 15.0; }
        let (keep, sw) = match inp.persona {
            BotItemPersona::Baster => (300.0, 100.0),
            BotItemPersona::Lr300 => (100.0, 100.0),
            BotItemPersona::Ron => (150.0, 200.0),
            BotItemPersona::Mario | BotItemPersona::Gregor => (100.0, 200.0),
            BotItemPersona::Generic => (0.0, 0.0),
        };
        apply_hyst(3, &mut v, [keep; 3], sw, true);
        consider(3, v, [true; 3]);
    }

    // Machinegun (1)
    if inp.owned_weapons[1] && inp.ammo[1] > 0 {
        let a = inp.ammo[1];
        let mut v = match inp.persona {
            BotItemPersona::Mario => if a > 15 { [20.0, 110.0, 5.0] } else { [15.0, 90.0, 5.0] },
            BotItemPersona::Lr300 => if a > 15 { [20.0, 50.0, 35.0] } else { [15.0, 40.0, 35.0] },
            _ => if a > 15 { [20.0, 50.0, 5.0] } else { [15.0, 40.0, 5.0] },
        };
        if a > 50 {
            v[0] += 15.0;
            v[1] += if inp.persona == BotItemPersona::Mario { 40.0 } else { 20.0 };
        }
        if d < 256.0 {
            v[0] += 20.0;
            v[1] += if inp.persona == BotItemPersona::Mario { 70.0 } else { 20.0 };
        } else if d < 512.0 {
            v[0] += 10.0;
            v[1] += if inp.persona == BotItemPersona::Mario { 40.0 } else { 10.0 };
        }
        let (keep, sw) = match inp.persona {
            BotItemPersona::Baster => ([200.0; 3], 80.0),
            BotItemPersona::Mario => ([200.0; 3], 200.0),
            BotItemPersona::Lr300 => ([170.0, 270.0, 200.0], 80.0),
            BotItemPersona::Ron => ([200.0, 300.0, 200.0], 50.0),
            BotItemPersona::Gregor => ([300.0; 3], 200.0),
            BotItemPersona::Generic => ([0.0; 3], 0.0),
        };
        apply_hyst(1, &mut v, keep, sw, true);
        consider(1, v, [true; 3]);
    }

    // Hyperblaster (6)
    if inp.owned_weapons[6] && inp.ammo[6] > 0 {
        let a = inp.ammo[6];
        let mut v = match inp.persona {
            BotItemPersona::Mario => if a > 15 { [30.0, 110.0, 10.0] } else { [15.0, 80.0, 5.0] },
            BotItemPersona::Lr300 => if a > 5 { [40.0, 30.0, 50.0] } else { [15.0, 10.0, 15.0] },
            _ => if a > 5 { [30.0, 20.0, 10.0] } else { [15.0, 10.0, 5.0] },
        };
        if a > 50 {
            v[0] += 10.0;
            v[1] += if inp.persona == BotItemPersona::Mario { 50.0 } else { 5.0 };
            v[2] += 25.0;
        }
        if a > 100 {
            v[0] += 10.0;
            v[1] += if inp.persona == BotItemPersona::Mario { 25.0 } else { 5.0 };
        }
        if d < 256.0 {
            v[0] += 20.0;
            v[1] += if inp.persona == BotItemPersona::Mario { 100.0 } else { 20.0 };
            v[2] += 15.0;
        } else if d < 512.0 {
            v[0] += if is_per_bot { -10.0 } else { 10.0 };
            v[1] += if inp.persona == BotItemPersona::Mario { 70.0 } else { 10.0 };
            v[2] += 25.0;
        }
        let (keep, sw) = match inp.persona {
            BotItemPersona::Baster | BotItemPersona::Gregor => (200.0, 200.0),
            BotItemPersona::Mario => (200.0, 100.0),
            BotItemPersona::Lr300 => (200.0, 70.0),
            BotItemPersona::Ron => (400.0, 40.0),
            BotItemPersona::Generic => (0.0, 0.0),
        };
        apply_hyst(6, &mut v, [keep; 3], sw, true);
        consider(6, v, [true; 3]);
    }

    // Elektra (7): fixed OG Generic typo (`6` -> `7`); all 5 per-bot evaluators already emit `7`.
    if inp.owned_weapons[7] && inp.ammo[7] > 0 {
        let a = inp.ammo[7];
        let mut v = match inp.persona {
            BotItemPersona::Mario => if a > 15 { [50.0, 120.0, 15.0] } else { [25.0, 90.0, 15.0] },
            BotItemPersona::Lr300 => if a > 15 { [110.0, 70.0, 45.0] } else { [75.0, 50.0, 45.0] },
            _ => if a > 15 { [40.0, 80.0, 15.0] } else { [25.0, 60.0, 15.0] },
        };
        if a > 50 {
            v[0] += if inp.persona == BotItemPersona::Mario { 75.0 } else { 15.0 };
            v[1] += if inp.persona == BotItemPersona::Mario { 50.0 } else { 30.0 };
        }
        if inp.persona == BotItemPersona::Lr300 {
            if d < 512.0 { v[0] += 200.0; }
        } else if d < 256.0 {
            v[0] += if inp.persona == BotItemPersona::Mario { 80.0 } else { 20.0 };
            v[1] += if inp.persona == BotItemPersona::Mario { 120.0 } else { 20.0 };
        } else if d < 512.0 {
            v[0] += if inp.persona == BotItemPersona::Mario { 40.0 } else { 10.0 };
            v[1] += if inp.persona == BotItemPersona::Mario { 60.0 } else { 10.0 };
        }
        let (keep, sw) = match inp.persona {
            BotItemPersona::Baster => (200.0, 50.0),
            BotItemPersona::Mario => (350.0, 40.0),
            BotItemPersona::Lr300 => (500.0, 50.0),
            BotItemPersona::Ron => (300.0, 20.0),
            BotItemPersona::Gregor => (200.0, 200.0),
            BotItemPersona::Generic => (0.0, 0.0),
        };
        apply_hyst(7, &mut v, [keep; 3], sw, true);
        let elektra_id = if legacy_og_bugs_enabled() && inp.persona == BotItemPersona::Generic {
            6
        } else {
            7
        };
        consider(elektra_id, v, [true; 3]);
    }

    // Exact OG `SelectBotFightingWeapon` (`0x100bbd70`): start from Pros (slot 1),
    // prefer Duel (slot 0) if base[1] < base[0], then Evas (slot 2) if best < base[2].
    let mut selected_profile = CombatSubMode::Pros;
    let mut selected_weapon = best_w[1];
    let mut win_score = base[1];
    if win_score < base[0] {
        selected_profile = CombatSubMode::Duel;
        selected_weapon = best_w[0];
        win_score = base[0];
    }
    if win_score < base[2] {
        selected_profile = CombatSubMode::Evas;
        selected_weapon = best_w[2];
    }
    CombatWeaponEvalResult {
        profile_scores: base,
        profile_weapons: best_w,
        selected_profile,
        selected_weapon,
    }
}

/// Exact OG `*_Fighting_Control_Think` (`0x100bbfc0` Generic + 5 per-bot overrides
/// `0x10075120`, `0x1007aec0`, `0x10081360`, `0x10087ac0`, `0x1008d0f0`) initial target score.
pub fn fighting_control_think_enemy_score(
    persona: BotItemPersona,
    enemy_hp: f32,
    enemy_visible: bool,
    dist_sq: f32,
    is_bot_target: bool,
    skill_d1: u8,
) -> f32 {
    let d1 = skill_d1.min(9) as f32;
    if persona == BotItemPersona::Generic {
        let term = d1 * 75.0 - 100.0;
        return if is_bot_target { -term } else { term };
    }
    let (dead_pen, low_mul, close_r, close_scale, d1_mul) = match persona {
        BotItemPersona::Baster => (-200.0, 8.0, 400.0, 0.0025, 19.0),
        BotItemPersona::Mario => (-300.0, 12.0, 400.0, 0.0025, 29.0),
        BotItemPersona::Lr300 => (-200.0, 8.0, 400.0, 0.0025, 17.0),
        BotItemPersona::Ron => (-250.0, 18.0, 300.0, 1.0 / 300.0, 25.0),
        BotItemPersona::Gregor => (-250.0, 18.0, 300.0, 1.3 / 300.0, 12.0),
        BotItemPersona::Generic => unreachable!(),
    };
    let mut s = 0.0f32;
    if enemy_hp <= 0.0 {
        s += dead_pen;
    } else if enemy_hp <= 25.0 {
        s += (30.0 - enemy_hp) * low_mul;
    }
    if enemy_visible && enemy_hp > 0.0 {
        s += 100.0;
    }
    if dist_sq <= close_r * close_r {
        s += 400.0 - dist_sq * close_scale;
    }
    let d1_term = d1 * d1_mul - 100.0;
    s + if is_bot_target { -d1_term } else { d1_term }
}

/// Exact OG range/visibility validity checks for `FightingEvas_Check` (`0x100bc3d0`),
/// `FightingPros_Check` (`0x100bd240`), and `FightingDuel_Check` (`0x100be3f0`).
pub fn check_combat_submode_valid(
    mode: CombatSubMode,
    start_dist: f32,
    dist: f32,
    enemy_visible: bool,
    unseen_sec: f32,
) -> bool {
    let r = start_dist.max(100.0);
    match mode {
        CombatSubMode::Evas => {
            (enemy_visible || unseen_sec <= 5.0)
                && dist >= 0.5 * r
                && dist <= (5.4 * r).max(500.0)
        }
        CombatSubMode::Pros => {
            (enemy_visible || unseen_sec <= 30.0)
                && dist <= 5.4 * r
                && (dist >= 0.25 * r || r - dist <= 280.0)
        }
        CombatSubMode::Duel => {
            (enemy_visible || unseen_sec <= 1.5) && dist >= 0.5 * r && dist <= 1.8 * r
        }
    }
}

/// Exact OG `*_FightingEvas_GetTargetsFild` (`0x100bc760` Generic + 5 per-bot overrides
/// `0x100772a0`, `0x1007dde0`, `0x10084130`, `0x10089b60`, `0x1008f240`).
pub fn select_fighting_evas_waypoint(
    persona: BotItemPersona,
    graph: &[PatrolPoint],
    bot_pos: [f32; 3],
    bot_in_water: bool,
    enemy_pos: [f32; 3],
    other_enemies: &[[f32; 3]],
) -> Option<[f32; 3]> {
    use std::collections::{HashMap, VecDeque};
    if graph.is_empty() {
        return None;
    }
    let nearest = |p: [f32; 3]| -> usize {
        graph.iter().enumerate().min_by(|(_, a), (_, b)| {
            let da = (a.origin[0] - p[0]).powi(2) + (a.origin[1] - p[1]).powi(2) + (a.origin[2] - p[2]).powi(2);
            let db = (b.origin[0] - p[0]).powi(2) + (b.origin[1] - p[1]).powi(2) + (b.origin[2] - p[2]).powi(2);
            da.total_cmp(&db)
        }).map(|(i, _)| i).unwrap_or(0)
    };
    let bfs_hops = |start: usize, max_hops: usize| -> HashMap<usize, usize> {
        let mut hops = HashMap::new();
        let mut q = VecDeque::new();
        hops.insert(start, 0);
        q.push_back(start);
        while let Some(u) = q.pop_front() {
            let d = hops[&u];
            if d >= max_hops { continue; }
            for &v in &graph[u].neighbors {
                if hops.len() >= 256 { break; }
                if v < graph.len() && !hops.contains_key(&v) {
                    hops.insert(v, d + 1);
                    q.push_back(v);
                }
            }
        }
        hops
    };
    let bot_max_hops = match persona {
        BotItemPersona::Baster | BotItemPersona::Mario | BotItemPersona::Lr300 => 32,
        BotItemPersona::Ron | BotItemPersona::Gregor => 12,
        BotItemPersona::Generic => 24,
    };
    let bot_hops = bfs_hops(nearest(bot_pos), bot_max_hops);
    let enemy_hops = bfs_hops(nearest(enemy_pos), 12);
    let e_pos = [enemy_pos[0], enemy_pos[1], enemy_pos[2] + 30.0];
    let base_d2 = (bot_pos[0] - e_pos[0]).powi(2) + (bot_pos[1] - e_pos[1]).powi(2) + (bot_pos[2] - e_pos[2]).powi(2) + 1000.0;
    let mut best: Option<(f32, usize)> = None;
    for (&idx, &bh) in &bot_hops {
        let node = &graph[idx];
        let dx = node.origin[0] - e_pos[0];
        let dy = node.origin[1] - e_pos[1];
        let dz = node.origin[2] - e_pos[2];
        let d2 = dx * dx + dy * dy + dz * dz;
        let mut score = bh as f32 * 10.0;
        let mut r = (d2 / base_d2 - 1.0).min(20.0);
        if r < 0.0 { r *= 20.0; }
        score += r * 10.0;
        score += enemy_hops.get(&idx).map_or(200.0, |&eh| eh as f32 * 5.0);
        if bot_in_water && node.origin[2] > bot_pos[2] + 40.0 {
            score += (node.origin[2] - (bot_pos[2] + 40.0)).min(256.0) * 1.2;
        }
        if persona != BotItemPersona::Gregor && (node.has_trigger_hurt || node.has_water) {
            score -= 450.0;
        }
        score += ((node.origin[2] - bot_pos[2]) * 0.3).clamp(-512.0, 512.0);
        score += (256.0 - node.env_point_count.min(256) as f32) + (8.0 - node.neighbors.len() as f32) * 10.0;
        if node.ground_class.is_some() {
            score += if persona == BotItemPersona::Lr300 { 800.0 } else { -500.0 };
        }
        if !matches!(persona, BotItemPersona::Generic | BotItemPersona::Gregor) && node.poi_type == 7 {
            score -= 1000.0;
        }
        if persona == BotItemPersona::Lr300 {
            for oe in other_enemies {
                let ox = node.origin[0] - oe[0];
                let oy = node.origin[1] - oe[1];
                let oz = node.origin[2] - oe[2];
                if ox.abs() <= 1024.0 && oy.abs() <= 1024.0 && oz.abs() <= 1024.0 {
                    let od2 = ox * ox + oy * oy + oz * oz;
                    if od2 <= 1_048_576.0 {
                        score -= 1024.0 - od2.sqrt();
                    }
                }
            }
        }
        score += d2.sqrt() * 0.04 + dz * 0.05;
        if best.is_none_or(|(bs, _)| score > bs) {
            best = Some((score, idx));
        }
    }
    best.map(|(_, idx)| graph[idx].origin)
}

/// Exact OG `*_FightingDuel_GetTargetsFild` (`0x100be8f0` Generic + 5 per-bot overrides
/// `0x10077fc0`, `0x1007e710`, `0x10084e90`, `0x1008a590`, `0x1008ff10`).
pub fn select_fighting_duel_waypoint(
    persona: BotItemPersona,
    graph: &[PatrolPoint],
    bot_pos: [f32; 3],
    bot_in_water: bool,
    enemy_pos: [f32; 3],
    enemy_forward: [f32; 3],
    active_weapon: usize,
) -> Option<[f32; 3]> {
    use std::collections::{HashMap, VecDeque};
    if graph.is_empty() {
        return None;
    }
    let nearest = |p: [f32; 3]| -> usize {
        graph.iter().enumerate().min_by(|(_, a), (_, b)| {
            let da = (a.origin[0] - p[0]).powi(2) + (a.origin[1] - p[1]).powi(2) + (a.origin[2] - p[2]).powi(2);
            let db = (b.origin[0] - p[0]).powi(2) + (b.origin[1] - p[1]).powi(2) + (b.origin[2] - p[2]).powi(2);
            da.total_cmp(&db)
        }).map(|(i, _)| i).unwrap_or(0)
    };
    let bot_node = nearest(bot_pos);
    let max_hops = if matches!(persona, BotItemPersona::Baster | BotItemPersona::Mario) { 32 } else { 10 };
    let mut hops = HashMap::new();
    let mut q = VecDeque::new();
    hops.insert(bot_node, 0usize);
    q.push_back(bot_node);
    while let Some(u) = q.pop_front() {
        let d = hops[&u];
        if d >= max_hops { continue; }
        for &v in &graph[u].neighbors {
            if hops.len() >= 256 { break; }
            if v < graph.len() && !hops.contains_key(&v) {
                hops.insert(v, d + 1);
                q.push_back(v);
            }
        }
    }
    let e_z = enemy_pos[2] + 30.0;
    let be = [enemy_pos[0] - bot_pos[0], e_z - bot_pos[2], enemy_pos[1] - bot_pos[1]];
    let be_v = [enemy_pos[0] - bot_pos[0], enemy_pos[1] - bot_pos[1], e_z - bot_pos[2]];
    let _ = be;
    let d_be = (be_v[0] * be_v[0] + be_v[1] * be_v[1] + be_v[2] * be_v[2]).sqrt();
    let dir_be = if d_be > 1e-4 { [be_v[0] / d_be, be_v[1] / d_be, be_v[2] / d_be] } else { [1.0, 0.0, 0.0] };
    let use_wep_range = matches!(
        persona,
        BotItemPersona::Baster | BotItemPersona::Lr300 | BotItemPersona::Ron | BotItemPersona::Gregor
    );
    let mut best: Option<(f32, usize)> = None;
    for &idx in hops.keys() {
        let node = &graph[idx];
        let mut score = if idx == bot_node { -180.0 } else { 0.0 };
        let dz_e = e_z - node.origin[2];
        if dz_e < 0.0 {
            score += dz_e.min(512.0) * 0.2;
        }
        if node.has_trigger_hurt || node.has_water {
            score -= 450.0;
        }
        if bot_in_water && node.origin[2] > bot_pos[2] + 40.0 {
            score += (node.origin[2] - (bot_pos[2] + 40.0)).min(256.0) * 0.5;
        }
        let ev = [enemy_pos[0] - node.origin[0], enemy_pos[1] - node.origin[1], e_z - node.origin[2]];
        let d_ev = (ev[0] * ev[0] + ev[1] * ev[1] + ev[2] * ev[2]).sqrt();
        if d_be < 400.0 && d_ev > 1e-4 {
            let dot_e = (enemy_forward[0] * ev[0] + enemy_forward[1] * ev[1] + enemy_forward[2] * ev[2]) / d_ev;
            score += (1.0 - dot_e) * 100.0;
        }
        let bv = [node.origin[0] - bot_pos[0], node.origin[1] - bot_pos[1], node.origin[2] - bot_pos[2]];
        let d_bv = (bv[0] * bv[0] + bv[1] * bv[1] + bv[2] * bv[2]).sqrt();
        if d_bv > 1e-4 {
            let dot_b = (bv[0] * dir_be[0] + bv[1] * dir_be[1] + bv[2] * dir_be[2]) / d_bv;
            let perp = (1.0 - dot_b * dot_b).max(0.0);
            score += perp * 100.0;
            if d_bv < 1000.0 {
                if d_bv > 300.0 {
                    score += (1000.0 - d_bv) * perp * 0.2;
                } else {
                    score += d_bv * perp * 0.5;
                }
            }
        }
        if persona != BotItemPersona::Generic && node.poi_type == 7 {
            score -= 1000.0;
        }
        if use_wep_range {
            score += score_weapon_range_effectiveness(active_weapon, d_ev) * 200.0;
        }
        if best.is_none_or(|(bs, _)| score > bs) {
            best = Some((score, idx));
        }
    }
    best.map(|(_, idx)| graph[idx].origin)
}

/// Per-bot `*_FightingPros_GetTargetsFild` (`0x100bd5e0` Generic + 5 per-bot overrides
/// `0x100778b0`, `0x1007e2b0`, `0x10084930`, `0x1008a030`, `0x1008f840`).
#[allow(clippy::too_many_arguments)]
pub fn select_fighting_pros_waypoint_for_persona(
    persona: BotItemPersona,
    graph: &[PatrolPoint],
    bot_pos: [f32; 3],
    bot_in_water: bool,
    enemy_pos: [f32; 3],
    enemy_forward: [f32; 3],
    active_weapon: usize,
    params: &FightingProsParams,
) -> Option<[f32; 3]> {
    if persona == BotItemPersona::Generic {
        return select_fighting_pros_waypoint(graph, bot_pos, bot_in_water, enemy_pos, enemy_forward, params);
    }
    use std::collections::{HashMap, VecDeque};
    if graph.is_empty() {
        return None;
    }
    let nearest = |p: [f32; 3]| -> usize {
        graph.iter().enumerate().min_by(|(_, a), (_, b)| {
            let da = (a.origin[0] - p[0]).powi(2) + (a.origin[1] - p[1]).powi(2) + (a.origin[2] - p[2]).powi(2);
            let db = (b.origin[0] - p[0]).powi(2) + (b.origin[1] - p[1]).powi(2) + (b.origin[2] - p[2]).powi(2);
            da.total_cmp(&db)
        }).map(|(i, _)| i).unwrap_or(0)
    };
    let bfs_hops = |start: usize, max_hops: usize| -> HashMap<usize, usize> {
        let mut hops = HashMap::new();
        let mut q = VecDeque::new();
        hops.insert(start, 0);
        q.push_back(start);
        while let Some(u) = q.pop_front() {
            let d = hops[&u];
            if d >= max_hops { continue; }
            for &v in &graph[u].neighbors {
                if hops.len() >= 256 { break; }
                if v < graph.len() && !hops.contains_key(&v) {
                    hops.insert(v, d + 1);
                    q.push_back(v);
                }
            }
        }
        hops
    };
    let bot_max_hops = if matches!(persona, BotItemPersona::Baster | BotItemPersona::Mario) { 32 } else { 12 };
    let bot_hops = bfs_hops(nearest(bot_pos), bot_max_hops);
    let enemy_hops = bfs_hops(nearest(enemy_pos), 12);
    let bot_enemy_d2 = (bot_pos[0] - enemy_pos[0]).powi(2)
        + (bot_pos[1] - enemy_pos[1]).powi(2)
        + (bot_pos[2] - enemy_pos[2]).powi(2);
    let use_wep_range = matches!(
        persona,
        BotItemPersona::Baster | BotItemPersona::Lr300 | BotItemPersona::Ron | BotItemPersona::Gregor
    );
    let mut best: Option<(f32, usize)> = None;
    for &idx in bot_hops.keys() {
        let node = &graph[idx];
        let dx = node.origin[0] - enemy_pos[0];
        let dy = node.origin[1] - enemy_pos[1];
        let dz = node.origin[2] - enemy_pos[2];
        let d2 = dx * dx + dy * dy + dz * dz;
        let denom = d2.max(10_000.0) + 10_000.0;
        let mut score = (bot_enemy_d2 / denom).min(20.0) * params.counter_weight;
        score += match enemy_hops.get(&idx) {
            Some(&eh) => match persona {
                BotItemPersona::Baster | BotItemPersona::Ron | BotItemPersona::Gregor => (4.0 - eh as f32) * 50.0,
                BotItemPersona::Mario => (20.0 - eh as f32) * 10.0,
                BotItemPersona::Lr300 => 12.0 - eh as f32 * 10.0,
                BotItemPersona::Generic => (32.0 - eh as f32) * 10.0,
            },
            None => -400.0,
        };
        if bot_in_water && node.origin[2] > bot_pos[2] + 40.0 {
            let rise = (node.origin[2] - (bot_pos[2] + 40.0)).min(params.max_water_delta_z);
            score += rise * params.water_z_factor;
        }
        if node.has_trigger_hurt {
            score -= 450.0;
        }
        if node.poi_type == 7 {
            score -= 1000.0;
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
            score += (1.0 - dot) * params.forward_dot_factor;
            if use_wep_range {
                score += (1.0 - dot * dot).max(0.0).powi(4) * params.strafe_factor;
            }
        }
        if use_wep_range {
            score += score_weapon_range_effectiveness(active_weapon, d) * 200.0;
        }
        if best.is_none_or(|(bs, _)| score > bs) {
            best = Some((score, idx));
        }
    }
    best.map(|(_, idx)| graph[idx].origin)
}

/// Exact OG `C_EnemyState` (`0x100a4ba0` / `0x100a50e0` / `0x100a5210`) skill-tiered
/// belief update cadence (seconds, distance threshold).
pub fn enemy_state_update_cadence(skill: u8) -> (f32, f32) {
    match skill.min(9) {
        0..=1 => (2.5, 96.0),
        2..=3 => (1.6, 64.0),
        4..=5 => (0.8, 48.0),
        6..=7 => (0.4, 32.0),
        _ => (0.2, 20.0),
    }
}

/// Exact OG `TryRecordEnemyEventPosition` (`0x100c4a90`, called by `S_UpdateEnemy` `0x100c4c40`):
/// returns `true` when the bot perceives an unseen enemy sound/event.
pub fn try_record_enemy_event_position(skill_d1: u8, rand_unit: f32) -> bool {
    let threshold = 9.5 - skill_d1.min(9) as f32 * 0.8;
    rand_unit * 10.0 > threshold
}

/// Exact OG `CheckDistanceWithinSkillThreshold` (`0x100c55f0`, called by `S_CheckAttack` `0x100c56c0`):
/// returns `true` when an incoming attack from `(dist, dot)` triggers awareness.
pub fn check_attack_awareness(dist: f32, dot: f32) -> bool {
    if dist < 64.0 {
        return true;
    }
    if dist < 128.0 && dot > 0.0 {
        return true;
    }
    let d2 = (dist * dist).min(4_000_000.0);
    dot > (d2 - 16_384.0) * 2e-7
}

/// Exact OG `AICallback_C_NearstItems` (`0x100a57d0`) probabilistic skip when `fail_count >= 3`:
/// `p_skip = 0.4` if `dt >= 20.0`, else `0.4 + dt * 0.02`.
pub fn nearest_items_fail_skip_prob(fail_count: i8, time_since_visit: f32) -> f32 {
    if fail_count < 3 {
        return 0.0;
    }
    if time_since_visit >= 20.0 {
        0.4
    } else {
        (0.4 + time_since_visit.max(0.0) * 0.02).clamp(0.4, 0.8)
    }
}

/// Exact OG `AICallback_FindItem_event_entry` (`0x100b86b0`, event `0x1d/0x02`) priority factor
/// for a newly spotted item.
pub fn find_item_event_new_item_fp(
    visible_waypoint_count: usize,
    bot_z: f32,
    rp_z: f32,
    hops_if_reachable: Option<f32>,
    in_close_ground_band: bool,
) -> f32 {
    let mut urge = visible_waypoint_count.min(256) as f32 * (1.0 / 48.0);
    if urge > 1.0 {
        urge = (urge - 1.0) * 0.4 + 1.0;
    }
    if urge > 2.0 {
        urge = (urge - 2.0) * 0.4 + 2.0;
    }
    let mut fp = if let Some(hops) = hops_if_reachable {
        (64.0 - hops.clamp(0.0, 64.0)).sqrt() * 8.0 * urge * 0.03
    } else {
        let mut v = -(1.0 - urge * 0.4);
        let low = bot_z - 100.0;
        if rp_z < low {
            v += (low - rp_z).min(1000.0) * (2.0 - urge * 0.8) * 0.005;
        }
        v
    };
    if in_close_ground_band {
        fp *= 5.0;
    }
    fp
}

/// Waypoint-graph enemy position prediction mirroring OG `AICallback_C_EnemyPredict`
/// (`0x100adea0` / `0x100aeb20` / `0x100af010`).
/// Walks up to `min(steps, 32)` steps of `0.6s` along the waypoint graph favoring alignment
/// with `velocity`, unvisited nodes (`+12.0`), distance (`+0.015 * dist`), and avoiding the
/// 4 most recently visited nodes weighted `[0.5, 1.0, 0.75, 0.5] * 0.001`.
pub fn predict_enemy_position(
    graph: &[PatrolPoint],
    start_pos: [f32; 3],
    velocity: [f32; 3],
    horizon_sec: f32,
    skill_d1: u8,
    min_pause: f32,
) -> [f32; 3] {
    if graph.is_empty() || horizon_sec <= 0.0 {
        return start_pos;
    }
    let max_steps = ((horizon_sec / 0.6).ceil() as usize)
        .min((4 + skill_d1.min(9) as usize * 3).min(32));
    if max_steps == 0 || min_pause < 0.0 {
        return start_pos;
    }
    let mut cur = graph.iter().enumerate().min_by(|(_, a), (_, b)| {
        let da = (a.origin[0] - start_pos[0]).powi(2) + (a.origin[1] - start_pos[1]).powi(2) + (a.origin[2] - start_pos[2]).powi(2);
        let db = (b.origin[0] - start_pos[0]).powi(2) + (b.origin[1] - start_pos[1]).powi(2) + (b.origin[2] - start_pos[2]).powi(2);
        da.total_cmp(&db)
    }).map(|(i, _)| i).unwrap_or(0);
    let mut vel = velocity;
    let mut recent = [usize::MAX; 4];
    recent[0] = cur;
    let weights = [0.5f32, 1.0, 0.75, 0.5];
    for step in 0..max_steps {
        let vlen = (vel[0] * vel[0] + vel[1] * vel[1] + vel[2] * vel[2]).sqrt();
        if vlen < 1.0 {
            break;
        }
        let vn = [vel[0] / vlen, vel[1] / vlen, vel[2] / vlen];
        let origin = graph[cur].origin;
        let next = graph[cur].neighbors.iter().copied()
            .filter(|&nb| nb < graph.len())
            .max_by(|&a, &b| {
                let score = |idx: usize| -> f32 {
                    let o = graph[idx].origin;
                    let d = [o[0] - origin[0], o[1] - origin[1], o[2] - origin[2]];
                    let dl = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                    let align = if dl > 1e-3 { (d[0] * vn[0] + d[1] * vn[1] + d[2] * vn[2]) / dl } else { 0.0 };
                    let mut s = align * 10.0 + dl * 0.015;
                    if !recent.contains(&idx) {
                        s += 12.0;
                    } else {
                        for (k, &r) in recent.iter().enumerate() {
                            if r == idx {
                                s -= dl.clamp(200.0, 350.0) * weights[k] * 0.001;
                            }
                        }
                    }
                    s
                };
                score(a).total_cmp(&score(b))
            });
        let Some(nidx) = next else { break };
        let no = graph[nidx].origin;
        let d = [no[0] - origin[0], no[1] - origin[1], no[2] - origin[2]];
        let dl = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if dl > 1e-3 {
            vel = [d[0] / dl * vlen, d[1] / dl * vlen, d[2] / dl * vlen];
        }
        recent[(step + 1) % 4] = nidx;
        cur = nidx;
    }
    graph[cur].origin
}

/// Respawn remaining penalty from `R_*_BaseGetItem` (`0x100c1be0`, `0x100790a0..0x10091190`).
pub fn base_get_item_respawn_penalty(respawn_rem: f32) -> f32 {
    if respawn_rem > 5.0 {
        -1500.0
    } else if respawn_rem > 0.0 {
        -(respawn_rem + 5.0) * 100.0
    } else {
        0.0
    }
}

/// Exact OG `R_*_BaseGetItem` (`0x100c1be0`, `0x100790a0..0x10091190`) `senttype 1`, subtypes `2..=4`.
#[allow(clippy::too_many_arguments)]
pub fn base_get_item_combat_score_delta(
    persona: BotItemPersona,
    subtype: u8,
    bot_hp: f32,
    bot_armor: i32,
    usable_mask: u32,
    my_power: f32,
    enemy_hp: f32,
    enemy_power: f32,
    has_enemy_state: bool,
) -> f32 {
    if subtype == 4 {
        return match persona {
            BotItemPersona::Generic => 0.0,
            BotItemPersona::Baster | BotItemPersona::Lr300 | BotItemPersona::Gregor => {
                (40.0 - bot_hp) * 2.0
                    + (50 - bot_armor) as f32
                    + if enemy_hp > bot_hp { 20.0 } else { 0.0 }
            }
            BotItemPersona::Ron => {
                (40.0 - bot_hp) * 2.0
                    + (50 - bot_armor) as f32
                    + if enemy_hp > bot_hp { 20.0 } else { 0.0 }
                    + if (usable_mask & 0x172) != 0 { -170.0 } else { 0.0 }
            }
            BotItemPersona::Mario => {
                let mut s = (40.0 - bot_hp) * 2.0 + (50 - bot_armor) as f32;
                if usable_mask != 0 {
                    s -= 80.0;
                }
                if (usable_mask & 0x174) != 0 {
                    s -= 180.0;
                }
                if enemy_hp > bot_hp * 2.0 {
                    s += 80.0;
                }
                s
            }
        };
    }
    if !(2..=3).contains(&subtype) {
        return 0.0;
    }
    let mut s = 0.0;
    match persona {
        BotItemPersona::Generic => {
            if usable_mask == 0 {
                s -= 120.0;
            } else if (usable_mask & 0x170) == 0 {
                s -= 20.0;
            }
            s += if bot_armor < 20 && bot_hp < 25.0 {
                -100.0
            } else if bot_armor < 50 || bot_hp < 25.0 {
                -50.0
            } else {
                40.0
            };
            s += if bot_hp < 20.0 {
                -100.0
            } else if bot_hp < 40.0 {
                -20.0
            } else {
                40.0
            };
            if bot_hp > 75.0 {
                s += 40.0;
            }
        }
        BotItemPersona::Baster | BotItemPersona::Gregor => {
            if usable_mask == 0 {
                s -= 120.0;
            } else if (usable_mask & 0xe8) == 0 {
                s -= 70.0;
            }
            s += if bot_armor < 20 && bot_hp < 30.0 {
                -100.0
            } else if bot_armor < 50 || bot_hp < 25.0 {
                -50.0
            } else {
                50.0
            };
            s += if bot_hp < 20.0 {
                -100.0
            } else if bot_hp < 50.0 {
                -10.0
            } else {
                0.0
            };
        }
        BotItemPersona::Lr300 => {
            if usable_mask == 0 {
                s -= 1000.0;
            } else if (usable_mask & 0x170) == 0 {
                s -= 500.0;
            }
            s += if bot_armor < 20 && bot_hp < 30.0 {
                -100.0
            } else if bot_armor < 50 || bot_hp < 25.0 {
                -50.0
            } else {
                50.0
            };
            s += if bot_hp < 20.0 {
                -100.0
            } else if bot_hp < 50.0 {
                -10.0
            } else {
                0.0
            };
        }
        BotItemPersona::Ron => {
            if usable_mask == 0 {
                s -= 720.0;
            } else if (usable_mask & 0x172) == 0 {
                s -= 370.0;
            }
            s += if bot_armor < 20 && bot_hp < 30.0 {
                -100.0
            } else if bot_armor < 50 || bot_hp < 25.0 {
                -50.0
            } else {
                50.0
            };
            s += if bot_hp < 20.0 {
                -100.0
            } else if bot_hp < 50.0 {
                -10.0
            } else {
                0.0
            };
        }
        BotItemPersona::Mario => {
            if usable_mask == 0 {
                s -= 800.0;
            } else if (usable_mask & 0x174) == 0 {
                s -= 400.0;
            }
            s += if bot_armor < 20 && bot_hp < 30.0 {
                -70.0
            } else if bot_armor < 50 || bot_hp < 25.0 {
                -30.0
            } else {
                150.0
            };
            s += if bot_hp < 20.0 {
                -50.0
            } else if bot_hp < 40.0 {
                -10.0
            } else {
                0.0
            };
        }
    }
    if has_enemy_state {
        if persona == BotItemPersona::Mario {
            if enemy_hp < bot_hp * 0.7 {
                s += 240.0;
            }
        } else if enemy_hp < bot_hp {
            s += 40.0;
        }
        if enemy_hp < 75.0 {
            let mult = if subtype == 3 { 2.0 } else { 1.0 };
            s += (100.0 - enemy_hp) * mult;
        }
        if persona == BotItemPersona::Mario {
            if enemy_power < my_power * 1.5 {
                s += (my_power * 2.0 - enemy_power) * 0.1 + 140.0;
            } else if enemy_power * 0.5 > my_power {
                s -= (enemy_power - my_power) * 0.1 + 40.0;
            }
        } else if enemy_power < my_power {
            s += (my_power - enemy_power) * 0.1 + 40.0;
        } else if enemy_power * 0.8 > my_power {
            s -= (enemy_power - my_power) * 0.1 + 40.0;
        }
    }
    s
}

/// Exact OG `R_Mario_BaseGetItem` (`0x1007f4e0:74-96`) `senttype 6` subtypes `1..=2` (DOM).
pub fn mario_base_get_item_dom_delta(usable_mask: u32, armor: i32, hp: f32) -> f32 {
    let mut s = if usable_mask == 0 {
        -80.0
    } else if (usable_mask & 500) == 0 {
        -40.0
    } else {
        0.0
    };
    if armor < 20 && hp < 30.0 {
        s -= 20.0;
    } else if armor < 50 || hp < 25.0 {
        s -= 10.0;
    }
    s
}

/// Exact OG CTF flag bonus in `ScoreBotItemGoal*` (`0x22` Red flag, `0x23` Blue flag).
pub fn ctf_flag_item_goal_score(item_id: u32, bot_team: i32) -> f32 {
    match (item_id, bot_team) {
        (0x22, 1) | (0x23, 2) => 500.0,
        _ => 0.0,
    }
}

/// Exact OG dropped-item (`spawnflags & 0x8000`) modifier from all 5 `ScoreBotItemGoal*`.
pub fn apply_dropped_item_goal_modifier(
    persona: BotItemPersona,
    item_id: u32,
    is_dropped: bool,
    dropped_on_ground: bool,
    owned_weapons: &[bool; 9],
    ammo: &[i32; 9],
    base_score: f32,
) -> f32 {
    if !is_dropped || persona == BotItemPersona::Generic {
        return base_score;
    }
    if !dropped_on_ground {
        let pen = match persona {
            BotItemPersona::Baster | BotItemPersona::Mario => 900.0,
            BotItemPersona::Lr300 => 1900.0,
            BotItemPersona::Ron => 1000.0,
            BotItemPersona::Gregor => 2900.0,
            BotItemPersona::Generic => 0.0,
        };
        return base_score - pen;
    }
    let mult = match persona {
        BotItemPersona::Baster => 1.6,
        BotItemPersona::Mario => 2.5,
        BotItemPersona::Lr300 => 1.4,
        BotItemPersona::Ron | BotItemPersona::Gregor => 1.7,
        BotItemPersona::Generic => 1.0,
    };
    let mut s = base_score * mult;
    let boost = match persona {
        BotItemPersona::Baster | BotItemPersona::Mario | BotItemPersona::Ron => {
            item_id == 0x16 && ammo[5] < 50
        }
        BotItemPersona::Lr300 => item_id == 0x16 && (ammo[5] < 50 || !owned_weapons[5]),
        BotItemPersona::Gregor => (item_id == 0x0e || item_id == 0x0f) && ammo[6] < 150,
        BotItemPersona::Generic => false,
    };
    if boost {
        s += 300.0;
    }
    s
}

/// Exact OG `R_*_TakeItem` `senttype 2` (`S_Walk`) penalty.
pub fn take_item_walk_score_delta(persona: BotItemPersona, base: f32) -> f32 {
    if persona == BotItemPersona::Generic {
        -200.0 - base
    } else {
        -400.0
    }
}

/// Exact OG `R_*_TakeItem` `senttype 6` subtypes `1..=2` (DOM) penalty.
pub fn take_item_dom_score_delta(
    persona: BotItemPersona,
    base: f32,
    usable_mask: u32,
    armor: i32,
    hp: f32,
) -> f32 {
    match persona {
        BotItemPersona::Baster | BotItemPersona::Ron | BotItemPersona::Gregor => {
            -100.0 - base * 0.05
        }
        BotItemPersona::Mario => -200.0 - base * 0.05,
        BotItemPersona::Lr300 => mario_base_get_item_dom_delta(usable_mask, armor, hp),
        BotItemPersona::Generic => 0.0,
    }
}

/// Exact OG `R_Fighting` (`0x100c26d0`) `senttype 2` (`S_Walk`) penalty.
pub fn fighting_walk_score_delta(persona: BotItemPersona) -> f32 {
    if persona == BotItemPersona::Generic { -400.0 } else { 0.0 }
}

/// Exact OG per-bot `R_*_Fighting` skill-digit-3 anti-switch hysteresis.
pub fn fighting_skill_hysteresis_delta(
    persona: BotItemPersona,
    time_since_switch: f32,
    skill_d3: u8,
) -> f32 {
    let (c, m) = match persona {
        BotItemPersona::Baster | BotItemPersona::Mario => (13.0, 12.0),
        BotItemPersona::Lr300 => (14.0, 10.0),
        BotItemPersona::Ron => (12.0, 15.0),
        BotItemPersona::Gregor => (12.0, 10.0),
        BotItemPersona::Generic => return 0.0,
    };
    let t = time_since_switch.clamp(0.0, 10.0);
    let d3 = skill_d3.min(9) as f32;
    let v = ((c - t) - d3) * (d3 * m);
    if v > 0.0 {
        -(if t < 0.3 { v * 3.0 } else { v })
    } else {
        0.0
    }
}

/// Per-bot `R_*_Fighting` `GetEnemyEstimatedEffectiveHealth` comparison delta.
pub fn fighting_eff_hp_delta(curr_eff_hp: f32, cand_eff_hp: f32) -> f32 {
    -(100.0 - curr_eff_hp) * 3.0 + (100.0 - cand_eff_hp) * 2.0
}

/// Per-bot `R_*_Fighting` non-visible candidate enemy penalty.
pub fn fighting_non_visible_candidate_penalty(cand_visible: bool) -> f32 {
    if !cand_visible { -250.0 } else { 0.0 }
}

/// Exact OG `R_Lr300_Fighting` (`0x100866c0:278-340`) third-party engagement delta.
pub fn lr300_fighting_third_party_delta(
    dist_bot_to_cand: f32,
    dist_cand_to_its_enemy: f32,
    is_pros_subtype: bool,
) -> f32 {
    if dist_bot_to_cand <= dist_cand_to_its_enemy {
        if is_pros_subtype { -100.0 } else { 100.0 }
    } else if is_pros_subtype {
        ((dist_bot_to_cand * 100.0) / dist_cand_to_its_enemy.max(1.0)).min(400.0)
    } else {
        -100.0
    }
}

/// Exact OG `R_Mario_FightingEvas` (`0x100809e0:38-41`) HP/armor penalty when `hp > 40`.
pub fn mario_fighting_evas_hp_armor_penalty(my_hp: f32, my_armor: i32) -> f32 {
    if my_hp > 40.0 {
        -(my_armor as f32 + my_hp - 40.0) * 3.0
    } else {
        0.0
    }
}

/// Exact OG `R_*_Fighting{Evas,Pros,Duel}` penalty for competing `senttype`s `1/2/3/5/9`.
pub fn fighting_submode_other_sentence_penalty(sent_type: u8) -> f32 {
    if matches!(sent_type, 1 | 2 | 3 | 5 | 9) { -1000.0 } else { 0.0 }
}

/// Exact OG `Mario_FindItem_Think` (`0x1007b350:410-427`) respawn-arrival boost `(dfp, dscore)`.
pub fn mario_find_item_respawn_arrival_boost(respawn_rem: f32, travel_time: f32) -> (f32, f32) {
    if respawn_rem > 0.0 && respawn_rem - travel_time < 1.0 {
        (travel_time * 0.1, travel_time * 3.0)
    } else {
        (0.0, 0.0)
    }
}

/// Exact OG `FindItem_Think` `S_Walk` sibling recency score.
pub fn find_item_walk_sibling_score(dt_since_visit: f32) -> f32 {
    if dt_since_visit < 0.5 {
        (0.55 - dt_since_visit) * 1000.0
    } else if dt_since_visit < 6.0 {
        (6.0 - dt_since_visit) * 9.0
    } else {
        0.0
    }
}

/// Exact OG `R_BaseOrgCtrl` (`0x100c2e60:111`) extra `-400.0` penalty when `has_breakaway && nav_flags_30 == 0`.
pub fn base_org_ctrl_breakaway_nav_flag_penalty(has_breakaway: bool, nav_flags_30: u8) -> f32 {
    if has_breakaway && nav_flags_30 == 0 { -400.0 } else { 0.0 }
}

/// Exact OG `AICallback_CTF_R_Main` (`0x10095f20`) `senttype 1` combat score delta.
#[allow(clippy::too_many_arguments)]
pub fn ctf_main_enemy_score_delta(
    subtype: i32,
    carrying_enemy_flag: bool,
    enemy_carries_own_flag: bool,
    dist_enemy_to_own_flag: f32,
    same_cluster: bool,
    adj_cluster: bool,
) -> f32 {
    let mut s = if enemy_carries_own_flag {
        350.0
    } else if dist_enemy_to_own_flag < 400.0 {
        (400.0 - dist_enemy_to_own_flag) * 0.35 + 100.0
    } else {
        0.0
    };
    if same_cluster {
        s += 200.0;
    } else if adj_cluster {
        s += 150.0;
    }
    match subtype {
        2 => {
            if carrying_enemy_flag {
                s -= 3000.0;
            }
        }
        3 => {
            if carrying_enemy_flag {
                s -= 3450.0;
            }
            if enemy_carries_own_flag {
                s += 450.0;
            }
        }
        4 => {
            if carrying_enemy_flag {
                s -= 2550.0;
            }
            if enemy_carries_own_flag {
                s -= 450.0;
            }
        }
        _ => {}
    }
    s
}

/// Exact OG `AICallback_CTF_R_Main` (`0x10095f20`) `senttype 2` (`S_Walk`) penalty.
pub fn ctf_main_walk_score_delta(carrying_enemy_flag: bool, subtype: i32) -> f32 {
    if carrying_enemy_flag && subtype != 6 { -5000.0 } else { 0.0 }
}

/// Exact OG `AICallback_CTF_R_Carrier` (`0x100967d0`) `senttype 1` combat delta + abort flag.
pub fn ctf_carrier_enemy_score_delta(
    subtype: i32,
    targeting_self: bool,
    pursuing_enemy_flag: bool,
    own_flag_carried: bool,
) -> (f32, bool) {
    if !own_flag_carried && pursuing_enemy_flag && subtype != 1 {
        return (0.0, true);
    }
    let delta = match subtype {
        1 => -50.0 + if targeting_self { 150.0 } else { 0.0 },
        2..=4 => -700.0,
        _ => 0.0,
    };
    (delta, false)
}

/// Exact OG `AICallback_CTF_R_Carrier` (`0x100967d0`) `senttype 2` (`S_Walk`) delta.
pub fn ctf_carrier_walk_score_delta(stuck_count: i32) -> f32 {
    -200.0 + stuck_count.clamp(0, 20) as f32 * 200.0
}

/// Exact OG `AICallback_CTF_R_FlagReturn` (`0x10097460`) `senttype 1` enemy carrier delta.
pub fn ctf_flag_return_enemy_score_delta(matches_assigned_carrier: bool) -> f32 {
    if matches_assigned_carrier { 800.0 } else { -800.0 }
}

/// Exact OG `AICallback_CTF_R_BaseDefender` `senttype 2` walk penalty when `> 200u` from own stand.
pub fn ctf_base_defender_walk_score_delta(dist_to_own_stand: f32) -> f32 {
    if dist_to_own_stand > 200.0 { -2000.0 } else { 0.0 }
}

/// Exact OG `AICallback_CTF_Main_event_entry` (`0x10093940`) dropped-flag BFS priority boost.
pub fn ctf_main_event_dropped_flag_boost(hops: usize) -> (f32, f32) {
    let fp = (64.0 - hops.min(64) as f32).sqrt() * 8.0 * 0.07;
    (250.0, fp)
}

/// DOM commander roles matching `DOM_Commander_Think` (`0x100983e0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DomRole {
    FreeWalker,
    PointsDefender,
    OwnerDefender,
    OtherAttacker,
    AttackEnemyPoints,
}

/// Per-actor snapshot fed into `DomCommanderState::step`.
#[derive(Clone, Copy, Debug)]
pub struct DomActorSnapshot {
    pub id: usize,
    pub team: u8,
    pub alive: bool,
    pub health: f32,
    pub armor: i32,
    pub has_usable_weapon: bool,
}

/// Assignment output produced by `DomCommanderState`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DomRoleAssignment {
    pub role: DomRole,
    pub escort_owner: Option<usize>,
    pub defend_points: [Option<usize>; 2],
}

/// Stateful DOM commander matching OG `AICallback_DOM_Commander_Think` (`0x100983e0`)
/// and `DOM_C_TeamState`.
#[derive(Clone, Debug, Default)]
pub struct DomCommanderState {
    assignments: std::collections::BTreeMap<(u8, usize), DomRoleAssignment>,
    leader_by_team: std::collections::BTreeMap<u8, usize>,
}

impl DomCommanderState {
    pub fn assignment(&self, team: u8, actor_id: usize) -> DomRoleAssignment {
        self.assignments
            .get(&(team, actor_id))
            .copied()
            .unwrap_or(DomRoleAssignment {
                role: DomRole::FreeWalker,
                escort_owner: None,
                defend_points: [None, None],
            })
    }

    pub fn update_team(
        &mut self,
        team: u8,
        actors: &[DomActorSnapshot],
        owned_points: &[usize],
        unowned_points: usize,
    ) {
        // Demote dead actors to FreeWalker and drop stale leader.
        for a in actors {
            if !a.alive {
                self.assignments.insert(
                    (team, a.id),
                    DomRoleAssignment {
                        role: DomRole::FreeWalker,
                        escort_owner: None,
                        defend_points: [None, None],
                    },
                );
                if self.leader_by_team.get(&team) == Some(&a.id) {
                    self.leader_by_team.remove(&team);
                }
            }
        }
        let alive: Vec<&DomActorSnapshot> = actors.iter().filter(|a| a.alive).collect();
        if alive.is_empty() {
            return;
        }
        if alive.len() == 1 {
            let a = alive[0];
            self.assignments.insert(
                (team, a.id),
                DomRoleAssignment {
                    role: if unowned_points > 0 {
                        DomRole::AttackEnemyPoints
                    } else {
                        DomRole::FreeWalker
                    },
                    escort_owner: None,
                    defend_points: [None, None],
                },
            );
            if unowned_points > 0 {
                self.leader_by_team.insert(team, a.id);
            } else {
                self.leader_by_team.remove(&team);
            }
            return;
        }

        // Preserve valid alive leader or elect one from priority order [2, 0, 1, 3].
        let mut leader = self
            .leader_by_team
            .get(&team)
            .copied()
            .filter(|id| alive.iter().any(|a| a.id == *id));
        if unowned_points > 0 && leader.is_none() {
            let role_prio = [
                DomRole::OwnerDefender,
                DomRole::FreeWalker,
                DomRole::PointsDefender,
                DomRole::OtherAttacker,
            ];
            'pick: for prio in role_prio {
                for a in &alive {
                    let cur = self.assignment(team, a.id).role;
                    if cur == prio && a.health > 0.0 {
                        leader = Some(a.id);
                        break 'pick;
                    }
                }
            }
            if leader.is_none() {
                leader = Some(alive[0].id);
            }
        } else if unowned_points == 0 {
            leader = None;
        }
        if let Some(lid) = leader {
            self.leader_by_team.insert(team, lid);
            self.assignments.insert(
                (team, lid),
                DomRoleAssignment {
                    role: DomRole::AttackEnemyPoints,
                    escort_owner: None,
                    defend_points: [None, None],
                },
            );
        } else {
            self.leader_by_team.remove(&team);
        }

        // Preserve alive PointsDefenders with 2 assigned friendly points; promote healthy FreeWalkers to OwnerDefender.
        let mut defender_count = 0usize;
        let max_defenders = (alive.len() / 3).max(usize::from(!owned_points.is_empty()));
        let mut escort_assigned = false;
        let mut pt_cursor = 0usize;
        for a in &alive {
            if Some(a.id) == leader {
                continue;
            }
            let prev = self.assignment(team, a.id);
            let effective = a.health + a.armor as f32 + if a.has_usable_weapon { 40.0 } else { 0.0 };
            if prev.role == DomRole::PointsDefender && !owned_points.is_empty() {
                let p0 = prev.defend_points[0].filter(|p| owned_points.contains(p)).or_else(|| {
                    let idx = owned_points[pt_cursor % owned_points.len()];
                    pt_cursor += 1;
                    Some(idx)
                });
                let p1 = prev.defend_points[1].filter(|p| owned_points.contains(p)).or_else(|| {
                    if owned_points.len() > 1 {
                        let idx = owned_points[pt_cursor % owned_points.len()];
                        pt_cursor += 1;
                        Some(idx)
                    } else {
                        p0
                    }
                });
                defender_count += 1;
                self.assignments.insert(
                    (team, a.id),
                    DomRoleAssignment {
                        role: DomRole::PointsDefender,
                        escort_owner: None,
                        defend_points: [p0, p1],
                    },
                );
            } else if prev.role == DomRole::FreeWalker
                && !escort_assigned
                && let Some(lid) = leader
                && a.health > 25.0
                && effective > 70.0
            {
                escort_assigned = true;
                self.assignments.insert(
                    (team, a.id),
                    DomRoleAssignment {
                        role: DomRole::OwnerDefender,
                        escort_owner: Some(lid),
                        defend_points: [None, None],
                    },
                );
            } else if defender_count < max_defenders && !owned_points.is_empty() && prev.role == DomRole::FreeWalker {
                let p0 = Some(owned_points[pt_cursor % owned_points.len()]);
                pt_cursor += 1;
                let p1 = if owned_points.len() > 1 {
                    let v = Some(owned_points[pt_cursor % owned_points.len()]);
                    pt_cursor += 1;
                    v
                } else {
                    p0
                };
                defender_count += 1;
                self.assignments.insert(
                    (team, a.id),
                    DomRoleAssignment {
                        role: DomRole::PointsDefender,
                        escort_owner: None,
                        defend_points: [p0, p1],
                    },
                );
            } else if prev.role == DomRole::OwnerDefender && leader.is_some() {
                escort_assigned = true;
                self.assignments.insert(
                    (team, a.id),
                    DomRoleAssignment {
                        role: DomRole::OwnerDefender,
                        escort_owner: leader,
                        defend_points: [None, None],
                    },
                );
            } else {
                self.assignments.insert(
                    (team, a.id),
                    DomRoleAssignment {
                        role: if unowned_points > 0 {
                            DomRole::OtherAttacker
                        } else {
                            DomRole::FreeWalker
                        },
                        escort_owner: None,
                        defend_points: [None, None],
                    },
                );
            }
        }
    }
}

/// Exact OG `DOM_ATTACK_ENEMY_POINTS_Think` (`0x1009b150`) candidate point score.
/// Exact OG `AICallback_DOM_ATTACK_ENEMY_POINTS_Think` (`0x1009b150:151-245`) control-point score.
#[allow(clippy::too_many_arguments)]
pub fn dom_attack_enemy_points_score(
    hops_if_visible: Option<u8>,
    dist3: f32,
    is_neutral: bool,
    assigned_teammates: usize,
    in_recent_ring: bool,
    is_last_failed_point: bool,
    more_enemy_than_own: bool,
    hurt_damage: i32,
) -> f32 {
    if let Some(hops) = hops_if_visible {
        // When `pCVar14->nSearch_gen == g_nWaypoint_search_gen`, OG overwrites `flScore`
        // with `(64 - hops) * 180`, then applies teammate spread and recent-ring penalties.
        let mut s = (64i32 - i32::from(hops).min(64)) as f32 * 180.0;
        if assigned_teammates == 0 {
            s += 250.0;
        } else {
            s -= assigned_teammates as f32 * 200.0;
        }
        if in_recent_ring {
            s -= 350.0;
        }
        return s;
    }
    let mut s = 1000.0;
    if is_last_failed_point {
        s -= 1000.0;
    }
    if hurt_damage > 10 {
        s = -(hurt_damage as f32) * 800.0;
    }
    if more_enemy_than_own {
        s += 1000.0;
    }
    if is_neutral {
        s += 500.0;
    }
    if dist3 <= 1024.0 {
        s += dist3 * 2.0;
    }
    if dist3 <= 260.0 {
        s += 5800.0;
    }
    s
}

/// Exact OG `DOM_R_PointsDefender` (`0x1009b8d0`) full enemy + item score delta.
#[allow(clippy::too_many_arguments)]
pub fn dom_points_defender_full_score_delta(
    sent_type: i32,
    sent_subtype: i32,
    dist_to_defended_point: f32,
    bot_dist_to_point: f32,
    same_cluster: bool,
    adj_cluster: bool,
    is_main_or_parent_obj: bool,
    unarmed: bool,
) -> f32 {
    match sent_type {
        1 => {
            let mut s = if dist_to_defended_point < 1000.0 {
                dist_to_defended_point * 0.35
            } else {
                0.0
            };
            if same_cluster {
                s += 200.0;
            } else if adj_cluster {
                s += 150.0;
            }
            match sent_subtype {
                1 if unarmed => s -= 100.0,
                2 if dist_to_defended_point > 700.0 => {
                    let d = (dist_to_defended_point - 700.0) * 0.5;
                    s += if d > 300.0 { 300.0 - d } else { d };
                }
                3 if dist_to_defended_point < 1000.0 => {
                    s += dist_to_defended_point * 0.2;
                }
                4 if bot_dist_to_point > 600.0 => {
                    s += ((bot_dist_to_point - 600.0) * 0.5).min(700.0);
                }
                _ => {}
            }
            s
        }
        2 => -6000.0,
        6 => {
            let mut s = if is_main_or_parent_obj { -2500.0 } else { 0.0 };
            if dist_to_defended_point < 400.0 {
                s += 200.0;
            } else {
                s -= (dist_to_defended_point.min(1000.0) - 400.0) * 14.0;
            }
            if same_cluster {
                s += 200.0;
            } else if adj_cluster {
                s += 150.0;
            }
            s
        }
        _ => 0.0,
    }
}

/// Exact OG `DOM_OWNER_DEFENDER_Think` (`0x1009a580`) 3D distance check (`<= 500u`).
pub fn dom_owner_defender_point_in_range(owner_pos: [f32; 3], point_pos: [f32; 3]) -> bool {
    let dx = owner_pos[0] - point_pos[0];
    let dy = owner_pos[1] - point_pos[1];
    let dz = owner_pos[2] - point_pos[2];
    dx.abs() <= 500.0 && dy.abs() <= 500.0 && dz.abs() <= 500.0
        && dx * dx + dy * dy + dz * dz <= 250_000.0
}

/// Exact OG `ASS_R_Main` (`0x1009e850`) enemy score delta (`senttype 1`).
#[allow(clippy::too_many_arguments)]
pub fn ass_main_enemy_score_delta(
    subtype: i32,
    carrying_enemy_flag: bool,
    enemy_carries_own_flag: bool,
    dist_enemy_to_stand: f32,
    dist_enemy_to_flag: f32,
    same_cluster: bool,
    adj_cluster: bool,
) -> f32 {
    let mut s = if enemy_carries_own_flag { 250.0 } else { 0.0 };
    if dist_enemy_to_stand < 200.0 {
        s += dist_enemy_to_stand * 0.35;
    }
    if dist_enemy_to_flag < 300.0 {
        s += dist_enemy_to_flag * 0.35;
    }
    if same_cluster {
        s += 200.0;
    } else if adj_cluster {
        s += 150.0;
    }
    match subtype {
        2 if carrying_enemy_flag => s -= 3000.0,
        3 => {
            if carrying_enemy_flag { s -= 3450.0; }
            if enemy_carries_own_flag { s += 4500.0; }
        }
        4 => {
            if carrying_enemy_flag { s -= 2550.0; }
            if enemy_carries_own_flag { s -= 450.0; }
        }
        _ => {}
    }
    s
}

/// Exact OG `ASS_R_Main` (`0x1009e850`) `senttype 2` walk penalty.
pub fn ass_main_walk_score_delta(carrying_enemy_flag: bool, subtype: i32) -> f32 {
    if carrying_enemy_flag && subtype != 6 { -5000.0 } else { 0.0 }
}

/// Exact OG `ASS_R_BaseDefender` (`0x1009f040`) `senttype 1` combat delta.
/// Note subtype 4 is **negative** (`-min((d - 600) * 0.5, 700)`).
#[allow(clippy::too_many_arguments)]
pub fn ass_base_defender_enemy_score_delta(
    subtype: i32,
    dist_enemy_to_stand: f32,
    dist_bot_to_stand: f32,
    same_cluster: bool,
    adj_cluster: bool,
    enemy_carries_flag: bool,
    unarmed: bool,
) -> f32 {
    let mut s = if dist_enemy_to_stand < 1200.0 {
        (1200.0 - dist_enemy_to_stand) * 4.35
    } else {
        0.0
    };
    if same_cluster {
        s += 400.0;
    } else if adj_cluster {
        s += 250.0;
    }
    if enemy_carries_flag {
        s += 11_500.0;
    }
    match subtype {
        1 if unarmed => s -= 100.0,
        2 if dist_enemy_to_stand > 700.0 => {
            let d = (dist_enemy_to_stand - 700.0) * 0.5;
            s += if d > 300.0 { 300.0 - d } else { d };
        }
        3 if dist_enemy_to_stand < 1000.0 => {
            s += (1000.0 - dist_enemy_to_stand) * 2.0;
        }
        4 if dist_bot_to_stand > 600.0 => {
            s -= ((dist_bot_to_stand - 600.0) * 0.5).min(700.0);
        }
        _ => {}
    }
    s
}

/// Exact OG `ASS_BaseDefender_Think` (`0x1009db40`): return when `> 900u` and nav-stuck
/// (unless already pursuing dropped flag within `800u`).
pub fn ass_base_defender_should_return(
    dist_to_own_flag: f32,
    nav_stuck: bool,
    chasing_dropped_flag_within_800: bool,
) -> bool {
    dist_to_own_flag > 900.0 && nav_stuck && !chasing_dropped_flag_within_800
}

/// Exact OG `ASS_Carrier_Check` (`0x1009d3d0`) 4.0s cooldown.
pub fn ass_carrier_check_ready(last_time: f32, now: f32) -> bool {
    now - last_time >= 4.0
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
        assert_eq!(mover.cargo_origin, Some([300.8, 3128.1, 126.0]));
        assert_eq!(mover.moving_ground_frames.len(), 4);
        assert_eq!(mover.moving_ground_frames[0].target_ids, [293, 369, 372]);
        assert_eq!(mover.moving_ground_frames[2].values[5], 176.0);
        assert_eq!(mover.moving_ground_frames[2].target_ids, [366, 367, 371]);
        let approach = graph.iter().find(|p| p.source_id == 47).unwrap();
        assert_eq!(approach.moving_ground_links, [super::MovingGroundLink {
            target_id: 512,
            frame_index: 2,
        }]);

        let synthetic = br#"
{
"classname" "refpoint"
"num" "779"
"origin" "313.5 411.8 29.9"
"groundclass" "func_door"
"groundtargetname" "lift1"
"cargo_origin" "25.5 19.8 33.9"
"nofneis" "0"
"referenceneis" ""
}
"#;
        let sg = super::patrol_graph(synthetic).unwrap();
        assert_eq!(sg[0].cargo_origin, Some([25.5, 19.8, 33.9]));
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

        // `AICallback_R_FightingEvas` (`0x100c3430`): early return when `enemy_dist > item_dist * 0.7`.
        assert!((fighting_evas_item_score_delta(0, 20.0, false, true, 500.0, 200.0, 1.0) - (-40.0)).abs() < 1e-3);
        assert!((fighting_evas_item_score_delta(0, 20.0, true, true, 500.0, 200.0, 1.0) - (-200.0)).abs() < 1e-3);
        assert!((fighting_evas_item_score_delta(2, 20.0, false, true, 500.0, 350.0, 1.0) - 0.0).abs() < 1e-3);
        assert!((fighting_evas_item_score_delta(2, 20.0, false, true, 500.0, 450.0, 1.0) - (-100.0)).abs() < 1e-3);
        assert!((fighting_evas_item_score_delta(0x11, 100.0, false, false, 500.0, 350.0, 1.0) - 50.0).abs() < 1e-3);
        assert!((fighting_evas_item_score_delta(0x11, 100.0, false, false, 500.0, 450.0, 1.0) - (-100.0)).abs() < 1e-3);

        // `AICallback_DOM_R_PointsDefender` (`0x1009b8d0`)
        assert_eq!(dom_points_defender_item_score_delta(250.0), 200.0);
        assert!((dom_points_defender_item_score_delta(600.0) - (-2800.0)).abs() < 1e-3);
        assert!((dom_points_defender_item_score_delta(1500.0) - (-8400.0)).abs() < 1e-3);

        // `AICallback_R_Fighting_Control` (`0x100c3170:81`): +400 checks `enemy_visible`.
        // targeting_me (+150), (100-50)*4 (+200), dz=-120 (+150), dist=200 (+200), visible (+400) = 1100
        assert!((fighting_control_enemy_score_delta(true, 100.0, 50.0, -120.0, 200.0, true) - 1100.0).abs() < 1e-3);
        // not targeting, (40-80)*4 (-160), dz=120 (-150), dist=1500 (+0), not visible (+0) = -310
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
        assert_eq!(DOM_OWNER_DEFENDER_ITEM_PENALTY, -800.0);
        assert_eq!(DOM_OWNER_DEFENDER_WALK_PENALTY, -900.0);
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
            own_flag_home: true,
            bot_carries_enemy_flag: false,
            has_usable_weapon: false,
            bot_armor: 0,
            carrier_stuck_count: 0,
            dist_to_bot: 200.0,
            dist_to_own_flag: 300.0,
            base_defender_active: false,
            base_defender_is_main: false,
            same_cluster_as_own_flag: false,
            adj_cluster_as_own_flag: false,
        };
        // `CTF_R_Carrier`: unarmed weapon boost when own flag is home (`status == 0`).
        assert_eq!(ctf_take_item_score_delta(&base), 4000.0);
        // No +4000 once armed, carried, or dropped (`!own_flag_home`).
        assert_eq!(ctf_take_item_score_delta(&CtfItemScoreParams { has_usable_weapon: true, ..base }), 0.0);
        assert_eq!(ctf_take_item_score_delta(&CtfItemScoreParams { own_flag_carried: true, own_flag_home: false, ..base }), 0.0);
        assert_eq!(ctf_take_item_score_delta(&CtfItemScoreParams { own_flag_home: false, ..base }), 0.0);
        // `CTF_R_Carrier`: `carrier_stuck_count * 400` (`0x100967d0:115`).
        assert_eq!(ctf_take_item_score_delta(&CtfItemScoreParams { carrier_stuck_count: 3, has_usable_weapon: true, ..base }), 1200.0);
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
        // `CTF_R_FlagReturn`: non-own-dropped items get -700.0 (`0x10097460:55-68`).
        assert_eq!(
            ctf_take_item_score_delta(&CtfItemScoreParams {
                role: CtfItemRole::FlagReturn,
                ..base
            }),
            -700.0
        );
        // `CTF_R_Main`: carrying enemy flag suppresses distracting pickups outside stand standoff,
        // and armor additionally gets `-(armor + 10) * 200` (`0x10095f20:269`).
        assert_eq!(
            ctf_take_item_score_delta(&CtfItemScoreParams {
                bot_carries_enemy_flag: true,
                own_flag_carried: false,
                ..base
            }),
            -32000.0
        );
        assert_eq!(
            ctf_take_item_score_delta(&CtfItemScoreParams {
                bot_carries_enemy_flag: true,
                own_flag_carried: false,
                item_id: 29,
                bot_armor: 50,
                ..base
            }),
            -32000.0 - 12000.0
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
    fn og_has_bot_reached_nav_point_matches_100d6fd0() {
        let wp = [100.0, 200.0, 30.0]; // floor_z = 0.0
        // Stationary within 32.0u XY and |dz| < 20.0 grounded -> true; at 35.0u -> false.
        assert!(og_has_bot_reached_nav_point([130.0, 200.0, 0.0], [0.0; 3], wp, true, false, false));
        assert!(!og_has_bot_reached_nav_point([135.0, 200.0, 0.0], [0.0; 3], wp, true, false, false));
        // FL_PARTIALGROUND narrows XY radius from 32.0u to 20.0u.
        assert!(!og_has_bot_reached_nav_point([125.0, 200.0, 0.0], [0.0; 3], wp, true, false, true));
        assert!(og_has_bot_reached_nav_point([119.0, 200.0, 0.0], [0.0; 3], wp, true, false, true));
        // Velocity back-projection: 45u past wp moving away at 320 u/s (45 - 320*0.067 = 23.56 <= 31.68).
        assert!(og_has_bot_reached_nav_point([145.0, 200.0, 0.0], [320.0, 0.0, 0.0], wp, true, false, false));
        assert!(!og_has_bot_reached_nav_point([145.0, 200.0, 0.0], [0.0, 320.0, 0.0], wp, true, false, false));
        // Grounded vertical rejection: dz = -25.0 or +20.0 -> false; dz = +18.0 -> true.
        assert!(!og_has_bot_reached_nav_point([100.0, 200.0, 25.0], [0.0; 3], wp, true, false, false));
        assert!(!og_has_bot_reached_nav_point([100.0, 200.0, -20.0], [0.0; 3], wp, true, false, false));
        assert!(og_has_bot_reached_nav_point([100.0, 200.0, -18.0], [0.0; 3], wp, true, false, false));
        // Airborne vertical window: dz = -48.0 -> true; dz = -87.2 (mid-fall) -> false.
        assert!(og_has_bot_reached_nav_point([100.0, 200.0, 48.0], [0.0; 3], wp, false, false, false));
        assert!(!og_has_bot_reached_nav_point([100.0, 200.0, 87.2], [0.0; 3], wp, false, false, false));
        // Water clamp: negative dz clamped to 0.0 while in water.
        assert!(og_has_bot_reached_nav_point([100.0, 200.0, 40.0], [0.0; 3], wp, true, true, false));
    }

    #[test]
    fn og_partial_ground_and_default_name_helpers_match_disassembly() {
        // Airborne never sets FL_PARTIALGROUND.
        assert!(!og_update_partial_ground_flag([0.0; 3], false, 16.0, |_, _, _, _| Some((false, 1.0, -43.0, 1.0))));
        // Solid center clears FL_PARTIALGROUND without probing corners.
        let mut calls = 0usize;
        assert!(!og_update_partial_ground_flag([0.0; 3], true, 16.0, |_, _, _, _| {
            calls += 1;
            Some((false, 0.05, 0.0, 1.0))
        }));
        assert_eq!(calls, 1);
        // Missing center + dropoff corner sets FL_PARTIALGROUND.
        assert!(og_update_partial_ground_flag([0.0; 3], true, 16.0, |start, _, _, _| {
            if start[0] == 0.0 && start[1] == 0.0 {
                Some((false, 1.0, -19.0, 1.0))
            } else if start[0] > 0.0 && start[1] > 0.0 {
                Some((false, 1.0, -43.0, 0.0))
            } else {
                Some((false, 0.05, 0.0, 1.0))
            }
        }));
        // Missing center + flat corners stays false.
        assert!(!og_update_partial_ground_flag([0.0; 3], true, 16.0, |start, _, _, _| {
            if start[0] == 0.0 && start[1] == 0.0 {
                Some((false, 1.0, -19.0, 1.0))
            } else {
                Some((false, 0.1, -3.4, 1.0))
            }
        }));
        // Steep slope check: 0.0 - (-42.5) = 42.5 > 18.0 + 24.0 * 1.0 = 42.0 -> true.
        assert!(og_update_partial_ground_flag([0.0; 3], true, 16.0, |start, _, _, _| {
            if start[0] == 0.0 && start[1] == 0.0 {
                Some((false, 1.0, -19.0, 1.0))
            } else {
                Some((false, 0.9, -42.5, 1.0))
            }
        }));
        // Default bot name selector avoids active names and stops after 4 retries.
        let mut seq = [0u32, 8000, 16000, 24000, 32000].into_iter();
        let chosen = og_choose_random_unused_bot_name(&["Gregor"], || seq.next().unwrap_or(0));
        assert_ne!(chosen, "Gregor");
        assert!(OG_BOT_DEFAULT_NAMES.contains(&chosen));
        assert_eq!(og_choose_random_unused_bot_name(OG_BOT_DEFAULT_NAMES, || 0), "Gregor");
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
            sonic_shot_size: 100,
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
        // `Mario_FindItem_Think` (`0x1007b350:371`) uses `(85 - hops) * urge * 0.02` inside BFS
        // and clamps outside-BFS drop delta at `1000 * 0.006 = 6.0`.
        let ma_in = find_item_fp_factor_for_persona(BotItemPersona::Mario, 48, 0.0, 0.0, Some(10.0));
        assert!((ma_in - (-0.6 + 75.0 * 0.02)).abs() < 1e-5);
        let ma_out = find_item_fp_factor_for_persona(BotItemPersona::Mario, 48, 1200.0, 0.0, None);
        assert!((ma_out - (-0.6 + 6.0 + 0.7)).abs() < 1e-5);
        // `Lr300` `case 0x19` (`0x10085450:271`): `+1400.0` applies when rifle is owned but empty.
        let mut s_lr_empty = s;
        s_lr_empty.owned_weapons[4] = true;
        s_lr_empty.ammo[4] = 0;
        s_lr_empty.item_staleness = 4.0; // mult = 1.0
        let lr_rifle = evaluate_bot_item_goal_lr300(0x19, &s_lr_empty).unwrap();
        assert!((lr_rifle - (2400.0 + 1400.0 + 1000.0)).abs() < 1e-3);
        // `R_Baster_Fighting_Control` (`0x1007a380`) & `R_Mario_Fighting_Control` (`0x10080850`).
        let baster_fc = fighting_control_enemy_score_delta_for_persona(
            BotItemPersona::Baster, true, 100.0, 100.0, 2, 5, 0.0, 200.0, false,
        );
        assert!((baster_fc - (150.0 + 40000.0 * 0.0055555557 + 30.0)).abs() < 1e-3);
        let mario_fc = fighting_control_enemy_score_delta_for_persona(
            BotItemPersona::Mario, true, 100.0, 100.0, 2, 5, 0.0, 400.0, false,
        );
        assert!((mario_fc - (250.0 + 160000.0 * 0.00234375 + 60.0)).abs() < 1e-3);
        // `Mario_FindItem_Think` (`0x1007b350`) enemy proximity score term + `dz * 0.7`.
        // `bot_pos = [-288, 0, 0]` puts bot 800u from enemy at `[512, 0, 0]`, while item is 512u away (`scale = 0.1`).
        let prox = find_item_enemy_proximity_score(
            BotItemPersona::Mario, 100.0, 50, true, true, false,
            [-288.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            &[([512.0, 0.0, 0.0], true, true)],
        );
        // power = 50 + 0 + 50 = 100; weight = 3; scale = 0.1; sum = 3 * 512 * 0.1 = 153.6; * 100 * 0.01 = 153.6
        assert!((prox - 153.6).abs() < 1e-3);
        let prox_dz = find_item_enemy_proximity_score(
            BotItemPersona::Mario, 100.0, 50, true, true, false,
            [0.0, 0.0, 200.0],
            [0.0, 0.0, 0.0],
            &[([300.0, 0.0, 0.0], false, false)],
        );
        // power=100>0 & epos.z<bot.z => bz = -200*0.7 = -140 => bot_dist = hypot(300,140)=331.06 > item_d=300 => scale=0.1
        assert!((prox_dz - ((1024.0 - 300.0) * 0.1)).abs() < 1e-3);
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
                BotItemPersona::Baster, 500.0, 100.0, false, 100.0, 300.0, true, 0.0, 0.0, 0.0, true, true, 0
            ) - (-230.0))
                .abs()
                < 1e-3
        );
        assert!(
            (take_item_score_delta_for_persona(
                BotItemPersona::Ron, 500.0, 100.0, false, 100.0, 300.0, true, 0.0, 0.0, 0.0, true, true, 0
            ) - (-200.0))
                .abs()
                < 1e-3
        );
        assert!(
            (take_item_score_delta_for_persona(
                BotItemPersona::Gregor, 500.0, 100.0, false, 100.0, 300.0, true, 0.0, 0.0, 0.0, true, true, 0
            ) - (-250.0))
                .abs()
                < 1e-3
        );
        // `cur_d >= 1000.0` zeroes `eff_cur_goal` for Baster/Ron/Gregor (`0x10079460:36`).
        assert!(
            (take_item_score_delta_for_persona(
                BotItemPersona::Baster, 1200.0, 100.0, false, 100.0, 300.0, true, 0.0, 0.0, 0.0, true, true, 0
            ) - (-130.0))
                .abs()
                < 1e-3
        );
        // Generic uses Baster 500/Ron 500,8 direct bonus & `(64 - rem_hops) * hop_scale` when `has_valid_nav`.
        assert!(
            (take_item_score_delta_for_persona(
                BotItemPersona::Generic, 1200.0, 100.0, false, 100.0, 300.0, true, 0.0, 0.0, 0.0, true, false, 54
            ) - (-2100.0))
                .abs()
                < 1e-3
        );
        assert!(
            (take_item_score_delta_for_persona(
                BotItemPersona::Mario, 500.0, 100.0, false, 100.0, 800.0, true, 0.0, 0.0, 0.0, true, true, 0
            ) - (-130.0))
                .abs()
                < 1e-3
        );
        assert!(
            (take_item_score_delta_for_persona(
                BotItemPersona::Lr300, 500.0, 100.0, false, 100.0, 800.0, false, 50.0, 0.5, 0.0, true, true, 0
            ) - (-2000.0))
                .abs()
                < 1e-3
        );
        assert!(
            (take_item_score_delta_for_persona(
                BotItemPersona::Lr300, 500.0, 100.0, false, 100.0, 800.0, true, 50.0, 0.5, 2.0, true, true, 0
            ) - (-700.0))
                .abs()
                < 1e-3
        );
        // `R_*_Fighting` (`0x10079850`..`0x10091900` / `0x100c26d0`) enemy-target branch (`iVar5 == 1`).
        let b_en = fighting_enemy_score_delta_for_persona(
            BotItemPersona::Baster, 10_000.0, 10_000.0, false, true, false, false, 1, 4,
        );
        assert!((b_en - (150.0 + 190_000.0 * 0.003 + 36.0)).abs() < 1e-3);
        // `Mario` (`0x1007fd30:175`) `frag_scale = 40.0`, `Lr300` (`0x100866c0:254`) `frag_scale = 12.0`.
        let m_en = fighting_enemy_score_delta_for_persona(
            BotItemPersona::Mario, 10_000.0, 10_000.0, true, true, false, false, 1, 4,
        );
        assert!((m_en - 120.0).abs() < 1e-3);
        let l_en = fighting_enemy_score_delta_for_persona(
            BotItemPersona::Lr300, 10_000.0, 10_000.0, false, true, false, false, 1, 4,
        );
        assert!((l_en - (550.0 + 190_000.0 * 0.006 + 36.0)).abs() < 1e-3);
        // `EvaluateEnemyThreatPower` (`0x100c11e0`) & relative delta (`0x100c2d22`).
        let mut ow = [false; 9];
        let mut am = [0i32; 9];
        let p_base = evaluate_enemy_threat_power([0.0, 0.0, 0.0], 0, &ow, &am);
        assert!((p_base - 100.0).abs() < 1e-3);
        ow[5] = true;
        am[5] = 12;
        let p_rl = evaluate_enemy_threat_power([0.0, 0.0, 0.0], 5, &ow, &am);
        assert!((p_rl - (100.0 + 96.0 + 120.0)).abs() < 1e-3);
        let mut ow_s = [false; 9];
        let mut am_s = [0i32; 9];
        ow_s[8] = true;
        assert!((evaluate_enemy_threat_power([0.0, 0.0, 0.0], 8, &ow_s, &am_s) - 100.0).abs() < 1e-3);
        am_s[6] = 1;
        assert!((evaluate_enemy_threat_power([0.0, 0.0, 0.0], 8, &ow_s, &am_s) - 300.0).abs() < 1e-3);
        let td = fighting_enemy_threat_power_delta(100.0, 200.0, 1.0);
        assert!((td - 60.0).abs() < 1e-3);
        // `UpdateBotMovementAndAimControls` (`0x100ce580`) turn clamp.
        assert!((og_nav_turn_rate_deg(0) - 10.0).abs() < 1e-3);
        assert!((og_nav_turn_rate_deg(9) - 68.5).abs() < 1e-3);
        // `UpdateBotMovementAndAimControls` (`0x100ce580:1118-1635`) 8-way steering & braking.
        let s2 = std::f32::consts::FRAC_1_SQRT_2;
        let w_straight = og_select_8way_move_wish(0.0, [1.0, 0.0], [320.0, 0.0, 0.0], false, false, 10.0);
        assert!((w_straight[0] - 1.0).abs() < 1e-4 && w_straight[1].abs() < 1e-4);
        let w_gentle = og_select_8way_move_wish(0.0, [30.0f32.to_radians().cos(), 30.0f32.to_radians().sin()], [320.0, 0.0, 0.0], false, false, 10.0);
        assert!((w_gentle[0] - s2).abs() < 1e-4 && (w_gentle[1] - s2).abs() < 1e-4);
        let w_sharp = og_select_8way_move_wish(0.0, [0.0, 1.0], [320.0, 0.0, 0.0], false, false, 10.0);
        assert!(w_sharp[0].abs() < 1e-4 && (w_sharp[1] - 1.0).abs() < 1e-4);
        // |local_ac| <= 0.25 uses 1.0 - (local_ac - c_du) and selects +135° (-axes[2]).
        let w_steep = og_select_8way_move_wish(0.0, [-0.24, 0.97], [320.0, 0.0, 0.0], false, false, 10.0);
        assert!((w_steep[0] - (-s2)).abs() < 1e-4 && (w_steep[1] - s2).abs() < 1e-4);
        // Exact OG tie-break for |local_ac| > 0.25 selects first eligible axis (0: -axes[0]).
        let w_hairpin = og_select_8way_move_wish(0.0, [-0.5, 0.866], [320.0, 0.0, 0.0], false, false, 10.0);
        assert!((w_hairpin[0] - (-s2)).abs() < 1e-4 && (w_hairpin[1] - (-s2)).abs() < 1e-4);
        // Airborne and low-speed bypass corner braking and pick nearest 8-way to desired.
        let w_air = og_select_8way_move_wish(0.0, [30.0f32.to_radians().cos(), 30.0f32.to_radians().sin()], [320.0, 0.0, 0.0], true, false, 10.0);
        assert!((w_air[0] - s2).abs() < 1e-4 && (w_air[1] - s2).abs() < 1e-4);
        let w_slow = og_select_8way_move_wish(0.0, [10.0f32.to_radians().cos(), 10.0f32.to_radians().sin()], [30.0, 0.0, 0.0], false, false, 10.0);
        assert!((w_slow[0] - 1.0).abs() < 1e-4 && w_slow[1].abs() < 1e-4);
        // `TraceAndSlideBotStep` (`0x100e1b20`) segment + 8-way step probe checks.
        let (ps_rest, de_rest) = og_trace_and_slide_step_segment(
            [100.0, 200.0, 50.0],
            [0.0, 0.0, 0.0],
            [1.0, 0.0],
            10.0,
            320.0,
            800.0,
            false,
        );
        assert!((ps_rest[0] - 148.0).abs() < 1e-3 && (ps_rest[1] - 200.0).abs() < 1e-3 && (ps_rest[2] - 68.0).abs() < 1e-3);
        assert!((de_rest[0] - 148.0).abs() < 1e-3 && (de_rest[1] - 200.0).abs() < 1e-3 && (de_rest[2] - (-8.0)).abs() < 1e-3);
        let (ps_pg, _) = og_trace_and_slide_step_segment(
            [100.0, 200.0, 50.0],
            [0.0, 0.0, 0.0],
            [1.0, 0.0],
            10.0,
            320.0,
            800.0,
            true,
        );
        assert!((ps_pg[0] - 356.0).abs() < 1e-3);
        let (ps_perp, _) = og_trace_and_slide_step_segment(
            [100.0, 200.0, 50.0],
            [0.0, 320.0, 0.0],
            [1.0, 0.0],
            10.0,
            320.0,
            800.0,
            false,
        );
        assert!(ps_perp[0] > 144.0 && ps_perp[1] > 210.0);
        // Aligned branch rejects unsupported forward direction and picks diagonal.
        let w_diag = og_select_8way_move_wish_with_step_probe(
            0.0,
            [1.0, 0.0],
            [320.0, 0.0, 0.0],
            false,
            false,
            10.0,
            |cand| cand[0] <= 0.9,
        );
        assert!((w_diag[0] - s2).abs() < 1e-4 && (w_diag[1].abs() - s2).abs() < 1e-4);
        // Opposite-direction fallback when all forward directions are unsupported.
        let w_opp = og_select_8way_move_wish_with_step_probe(
            0.0,
            [1.0, 0.0],
            [320.0, 0.0, 0.0],
            false,
            false,
            10.0,
            |cand| cand[0] < -0.1,
        );
        assert!(w_opp[0] < 0.0);
        // Drift-cancellation branch avoids unsupported [0, 1] and selects [-s2, s2].
        let w_drift = og_select_8way_move_wish_with_step_probe(
            0.0,
            [0.0, 1.0],
            [320.0, 0.0, 0.0],
            false,
            false,
            10.0,
            |cand| !(cand[0].abs() < 0.1 && cand[1] > 0.9),
        );
        assert!((w_drift[0] - (-s2)).abs() < 1e-4 && (w_drift[1] - s2).abs() < 1e-4);
        // All-unsupported fallback returns non-zero unprobed wish (never [0.0, 0.0]).
        let w_all_bad = og_select_8way_move_wish_with_step_probe(
            0.0,
            [1.0, 0.0],
            [320.0, 0.0, 0.0],
            false,
            false,
            10.0,
            |_| false,
        );
        assert!(w_all_bad[0].hypot(w_all_bad[1]) > 0.9);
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
            false,
            true,
            false,
            10,
        );
        // `base = 500 * 600 * 0.015 + (64 - 10) * 10 = 4500 + 540 = 5040`; `-5 * 5040 = -25200`.
        assert!((ba_mid - (-25_200.0)).abs() < 1e-2);
        // `Generic` checks `has_any_owned_weapon` (`aStats[7] == 0`), NOT `has_usable_weapon`.
        let gen_owned = take_item_combat_movement_penalty_for_persona(
            BotItemPersona::Generic,
            1200.0,
            800.0,
            25,
            100.0,
            false,
            true,
            true,
            false,
            54,
        );
        assert!((gen_owned - (-100.0)).abs() < 1e-3);
        // `DOM_FREE_WALKER_Think` (`0x100995b0`): matches OG `tmm_dom` `LR300` frame `00005.0`:
        // distant neutral points score `1800.0`, point at `dist=543.1` outside BFS scores `2886.2`.
        assert!((dom_free_walker_point_score(0, 3, true, 1800.0, None, false, 0) - 1800.0).abs() < 1e-3);
        assert!((dom_free_walker_point_score(0, 3, true, 543.1, None, false, 0) - 2886.2).abs() < 1e-2);
        // `0x100995b0:204-206`: `(64 - hops) * 180` applies even when `is_recent == true`.
        assert!((dom_free_walker_point_score(0, 3, true, 1800.0, Some(4), true, 0) - (1800.0 + 60.0 * 180.0 - 1000.0)).abs() < 1e-3);
        assert!((dom_free_walker_point_score(0, 3, true, 200.0, Some(4), false, 0) - (1800.0 + 400.0 + 1200.0 + 5800.0 + 60.0 * 180.0)).abs() < 1e-2);
    }

    #[test]
    fn swimming_origin_control_landing_polish_and_say_match_og() {
        // `AICallback_Swimming_Think` (`0x100bf2c0`).
        assert!(!swimming_should_ascend(2, 10.0, true, false, 500.0, false, true));
        assert!(!swimming_should_ascend(3, 1.5, true, false, 500.0, false, true));
        assert!(swimming_should_ascend(3, 5.0, true, true, 50.0, true, false));
        assert!(swimming_should_ascend(3, 5.0, false, true, 200.0, false, false));
        assert!(!swimming_should_ascend(3, 5.0, false, true, 200.0, true, false));

        // `AICallback_OriginControl_Check` (`0x100ba8f0`) & `Think` (`0x100baa90`).
        assert!(origin_control_should_land(true, -300.0, 800.0, true, true));
        assert!(!origin_control_should_land(true, -100.0, 800.0, true, true));
        assert!(origin_control_anti_stuck_kick(8, 4, false, 300.0, 0.9, 1.0, 0.0).is_none());
        let (kick, jmp) = origin_control_anti_stuck_kick(9, 0, false, 300.0, 0.9, 1.0, 0.0).unwrap();
        assert!((kick[0] - 300.0).abs() < 1e-3 && (kick[1] - (-300.0)).abs() < 1e-3 && jmp);
        let (_, jmp_pg) = origin_control_anti_stuck_kick(9, 0, true, 300.0, 0.9, 1.0, 0.0).unwrap();
        assert!(!jmp_pg);

        // `AICallback_Landing_GetTargetsFild` (`0x100bb0f0`).
        let mk = |origin, neighbors: Vec<usize>, hurt, water| PatrolPoint {
            origin,
            neighbors,
            has_trigger_hurt: hurt,
            has_water: water,
            env_point_count: 5,
            ..Default::default()
        };
        let graph = vec![
            mk([10.0, 0.0, -50.0], vec![], true, false),
            mk([10.0, 0.0, -50.0], vec![0], false, false),
        ];
        assert_eq!(select_landing_waypoint(&graph, [0.0, 0.0, 0.0], [100.0, 0.0, -200.0], 800.0), Some([10.0, 0.0, -50.0]));

        // `AICallback_Polish1A/1B/1C_Check` (`0x100bf560`..`0x100c0510`).
        let mut path = vec![[0.0, 0.0, 0.0], [50.0, 0.0, 0.0], [100.0, 0.0, 0.0], [150.0, 0.0, 0.0]];
        let removed = polish_nav_path_nodes(PolishProc::Polish1B, 4.0, &[], &mut path, 0, |_, _| true);
        assert_eq!(removed, 2);
        assert_eq!(path.len(), 2);

        // `AICallback_Say_event_entry` (`0x100c42a0`) 5s / 3-burst throttle.
        let bank = BotSayBank::parse_ini(b"KIC \"Nice shot!\"\r\nKIC \"Boom!\"\n");
        assert_eq!(bank.kic, vec!["Nice shot!", "Boom!"]);
        let mut last = -10.0;
        let mut burst = 0;
        assert!(bank.try_pick_kill_line(1.0, &mut last, &mut burst, 0.1).is_some());
        assert!(bank.try_pick_kill_line(2.0, &mut last, &mut burst, 0.6).is_some());
        assert!(bank.try_pick_kill_line(3.0, &mut last, &mut burst, 0.1).is_some());
        assert!(bank.try_pick_kill_line(4.0, &mut last, &mut burst, 0.1).is_none());
        assert!(bank.try_pick_kill_line(6.1, &mut last, &mut burst, 0.1).is_some());
    }

    #[test]
    fn combat_weapons_profiles_and_waypoint_selectors_match_og() {
        // `ScoreWeaponRangeEffectiveness` (`0x100bf0a0`).
        assert!((score_weapon_range_effectiveness(4, 1500.0) - 1.0).abs() < 1e-5);
        assert!((score_weapon_range_effectiveness(5, 500.0) - 1.0).abs() < 1e-5);
        assert!((score_weapon_range_effectiveness(5, 1500.0) - 0.5).abs() < 1e-5);
        assert!((score_weapon_range_effectiveness(7, 3500.0) - 0.5).abs() < 1e-5);
        assert_eq!(score_weapon_range_effectiveness(2, 600.0), 0.0);

        // `EvaluateBotFightingWeaponScores` (`0x100b9760`) & `BotSelectCombatWeapons_*`.
        let mut owned = [true, true, false, false, true, false, false, true, false];
        let ammo = [999, 100, 0, 0, 10, 0, 0, 60, 0];
        let inp = CombatWeaponEvalInput {
            persona: BotItemPersona::Lr300,
            health: 100.0,
            distance: 1200.0,
            dz_bot_minus_enemy: 200.0,
            visible: true,
            active_weapon: 0,
            owned_weapons: owned,
            ammo,
            skill: 5,
            gravity: 800.0,
            sonic_shot_size: 20,
            pistol_hspread: 128,
            pistol_vspread: 128,
            shotgun_hspread: 512,
            shotgun_vspread: 512,
            max_lead_dist: 4000.0,
        };
        let res = evaluate_bot_combat_weapons_and_profiles(&inp);
        assert_eq!(res.selected_profile, CombatSubMode::Duel);
        assert_eq!(res.selected_weapon, 4); // Lr300 picks Rifle at 1200u high ground.

        // Generic Elektra fix: chooses real weapon ID 7 instead of OG typo 6.
        owned[4] = false;
        owned[1] = false;
        let gen_res = evaluate_bot_combat_weapons_and_profiles(&CombatWeaponEvalInput {
            persona: BotItemPersona::Generic,
            distance: 800.0,
            owned_weapons: owned,
            ..inp
        });
        assert_eq!(gen_res.selected_weapon, 7);

        // `Fighting_Control_Think` (`0x100bbfc0` + per-bot).
        assert!((fighting_control_think_enemy_score(BotItemPersona::Baster, 20.0, true, 100.0, false, 5)
            - (80.0 + 100.0 + (400.0 - 0.25) + (95.0 - 100.0))).abs() < 1e-2);

        // `FightingEvas/Pros/Duel_Check` (`0x100bc3d0`/`0x100bd240`/`0x100be3f0`).
        assert!(check_combat_submode_valid(CombatSubMode::Pros, 200.0, 400.0, false, 15.0));
        assert!(!check_combat_submode_valid(CombatSubMode::Duel, 200.0, 200.0, false, 3.0));
        assert!(!check_combat_submode_valid(CombatSubMode::Evas, 200.0, 50.0, true, 0.0));

        // Evas / Duel / Pros waypoint selectors.
        let mk = |origin, neighbors: Vec<usize>, poi_type| PatrolPoint {
            origin, neighbors, poi_type, env_point_count: 8, ..Default::default()
        };
        let graph = vec![
            mk([0.0, 0.0, 0.0], vec![1, 2], 0),
            mk([200.0, 0.0, 0.0], vec![0], 0),
            mk([-200.0, 0.0, 0.0], vec![0], 0),
        ];
        assert_eq!(
            select_fighting_evas_waypoint(BotItemPersona::Baster, &graph, [0.0; 3], false, [200.0, 0.0, 0.0], &[]),
            Some([-200.0, 0.0, 0.0])
        );
        assert!(select_fighting_duel_waypoint(BotItemPersona::Ron, &graph, [0.0; 3], false, [200.0, 0.0, 0.0], [-1.0, 0.0, 0.0], 1).is_some());
        assert!(select_fighting_pros_waypoint_for_persona(
            BotItemPersona::Baster, &graph, [0.0; 3], false, [200.0, 0.0, 0.0], [-1.0, 0.0, 0.0], 1, &FightingProsParams::default()
        ).is_some());
    }

    #[test]
    fn enemy_state_predict_update_attack_and_item_event_match_og() {
        assert_eq!(enemy_state_update_cadence(0), (2.5, 96.0));
        assert_eq!(enemy_state_update_cadence(9), (0.2, 20.0));
        assert!(!try_record_enemy_event_position(0, 0.90));
        assert!(try_record_enemy_event_position(9, 0.50));
        assert!(check_attack_awareness(32.0, -1.0));
        assert!(check_attack_awareness(100.0, 0.1));
        assert!(!check_attack_awareness(100.0, -0.5));
        assert_eq!(nearest_items_fail_skip_prob(2, 5.0), 0.0);
        assert!((nearest_items_fail_skip_prob(3, 10.0) - 0.6).abs() < 1e-4);
        assert_eq!(nearest_items_fail_skip_prob(3, 25.0), 0.4);
        assert!(find_item_event_new_item_fp(48, 0.0, 0.0, Some(4.0), true)
            > find_item_event_new_item_fp(48, 0.0, 0.0, Some(4.0), false));
        let graph = vec![
            PatrolPoint { origin: [0.0, 0.0, 0.0], neighbors: vec![1, 2], ..Default::default() },
            PatrolPoint { origin: [100.0, 0.0, 0.0], neighbors: vec![3], ..Default::default() },
            PatrolPoint { origin: [-100.0, 0.0, 0.0], neighbors: vec![], ..Default::default() },
            PatrolPoint { origin: [200.0, 0.0, 0.0], neighbors: vec![], ..Default::default() },
        ];
        assert_eq!(predict_enemy_position(&graph, [0.0; 3], [200.0, 0.0, 0.0], 1.2, 5, 2.5), [200.0, 0.0, 0.0]);
    }

    #[test]
    fn milestone4_rules_and_find_item_branches_match_og() {
        // `R_*_BaseGetItem` respawn penalty
        assert_eq!(base_get_item_respawn_penalty(0.0), 0.0);
        assert_eq!(base_get_item_respawn_penalty(3.0), -800.0);
        assert_eq!(base_get_item_respawn_penalty(6.0), -1500.0);

        // `R_*_BaseGetItem` combat deltas (Generic subtype 4 is 0; per-bot subtype 4 active)
        assert_eq!(base_get_item_combat_score_delta(BotItemPersona::Generic, 4, 30.0, 10, 0, 100.0, 80.0, 100.0, true), 0.0);
        assert!((base_get_item_combat_score_delta(BotItemPersona::Baster, 4, 30.0, 10, 0, 100.0, 80.0, 100.0, true) - 80.0).abs() < 1e-3);
        assert!((base_get_item_combat_score_delta(BotItemPersona::Mario, 4, 30.0, 10, 0x174, 100.0, 80.0, 100.0, true) - (-120.0)).abs() < 1e-3);
        assert!((base_get_item_combat_score_delta(BotItemPersona::Ron, 4, 30.0, 10, 0x172, 100.0, 80.0, 100.0, true) - (-90.0)).abs() < 1e-3);
        assert!((mario_base_get_item_dom_delta(0, 10, 20.0) - (-100.0)).abs() < 1e-3);

        // Dropped item & CTF flag modifiers
        let ow = [false; 9];
        let ammo = [0; 9];
        assert!((apply_dropped_item_goal_modifier(BotItemPersona::Gregor, 0x0e, true, false, &ow, &ammo, 100.0) - (-2800.0)).abs() < 1e-3);
        assert!((apply_dropped_item_goal_modifier(BotItemPersona::Mario, 0x16, true, true, &ow, &ammo, 100.0) - 550.0).abs() < 1e-3);
        assert_eq!(ctf_flag_item_goal_score(0x22, 1), 500.0);
        assert_eq!(ctf_flag_item_goal_score(0x22, 2), 0.0);

        // `R_*_TakeItem` walk & DOM deltas
        assert_eq!(take_item_walk_score_delta(BotItemPersona::Generic, 50.0), -250.0);
        assert_eq!(take_item_walk_score_delta(BotItemPersona::Baster, 50.0), -400.0);
        assert!((take_item_dom_score_delta(BotItemPersona::Mario, 100.0, 0, 0, 100.0) - (-205.0)).abs() < 1e-3);
        assert!((take_item_dom_score_delta(BotItemPersona::Lr300, 100.0, 0, 10, 20.0) - (-100.0)).abs() < 1e-3);

        // `R_*_Fighting` Generic item scoring, walk delta, hysteresis, third-party
        let mut g_ammo = [0; 9];
        g_ammo[7] = 25;
        assert!((fighting_item_score_delta_for_persona(BotItemPersona::Generic, 0x0b, 10.0, 7, &ow, false, &g_ammo) - 500.0).abs() < 1e-3);
        assert!((fighting_item_score_delta_for_persona(BotItemPersona::Generic, 0x16, 10.0, 1, &ow, false, &g_ammo) - 250.0).abs() < 1e-3);
        assert_eq!(fighting_walk_score_delta(BotItemPersona::Generic), -400.0);
        assert!((fighting_skill_hysteresis_delta(BotItemPersona::Baster, 0.1, 5) - (-1422.0)).abs() < 1e-3);
        assert_eq!(fighting_non_visible_candidate_penalty(false), -250.0);
        assert_eq!(lr300_fighting_third_party_delta(100.0, 200.0, false), 100.0);
        assert_eq!(lr300_fighting_third_party_delta(100.0, 200.0, true), -100.0);
        assert_eq!(lr300_fighting_third_party_delta(600.0, 100.0, true), 400.0);

        // `R_Mario_FightingEvas`, `fighting_submode_other_sentence_penalty`, `R_BaseOrgCtrl`, `FindItem_Think`
        assert_eq!(mario_fighting_evas_hp_armor_penalty(60.0, 20), -120.0);
        assert_eq!(fighting_submode_other_sentence_penalty(9), -1000.0);
        assert_eq!(fighting_submode_other_sentence_penalty(6), 0.0);
        assert_eq!(base_org_ctrl_breakaway_nav_flag_penalty(true, 0), -400.0);
        assert_eq!(mario_find_item_respawn_arrival_boost(2.0, 1.5), (1.5 * 0.1, 1.5 * 3.0));
        assert!((find_item_walk_sibling_score(0.25) - 300.0).abs() < 1e-3);
        assert!((find_item_walk_sibling_score(2.0) - 36.0).abs() < 1e-3);
    }

    #[test]
    fn milestone5_ctf_dom_and_assault_callbacks_match_og() {
        // CTF
        assert!((ctf_main_enemy_score_delta(3, true, true, 100.0, true, false) - (350.0 + 200.0 - 3450.0 + 450.0)).abs() < 1e-3);
        assert_eq!(ctf_main_walk_score_delta(true, 1), -5000.0);
        assert_eq!(ctf_main_walk_score_delta(true, 6), 0.0);
        assert_eq!(ctf_carrier_enemy_score_delta(2, false, true, false), (0.0, true));
        assert_eq!(ctf_carrier_enemy_score_delta(1, true, false, false), (100.0, false));
        assert_eq!(ctf_carrier_walk_score_delta(3), 400.0);
        assert_eq!(ctf_flag_return_enemy_score_delta(true), 800.0);
        assert_eq!(ctf_base_defender_walk_score_delta(300.0), -2000.0);
        assert!((ctf_main_event_dropped_flag_boost(0).1 - 8.0 * 8.0 * 0.07).abs() < 1e-4);

        // DOM Commander state machine
        let mut cmd = DomCommanderState::default();
        let actors = [
            DomActorSnapshot { id: 1, team: 1, alive: true, health: 100.0, armor: 50, has_usable_weapon: true },
            DomActorSnapshot { id: 2, team: 1, alive: true, health: 100.0, armor: 50, has_usable_weapon: true },
            DomActorSnapshot { id: 3, team: 1, alive: true, health: 100.0, armor: 50, has_usable_weapon: true },
        ];
        cmd.update_team(1, &actors, &[0, 1], 1);
        assert_eq!(cmd.assignment(1, 1).role, DomRole::AttackEnemyPoints);
        assert_eq!(cmd.assignment(1, 2).role, DomRole::OwnerDefender);
        assert_eq!(cmd.assignment(1, 2).escort_owner, Some(1));
        assert_eq!(cmd.assignment(1, 3).role, DomRole::PointsDefender);
        assert_eq!(cmd.assignment(1, 3).defend_points, [Some(0), Some(1)]);
        // Dead actor is demoted.
        let dead_actors = [
            DomActorSnapshot { id: 1, alive: false, ..actors[0] },
            actors[1],
            actors[2],
        ];
        cmd.update_team(1, &dead_actors, &[0, 1], 1);
        assert_eq!(cmd.assignment(1, 1).role, DomRole::FreeWalker);
        // Visible-waypoint scoring (`pCVar14->nSearch_gen == g_nWaypoint_search_gen`).
        assert!(dom_attack_enemy_points_score(Some(5), 500.0, true, 0, false, false, true, 0)
            > dom_attack_enemy_points_score(Some(5), 500.0, false, 2, true, false, false, 0));
        // Non-visible scoring verified against OG `tmm_dom` `LR300*.log` frame `00007.0`.
        assert!((dom_attack_enemy_points_score(None, 907.45, true, 0, true, true, true, 0) - 3314.9).abs() < 1e-2);
        assert_eq!(dom_attack_enemy_points_score(None, 2000.0, true, 0, false, false, true, 0), 2500.0);
        assert_eq!(dom_attack_enemy_points_score(None, 200.0, false, 0, false, false, false, 0), 7200.0);
        assert_eq!(dom_attack_enemy_points_score(None, 2000.0, false, 0, false, false, false, 15), -12000.0);
        assert!(dom_owner_defender_point_in_range([0.0; 3], [300.0, 0.0, 0.0]));
        assert!(!dom_owner_defender_point_in_range([0.0; 3], [600.0, 0.0, 0.0]));

        // Assault
        assert_eq!(ass_main_walk_score_delta(true, 1), -5000.0);
        assert!((ass_base_defender_enemy_score_delta(4, 1500.0, 1000.0, false, false, false, false) - (-200.0)).abs() < 1e-3);
        assert!(ass_base_defender_should_return(1000.0, true, false));
        assert!(!ass_base_defender_should_return(1000.0, true, true));
        assert!(!ass_carrier_check_ready(10.0, 13.5));
        assert!(ass_carrier_check_ready(10.0, 14.0));
    }

    #[test]
    fn legacy_og_bugs_flag_toggles_all_bot_logic_fixes() {
        assert!(!legacy_og_bugs_enabled());

        // 1. Generic EvaluateBotFightingWeaponScores Elektra typo (`7` -> `6`).
        let mut ow = [false; 9];
        ow[0] = true;
        ow[7] = true;
        let mut ammo = [0; 9];
        ammo[7] = 50;
        let inp = CombatWeaponEvalInput {
            persona: BotItemPersona::Generic,
            distance: 300.0,
            dz_bot_minus_enemy: 0.0,
            health: 100.0,
            skill: 5,
            active_weapon: 0,
            visible: true,
            owned_weapons: ow,
            ammo,
            sonic_shot_size: 20,
            gravity: 800.0,
            max_lead_dist: 2048.0,
            pistol_hspread: 0,
            pistol_vspread: 0,
            shotgun_hspread: 0,
            shotgun_vspread: 0,
        };
        assert_eq!(evaluate_bot_combat_weapons_and_profiles(&inp).selected_weapon, 7);
        {
            let _g = ScopedLegacyOgBugs::enter(true);
            assert_eq!(evaluate_bot_combat_weapons_and_profiles(&inp).selected_weapon, 6);
        }

        // 2. EvaluateEnemyThreatPower HB active bit (0x20) & Elektra ammo slot (ammo[5]).
        let mut ow_t = [false; 9];
        ow_t[5] = true;
        ow_t[6] = true;
        ow_t[7] = true;
        let mut ammo_t = [0; 9];
        ammo_t[5] = 10;
        ammo_t[6] = 0;
        ammo_t[7] = 25;
        let fixed_hb = evaluate_enemy_threat_power([0.0; 3], 6, &ow_t, &ammo_t);
        let fixed_el = evaluate_enemy_threat_power([0.0; 3], 7, &ow_t, &ammo_t);
        {
            let _g = ScopedLegacyOgBugs::enter(true);
            let leg_hb = evaluate_enemy_threat_power([0.0; 3], 6, &ow_t, &ammo_t);
            let leg_el = evaluate_enemy_threat_power([0.0; 3], 7, &ow_t, &ammo_t);
            assert!(leg_hb > fixed_hb - 60.0 + 90.0 - 1.0, "expected legacy HB bonus from RL bit: {leg_hb} vs {fixed_hb}");
            assert!((fixed_el - leg_el - 60.0).abs() < 1e-3, "expected legacy Elektra to read ammo[5]=10 vs ammo[7]=25: {fixed_el} vs {leg_el}");
        }

        // 3. CheckEntityNeedsItemOrAmmo fallthrough (0x0e -> 0x12).
        let mut ow_n = [false; 9];
        ow_n[2] = true;
        let mut ammo_n = [0; 9];
        ammo_n[2] = 50;
        let eval_in = BotItemEvalInput {
            health: 100.0,
            armor: 0,
            has_medipack: false,
            owned_weapons: ow_n,
            ammo: ammo_n,
            has_usable_weapon: true,
            item_staleness: 0.0,
            enemy_unseen_time: 0.0,
            hurt_damage: 0.0,
            sonic_shot_size: 20,
        };
        assert!(check_entity_needs_item_or_ammo(0x0e, &eval_in));
        {
            let _g = ScopedLegacyOgBugs::enter(true);
            assert!(!check_entity_needs_item_or_ammo(0x0e, &eval_in));
        }

        // 4. OTHER_Deviation_Think bitmask-vs-index bug.
        let mut prof = BotIdealProfile::default();
        prof.enemy_critical_weapon = 1 << 5; // bitmask for RL
        prof.enemy_weapon_danger = 10.0;
        prof.enemy_vis_danger = 2.0;
        let d_fixed = prof.deviation_danger(500.0, true, Some(5));
        {
            let _g = ScopedLegacyOgBugs::enter(true);
            let d_leg = prof.deviation_danger(500.0, true, Some(5));
            assert!(d_leg > d_fixed);
        }

        // 5. R_Lr300_TakeItem double-count.
        let lr_fixed = take_item_score_delta_for_persona(
            BotItemPersona::Lr300, 100.0, 50.0, false, 100.0, 100.0, true, 120.0, 1.5, 0.0, true, true, 0,
        );
        {
            let _g = ScopedLegacyOgBugs::enter(true);
            let lr_leg = take_item_score_delta_for_persona(
                BotItemPersona::Lr300, 100.0, 50.0, false, 100.0, 100.0, true, 120.0, 1.5, 0.0, true, true, 0,
            );
            assert!((lr_fixed - 0.0).abs() < 1e-3);
            assert!((lr_leg - 300.0).abs() < 1e-3);
        }
    }

    #[test]
    fn compute_og_waypoint_node_cost_matches_1010efa0() {
        let base = PatrolPoint { poi_type: 6, radius: 96.0, ..Default::default() };
        assert!((compute_og_waypoint_node_cost(&base) - (96.0 / 384.0 + 0.5)).abs() < 1e-5);

        let tp = PatrolPoint { has_teleport: true, ..base.clone() };
        assert!((compute_og_waypoint_node_cost(&tp) - (96.0 / 384.0 + 0.5) * 0.1).abs() < 1e-5);

        let jp = PatrolPoint { has_jumppad: true, ..base.clone() };
        assert!((compute_og_waypoint_node_cost(&jp) - (96.0 / 384.0 + 0.5) * 0.2).abs() < 1e-5);

        let ladder = PatrolPoint { poi_type: 7, ..Default::default() };
        assert!((compute_og_waypoint_node_cost(&ladder) - 4.5).abs() < 1e-5);

        let p8 = PatrolPoint { poi_type: 8, ..Default::default() };
        assert!((compute_og_waypoint_node_cost(&p8) - 0.2).abs() < 1e-5);

        let hurt = PatrolPoint { poi_type: 0, has_trigger_hurt: true, ..Default::default() };
        assert!((compute_og_waypoint_node_cost(&hurt) - 3.5).abs() < 1e-5);

        let shallow_water = PatrolPoint {
            origin: [0.0, 0.0, 0.0],
            poi_type: 0,
            has_water: true,
            water_level: Some(2.0),
            ..Default::default()
        };
        assert!((compute_og_waypoint_node_cost(&shallow_water) - 4.0).abs() < 1e-5);

        let deep_water = PatrolPoint {
            origin: [0.0, 0.0, 0.0],
            poi_type: 0,
            has_water: true,
            water_level: Some(40.0),
            ..Default::default()
        };
        assert!((compute_og_waypoint_node_cost(&deep_water) - 6.0).abs() < 1e-5);
    }

    #[test]
    fn visible_waypoints_cache_enforces_func_door_one_way_links() {
        let rmp = br#"
{
"classname" "refpoint"
"num" "1"
"origin" "0 0 0"
"nofneis" "0"
"referenceneis" ""
"nmgmlinks" "1"
"mgmlink0" "2 0"
}
{
"classname" "refpoint"
"num" "2"
"origin" "0 0 10"
"groundclass" "func_door"
"nofneis" "0"
"referenceneis" ""
"nmgmframes" "2"
"mgmframe0" "0 0 0 0 0 0 1 1 1"
"mgmframe1" "0 0 0 0 0 200 0 1 3"
}
{
"classname" "refpoint"
"num" "3"
"origin" "0 0 200"
"nofneis" "0"
"referenceneis" ""
"nmgmlinks" "1"
"mgmlink0" "2 1"
}
"#;
        let graph = patrol_graph(rmp).expect("parse mover graph");
        assert_eq!(graph[1].resolved_mgm_frame_targets, vec![0, 2]);
        assert_eq!(graph[1].resolved_mgm_frame_exits, vec![2]);

        let mut fwd = VisibleWaypointsCache::default();
        fwd.refresh(&graph, 0);
        assert_eq!(fwd.hops.get(&0), Some(&0));
        assert_eq!(fwd.hops.get(&1), Some(&1));
        assert_eq!(fwd.hops.get(&2), Some(&2));

        let mut rev = VisibleWaypointsCache::default();
        rev.refresh(&graph, 2);
        assert_eq!(rev.hops.get(&2), Some(&0));
        assert_eq!(rev.hops.get(&1), None, "top node must not enter func_door via state!=1 frame");
        assert_eq!(rev.hops.get(&0), None, "top node must not reach bottom node backward");
    }

    #[test]
    fn og_check_attack_aim_hit_matches_100c55f0() {
        assert!(og_check_attack_aim_hit(0.0, -1.0));
        assert!(og_check_attack_aim_hit(63.9, -1.0));

        assert!(og_check_attack_aim_hit(100.0, 0.01));
        assert!(!og_check_attack_aim_hit(100.0, -0.01));

        // dist = 1000: (1_000_000 - 16_384) * 2e-7 = 0.1967232
        assert!(!og_check_attack_aim_hit(1000.0, 0.19));
        assert!(og_check_attack_aim_hit(1000.0, 0.20));

        // dist = 2500 (clamped to 2000): (4_000_000 - 16_384) * 2e-7 = 0.7967232
        assert!(!og_check_attack_aim_hit(2500.0, 0.79));
        assert!(og_check_attack_aim_hit(2500.0, 0.80));
    }
}

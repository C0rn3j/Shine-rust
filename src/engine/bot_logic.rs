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

/// Reference-point links from a shipped BotMaps file. These are used as an
/// approximate patrol graph, not as a reconstruction of the native AI.
#[derive(Clone, Debug)]
pub struct PatrolPoint {
    pub origin: [f32; 3],
    pub neighbors: Vec<usize>,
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
}

pub fn patrol_graph(input: &[u8]) -> Option<Vec<PatrolPoint>> {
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
        let neighbors: Vec<u32> = text(b"referenceneis").unwrap_or("").split_ascii_whitespace()
            .map(str::parse).collect::<Result<_, _>>().ok()?;
        if neighbors.len() < count.min(30) { return None; }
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
        if ids.insert(id, pending.len()).is_some() { return None; }
        pending.push((
            [coords[0], coords[1], coords[2]],
            neighbors.into_iter().take(count.min(30)).collect::<Vec<_>>(),
            radius,
            has_trigger_hurt,
            has_breakaway,
            has_teleport,
            has_jumppad,
            has_door_trigger,
            has_water,
        ));
    }
    if pending.is_empty() { return None; }
    pending.into_iter().map(|(origin, neighbors, radius, has_trigger_hurt, has_breakaway, has_teleport, has_jumppad, has_door_trigger, has_water)| {
        Some(PatrolPoint {
            origin,
            neighbors: neighbors.into_iter()
                .map(|id| ids.get(&id).copied()).collect::<Option<_>>()?,
            radius,
            has_trigger_hurt,
            has_breakaway,
            has_teleport,
            has_jumppad,
            has_door_trigger,
            has_water,
        })
    }).collect()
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
    pub jump_forward_weight: f32,
    pub jump_backward_weight: f32,
    pub jump_left_weight: f32,
    pub jump_right_weight: f32,
    pub stop_weight: f32,
    pub no_change_weight: f32,
    pub enemy_predict_min_pause: f32,
    pub base_skill_override: Option<u8>,
}

impl Default for BotIdealProfile {
    fn default() -> Self {
        Self {
            enemy_critical_dist: 512.0,
            bot_enemy_danger: 1.2,
            enemy_dist_danger: 0.8,
            enemy_vis_danger: 0.25,
            enemy_weapon_danger: 1.1,
            jump_forward_weight: 70.0,
            jump_backward_weight: 150.0,
            jump_left_weight: 150.0,
            jump_right_weight: 150.0,
            stop_weight: 60.0,
            no_change_weight: 55.0,
            enemy_predict_min_pause: 2.5,
            base_skill_override: None,
        }
    }
}

impl BotIdealProfile {
    /// Extract parameter overrides from parsed `AI_Ideal_*` entities.
    pub fn from_entities(entities: &[LogicEntity]) -> Self {
        fn parse_f32(ent: &LogicEntity, key: &[u8]) -> Option<f32> {
            std::str::from_utf8(ent.get(key)?).ok()?.trim().parse::<f32>().ok().filter(|v| v.is_finite())
        }
        let mut p = Self::default();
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
        }
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_records_and_bytes() {
        let entities = parse(b"// comment\n{ \"classname\" \"AI_Ideal_Rule\" \"name\" \"a//b\" \"NAME\" \"\xff\" }").unwrap();
        assert_eq!(entities[0].get(b"CLASSNAME"), Some(&b"AI_Ideal_Rule"[..]));
        assert_eq!(entities[0].get(b"name"), Some(&b"\xff"[..]));
        assert_eq!(entities[0].fields.len(), 3);
    }

    #[test]
    fn rejects_incomplete_records() {
        for input in [&b"{"[..], &b"{ \"key\" }"[..], &b"{ \"key\" \"value"[..], &b"garbage"[..]] {
            assert!(parse(input).is_err());
        }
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
        assert_eq!(load("baster.map").jump_backward_weight, 350.0);
        assert_eq!(load("ron.map").enemy_critical_dist, 400.0);
    }
}

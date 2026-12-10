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
    fn parses_shipped_logic_when_assets_are_available() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        for name in ["mario.map", "baster.map", "Gregor.map", "Lr300.map", "ron.map"] {
            let data = std::fs::read(std::path::Path::new(&dir).join("Scripts").join(name)).unwrap();
            let entities = parse(&data).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            assert!(entities.iter().any(|e| e.get(b"classname") == Some(&b"AI_Ideal_Instruction"[..])), "{name}");
        }
    }
}

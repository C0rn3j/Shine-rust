#[derive(Clone, Copy)]
pub(super) struct Token<'a> {
    pub text: &'a [u8],
    pub line: usize,
    quoted: bool,
}

pub(super) struct Lexer<'a> {
    rest: &'a [u8],
    line: usize,
    pending: Option<Token<'a>>,
}

fn delimiter(b: u8) -> bool {
    matches!(b, b'{' | b'}' | b'(' | b')')
}

impl<'a> Lexer<'a> {
    pub fn new(rest: &'a [u8]) -> Self {
        Self {
            rest,
            line: 1,
            pending: None,
        }
    }

    pub fn error(&self, message: &str) -> String {
        format!("line {}: {message}", self.line)
    }

    pub fn line(&self) -> usize {
        self.line
    }

    fn advance(&mut self, count: usize) {
        self.line += self.rest[..count].iter().filter(|&&b| b == b'\n').count();
        self.rest = &self.rest[count..];
    }

    fn read_token(&mut self) -> Result<Option<Token<'a>>, String> {
        loop {
            let Some(&first) = self.rest.first() else {
                return Ok(None);
            };
            if first.is_ascii_whitespace() {
                self.advance(1);
            } else if matches!(first, b';' | b'#') || self.rest.starts_with(b"//") {
                self.advance(
                    self.rest
                        .iter()
                        .position(|&b| b == b'\n')
                        .unwrap_or(self.rest.len()),
                );
            } else if self.rest.starts_with(b"/*") {
                let end = self.rest[2..]
                    .windows(2)
                    .position(|w| w == b"*/")
                    .ok_or_else(|| self.error("unterminated block comment"))?;
                self.advance(end + 4);
            } else {
                break;
            }
        }
        let line = self.line;
        let bytes = self.rest;
        let quoted = bytes[0] == b'"';
        let text = if quoted {
            let len = bytes[1..]
                .iter()
                .position(|&b| b == b'"')
                .ok_or_else(|| self.error("unterminated quoted string"))?;
            self.advance(len + 2);
            &bytes[1..1 + len]
        } else {
            let len = bytes
                .iter()
                .position(|&b| b.is_ascii_whitespace() || delimiter(b) || matches!(b, b';' | b'"'))
                .unwrap_or(bytes.len())
                .max(1);
            self.advance(len);
            &bytes[..len]
        };
        if text.len() >= 1024 || text.contains(&0) {
            return Err(format!("line {line}: oversized token or embedded NUL"));
        }
        if !quoted && text == b"$include" {
            return Err(self.error("$include is not supported yet"));
        }
        Ok(Some(Token { text, line, quoted }))
    }

    pub fn peek(&mut self) -> Result<Option<Token<'a>>, String> {
        if self.pending.is_none() {
            self.pending = self.read_token()?;
        }
        Ok(self.pending)
    }

    pub fn require_line(&mut self, line: usize) -> Result<(), String> {
        if self.peek()?.is_some_and(|token| token.line == line) {
            Ok(())
        } else {
            Err(format!("line {line}: missing value on same line"))
        }
    }

    pub fn take(&mut self, expected: &[u8]) -> Result<bool, String> {
        if self
            .peek()?
            .is_some_and(|t| !t.quoted && t.text.eq_ignore_ascii_case(expected))
        {
            self.pending = None;
            return Ok(true);
        }
        Ok(false)
    }

    pub fn expect(&mut self, expected: &[u8]) -> Result<(), String> {
        if !self.take(expected)? {
            return Err(self.error(&format!("expected '{}'", String::from_utf8_lossy(expected))));
        }
        Ok(())
    }

    pub fn word(&mut self) -> Result<&'a [u8], String> {
        let token = self
            .peek()?
            .ok_or_else(|| self.error("unexpected end of map"))?;
        if !token.quoted && delimiter(token.text[0]) {
            return Err(self.error("expected a value"));
        }
        self.pending = None;
        Ok(token.text)
    }

    pub fn integer(&mut self) -> Result<i32, String> {
        std::str::from_utf8(self.word()?)
            .ok()
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| self.error("expected a 32-bit integer"))
    }

    pub fn float(&mut self) -> Result<f32, String> {
        std::str::from_utf8(self.word()?)
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .ok_or_else(|| self.error("expected a finite number"))
    }
}

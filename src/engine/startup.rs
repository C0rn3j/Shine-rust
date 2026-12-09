//! Portable candidates for startup data handling. These do not replace DLL calls.

/// Split a NUL-terminated WinMain command line in place as ShineRun does.
///
/// Returned offsets point into `command`; argv[0] is supplied by the caller.
/// The byte comparisons use the original signed `char` interpretation.
pub fn split_command_line(command: &mut [u8]) -> Vec<usize> {
    let mut result = Vec::new();
    let mut pos = 0;
    while pos < command.len() && command[pos] != 0 && result.len() < 49 {
        while pos < command.len() && command[pos] != 0
            && !((b'!'..=b'~').contains(&command[pos]))
        {
            pos += 1;
        }
        if pos == command.len() || command[pos] == 0 {
            break;
        }
        result.push(pos);
        while pos < command.len() && command[pos] != 0
            && (command[pos] as i8) > b' ' as i8 && command[pos] != 0x7f
        {
            pos += 1;
        }
        if pos == command.len() || command[pos] == 0 {
            break;
        }
        command[pos] = 0;
        pos += 1;
    }
    result
}

/// The `-safe` test in InitializeCommandLineArguments is case-sensitive,
/// unlike subsequent option lookup.
pub fn safe_options(args: &[&[u8]]) -> &'static [&'static [u8]] {
    if args.iter().any(|arg| *arg == b"-safe") {
        &[b"-stdvid", b"-nolan", b"-nosound", b"-nocdaudio", b"-nojoy", b"-nomouse"]
    } else {
        &[]
    }
}

/// Return the first matching option index, excluding argv[0].
pub fn find_option(args: &[&[u8]], option: &[u8]) -> Option<usize> {
    args.iter().enumerate().skip(1)
        .find_map(|(i, arg)| arg.eq_ignore_ascii_case(option).then_some(i))
}

/// An ordered, byte-oriented subset of the engine's configuration format.
/// Encoded/multiline values and malformed records are deliberately rejected.
#[derive(Debug, PartialEq, Eq)]
pub struct Config {
    sections: Vec<Section>,
}

#[derive(Debug, PartialEq, Eq)]
struct Section {
    name: Vec<u8>,
    entries: Vec<(Vec<u8>, Vec<u8>)>,
}

fn trim_horizontal(mut bytes: &[u8]) -> &[u8] {
    while matches!(bytes.first(), Some(b' ' | b'\t')) {
        bytes = &bytes[1..];
    }
    while matches!(bytes.last(), Some(b' ' | b'\t')) {
        bytes = &bytes[..bytes.len() - 1];
    }
    bytes
}

impl Config {
    /// Parse ordinary text records; return the first unsupported line number.
    /// This is not a replacement for the original parser's encoded-data mode.
    pub fn parse_text(input: &[u8]) -> Result<Self, usize> {
        let mut sections: Vec<Section> = Vec::new();
        for (index, line) in input.split(|&b| b == b'\n').enumerate() {
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            let line = trim_horizontal(line);
            if line.is_empty() || line[0] == b';' {
                continue;
            }
            if line.contains(&0) || line.len() >= 0x3ff {
                return Err(index + 1);
            }
            if line[0] == b'[' {
                let Some(end) = line.iter().position(|&b| b == b']') else {
                    return Err(index + 1);
                };
                sections.push(Section {
                    name: trim_horizontal(&line[1..end]).to_vec(),
                    entries: Vec::new(),
                });
            } else {
                let Some(eq) = line.iter().position(|&b| b == b'=') else {
                    return Err(index + 1);
                };
                let Some(section) = sections.last_mut() else {
                    return Err(index + 1);
                };
                let value = trim_horizontal(&line[eq + 1..]);
                if value.is_empty() {
                    return Err(index + 1);
                }
                section.entries.push((trim_horizontal(&line[..eq]).to_vec(), value.to_vec()));
            }
        }
        Ok(Self { sections })
    }

    /// Lenient INI parser for UI files like `Interface.ini` that contain empty values (`Text =`).
    pub fn parse_text_lenient(input: &[u8]) -> Self {
        let mut sections: Vec<Section> = Vec::new();
        for line in input.split(|&b| b == b'\n') {
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            let line = trim_horizontal(line);
            if line.is_empty() || line[0] == b';' || line[0] == b'#' {
                continue;
            }
            if line[0] == b'[' {
                if let Some(end) = line.iter().position(|&b| b == b']') {
                    sections.push(Section {
                        name: trim_horizontal(&line[1..end]).to_vec(),
                        entries: Vec::new(),
                    });
                }
            } else if let Some(eq) = line.iter().position(|&b| b == b'=') {
                if let Some(section) = sections.last_mut() {
                    let key = trim_horizontal(&line[..eq]).to_vec();
                    let value = trim_horizontal(&line[eq + 1..]).to_vec();
                    section.entries.push((key, value));
                }
            }
        }
        Self { sections }
    }

    /// First case-insensitive section and first case-insensitive key match.
    pub fn get(&self, section: &[u8], key: &[u8]) -> Option<&[u8]> {
        self.sections.iter().find(|s| s.name.eq_ignore_ascii_case(section))
            .and_then(|s| s.entries.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)))
            .map(|(_, value)| value.as_slice())
    }

    /// Iterate every key/value in the first matching section in file order.
    pub fn entries(&self, section: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
        self.sections.iter().find(|s| s.name.eq_ignore_ascii_case(section))
            .into_iter().flat_map(|s| s.entries.iter())
            .map(|(key, value)| (key.as_slice(), value.as_slice()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(input: &[u8]) -> Vec<Vec<u8>> {
        let mut bytes = input.to_vec();
        bytes.push(0);
        let offsets = split_command_line(&mut bytes);
        offsets.into_iter().map(|offset| {
            bytes[offset..].iter().copied().take_while(|b| *b != 0).collect()
        }).collect()
    }

    #[test]
    fn delimiters_quotes_and_high_bytes() {
        assert_eq!(split(b"  -one\t\"two words\" \x80z\x7fend"),
                   [b"-one".to_vec(), b"\"two".to_vec(), b"words\"".to_vec(),
                    b"z".to_vec(), b"end".to_vec()]);
    }

    #[test]
    fn max_49_arguments_after_argv_zero() {
        let input = vec![b'x', b' '].repeat(60);
        assert_eq!(split(&input).len(), 49);
    }

    #[test]
    fn safe_and_option_lookup_have_different_case_rules() {
        assert_eq!(safe_options(&[b"game", b"-safe"]).len(), 6);
        assert!(safe_options(&[b"game", b"-SAFE"]).is_empty());
        assert_eq!(find_option(&[b"-safe", b"-LISTEN", b"-listen"], b"-listen"), Some(1));
        assert_eq!(find_option(&[b"-safe"], b"-safe"), None);
    }

    #[test]
    fn handles_empty_and_unterminated_buffers() {
        assert!(split_command_line(&mut []).is_empty());
        let mut bytes = *b"abc";
        assert_eq!(split_command_line(&mut bytes), [0]);
    }

    #[test]
    fn config_preserves_duplicates_and_non_utf8() {
        let config = Config::parse_text(b"; comment\r\n [ StartUp ]\r\n command = one \r\nCOMMAND= \xe9\r\n[startup]\ncommand=ignored\n").unwrap();
        assert_eq!(config.get(b"startup", b"COMMAND"), Some(&b"one"[..]));
        assert_eq!(config.entries(b"STARTUP").collect::<Vec<_>>(),
                   vec![(&b"command"[..], &b"one"[..]), (&b"COMMAND"[..], &b"\xe9"[..])]);
    }

    #[test]
    fn unsupported_config_does_not_silently_change_semantics() {
        assert_eq!(Config::parse_text(b"[x]\nempty=\n"), Err(2));
        assert_eq!(Config::parse_text(b"key=value\n"), Err(1));
        assert_eq!(Config::parse_text(b"[broken\n"), Err(1));
    }
}

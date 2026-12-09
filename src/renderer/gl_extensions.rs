//! Space-delimited OpenGL extension logging, without a fixed-size copy.

pub fn tokens(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    bytes.split(|&b| b == b' ').filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::tokens;

    #[test]
    fn handles_empty_and_repeated_spaces() {
        assert_eq!(tokens(b"  GL_A  GL_B ").collect::<Vec<_>>(), vec![b"GL_A", b"GL_B"]);
        assert_eq!(tokens(b"   ").count(), 0);
    }

    #[test]
    fn preserves_extensions_beyond_the_old_stack_buffer() {
        let input = vec![b"GL_extension".as_slice(); 2000].join(&b' ');
        assert!(input.len() > 0x113c);
        assert_eq!(tokens(&input).count(), 2000);
        assert_eq!(tokens(&input).last(), Some(b"GL_extension".as_slice()));
    }
}

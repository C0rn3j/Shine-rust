//! Input binding token rules recovered from the original engine.

use std::ptr;

fn token_byte(byte: u8) -> bool {
    let c = byte as i8;
    c >= b'0' as i8 && (c <= b'9' as i8 || c >= b'@' as i8)
}

/// # Safety
/// `text` must contain a reachable non-token byte and `length` must be
/// writable for four bytes. Concurrent conflicting access is forbidden.
pub unsafe fn measure(text: *const u8, length: *mut u32) -> *const u8 { unsafe {
    let mut count = 0usize;
    while token_byte(*text.add(count)) { count += 1; }
    ptr::write_unaligned(length, count as u32);
    text
}}

/// Preserves the original's potentially unterminated scan.
///
/// # Safety
/// `end` must be writable for four bytes; after initial spaces, `text` must
/// either be NUL or have a reachable token byte even if a NUL occurs first.
/// Concurrent conflicting access is forbidden.
pub unsafe fn skip(mut text: *const u8, end: *mut u32, delimiter: i32) -> *const u8 { unsafe {
    ptr::write_unaligned(end, 0);
    while *text == b' ' { text = text.add(1); }
    if (*text as i8 as i32) == delimiter || *text == 0 {
        ptr::write_unaligned(end, 1);
    }
    if *text != 0 {
        while !token_byte(*text) { text = text.add(1); }
    }
    text
}}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_byte_boundaries_and_delimiter() {
        for (byte, accepted) in [(b'/', false), (b'0', true), (b'9', true),
                                  (b':', false), (b'@', true), (0x7f, true),
                                  (0x80, false), (0xff, false)] {
            assert_eq!(token_byte(byte), accepted);
        }
        let text = b"  :foo\0";
        let mut end = 99;
        let result = unsafe { skip(text.as_ptr(), &mut end, b':' as i32) };
        assert_eq!(end, 1);
        assert_eq!(result, unsafe { text.as_ptr().add(3) });
        let mut length = 99;
        assert_eq!(unsafe { measure(result, &mut length) }, result);
        assert_eq!(length, 3);
    }
}

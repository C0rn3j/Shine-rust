use std::ptr;

/// Initialize fields of the inferred 0x5c-byte record.
///
/// # Safety
/// `object` must be writable for at least 0x5c bytes, without concurrent
/// conflicting access. It need not be aligned.
pub unsafe fn initialize_record_5c(object: *mut u8) { unsafe {
    *object.add(0x12) = 1;
    *object.add(0x1c) = 0xff;
    *object.add(0x1d) = 0xff;
    for offset in [0x20, 0x24, 0x28] {
        ptr::write_unaligned(object.add(offset).cast::<u32>(), 0);
    }
    *object.add(0x13) = 0;
    for offset in [0x34, 0x30, 0x2c, 0x3c] {
        ptr::write_unaligned(object.add(offset).cast::<u32>(), 0);
    }
    for offset in [0x40, 0x42] {
        ptr::write_unaligned(object.add(offset).cast::<u16>(), 0);
    }
    ptr::write_unaligned(object.add(0x44).cast::<u32>(), 0);
    for offset in [0x48, 0x4a] {
        ptr::write_unaligned(object.add(offset).cast::<u16>(), 0);
    }
    *object.add(0x1f) = 0;
    for offset in [0x4c, 0x50, 0x54, 0x58] {
        ptr::write_unaligned(object.add(offset).cast::<u32>(), 0);
    }
}}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initializes_only_documented_bytes() {
        let mut bytes = [0xa5; 0x60];
        unsafe { initialize_record_5c(bytes.as_mut_ptr().add(1)); }
        let mut expected = [0xa5; 0x60];
        expected[1 + 0x12] = 1;
        expected[1 + 0x13] = 0;
        expected[1 + 0x1c] = 0xff;
        expected[1 + 0x1d] = 0xff;
        expected[1 + 0x1f] = 0;
        expected[1 + 0x20..1 + 0x38].fill(0);
        expected[1 + 0x3c..1 + 0x5c].fill(0);
        assert_eq!(bytes, expected);
    }
}

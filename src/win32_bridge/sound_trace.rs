//! x86 diagnostic bridge for the selected ShineEng sound dispatch site.

#[cfg(target_os = "windows")]
pub const SITE_RVA: usize = 0x4831d;
#[cfg(target_os = "windows")]
pub const EXPECTED: [u8; 8] = [0x50, 0x8b, 0xce, 0xe8, 0x0b, 0xff, 0xff, 0xff];

/// Preserve flags, integer and FPU/SSE state, log EAX (entry) and EDI (index),
/// then execute the displaced SoundAdjust8BitSampleBiasForBackend call.
pub fn bridge_code(bridge: u32, logger: u32, adjust: u32, resume: u32) -> Vec<u8> {
    let mut code = vec![
        0x9c, 0x60, 0x89, 0xe3, // pushfd; pushad; mov ebx,esp
        0x81, 0xec, 0x10, 0x02, 0, 0, // sub esp,0x210
        0x83, 0xe4, 0xf0, // and esp,-16
        0x0f, 0xae, 0x04, 0x24, // fxsave [esp]
        0x57, 0x50, 0xe8, // push edi; push eax; call logger
    ];
    let call_end = bridge.wrapping_add(code.len() as u32 + 4);
    code.extend_from_slice(&logger.wrapping_sub(call_end).to_le_bytes());
    code.extend_from_slice(&[
        0x83, 0xc4, 0x08, 0x0f, 0xae, 0x0c, 0x24, // cleanup; fxrstor [esp]
        0x89, 0xdc, 0x61, 0x9d, // mov esp,ebx; popad; popfd
        0x50, 0x8b, 0xce, 0xe8, // displaced push eax; mov ecx,esi; call
    ]);
    let call_end = bridge.wrapping_add(code.len() as u32 + 4);
    code.extend_from_slice(&adjust.wrapping_sub(call_end).to_le_bytes());
    code.push(0xe9);
    let jump_end = bridge.wrapping_add(code.len() as u32 + 4);
    code.extend_from_slice(&resume.wrapping_sub(jump_end).to_le_bytes());
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridge_preserves_state_and_resolves_relative_targets() {
        let base = 0x1234_0000u32;
        let code = bridge_code(base, 0x2000_0010, 0x1004_8230, 0x1004_8325);
        assert_eq!(&code[..17], &[0x9c, 0x60, 0x89, 0xe3, 0x81, 0xec, 0x10, 0x02, 0, 0, 0x83, 0xe4, 0xf0, 0x0f, 0xae, 0x04, 0x24]);
        let target = |offset: usize| {
            let displacement = u32::from_le_bytes(code[offset + 1..offset + 5].try_into().unwrap());
            base.wrapping_add(offset as u32 + 5).wrapping_add(displacement)
        };
        assert_eq!(target(19), 0x2000_0010);
        assert_eq!(target(38), 0x1004_8230);
        assert_eq!(target(43), 0x1004_8325);
        assert_eq!(&code[24..38], &[0x83, 0xc4, 0x08, 0x0f, 0xae, 0x0c, 0x24, 0x89, 0xdc, 0x61, 0x9d, 0x50, 0x8b, 0xce]);
    }
}

; QuakeWorld snd_mixa.asm-lineage x86 software sound mixing routines
; for ShineEng.dll (0x101388f0..0x10138a54).

.386
.model flat
assume ss:nothing

externdef _g_pSound_mix_out_ptr:dword
externdef _g_nSound_mix_scale:dword
externdef _g_nSound_mix_count:dword
externdef _g_pSound_paint_cursor:dword
externdef _g_anSound_8bit_volume_table:dword
externdef _g_anSound_paint_buffer:dword

public _MixAndClampSoftwareSoundChannel
public _ClipAndPackStereoSoundSamples16

.code

_MixAndClampSoftwareSoundChannel:
    push    esi
    push    edi
    push    ebx
    push    ebp

    mov     ebx, ds:dword ptr [esp+20]      ; channel
    mov     edi, ds:dword ptr [esp+24]      ; SoundEntry
    mov     eax, dword ptr [ebx+4]          ; left volume
    mov     edx, dword ptr [ebx+8]          ; right volume
    cmp     eax, 255
    jbe     short $L_lvol_ok
    mov     eax, 255
$L_lvol_ok:
    cmp     edx, 255
    jbe     short $L_rvol_ok
    mov     edx, 255
$L_rvol_ok:
    and     eax, 0f8h
    mov     esi, dword ptr [edi+54h]        ; SoundEntry sample data ptr
    and     edx, 0f8h
    mov     edi, dword ptr [ebx+10h]        ; channel cursor
    mov     ecx, ds:dword ptr [esp+28]      ; count
    add     esi, edi
    shl     eax, 7
    add     edi, ecx
    shl     edx, 7
    mov     dword ptr [ebx+10h], edi
    add     eax, offset _g_anSound_8bit_volume_table
    add     edx, offset _g_anSound_8bit_volume_table

    sub     ebx, ebx
    mov     bl, byte ptr [esi+ecx*1-1]

    test    ecx, 1
    jz      short $L_mix_loop

    mov     edi, dword ptr [eax+ebx*4]
    mov     ebp, dword ptr [edx+ebx*4]
    add     edi, dword ptr [_g_anSound_paint_buffer-8+ecx*8]
    add     ebp, dword ptr [_g_anSound_paint_buffer-4+ecx*8]
    mov     dword ptr [_g_anSound_paint_buffer-8+ecx*8], edi
    mov     dword ptr [_g_anSound_paint_buffer-4+ecx*8], ebp
    mov     bl, byte ptr [esi+ecx*1-2]
    dec     ecx
    jz      short $L_mix_done

$L_mix_loop:
    mov     edi, dword ptr [eax+ebx*4]
    mov     ebp, dword ptr [edx+ebx*4]
    add     edi, dword ptr [_g_anSound_paint_buffer-8+ecx*8]
    add     ebp, dword ptr [_g_anSound_paint_buffer-4+ecx*8]
    mov     bl, byte ptr [esi+ecx*1-2]
    mov     dword ptr [_g_anSound_paint_buffer-8+ecx*8], edi
    mov     dword ptr [_g_anSound_paint_buffer-4+ecx*8], ebp

    mov     edi, dword ptr [eax+ebx*4]
    mov     ebp, dword ptr [edx+ebx*4]
    mov     bl, byte ptr [esi+ecx*1-3]
    add     edi, dword ptr [_g_anSound_paint_buffer-16+ecx*8]
    add     ebp, dword ptr [_g_anSound_paint_buffer-12+ecx*8]
    mov     dword ptr [_g_anSound_paint_buffer-16+ecx*8], edi
    mov     dword ptr [_g_anSound_paint_buffer-12+ecx*8], ebp

    sub     ecx, 2
    jnz     short $L_mix_loop

$L_mix_done:
    pop     ebp
    pop     ebx
    pop     edi
    pop     esi
    ret

_ClipAndPackStereoSoundSamples16:
    push    esi
    push    edi
    push    ebx

    mov     ecx, _g_nSound_mix_count
    mov     ebx, _g_pSound_paint_cursor
    mov     esi, _g_nSound_mix_scale
    mov     edi, _g_pSound_mix_out_ptr

$L_clip_loop:
    mov     eax, dword ptr [ebx+ecx*4-8]
    imul    eax, esi
    sar     eax, 8
    cmp     eax, 7fffh
    jg      short $L_clamp_hi_l
    cmp     eax, -32768
    jge     short $L_left_ok
    mov     eax, -32768
    jmp     short $L_left_ok
$L_clamp_hi_l:
    mov     eax, 7fffh
$L_left_ok:

    mov     edx, dword ptr [ebx+ecx*4-4]
    imul    edx, esi
    sar     edx, 8
    cmp     edx, 7fffh
    jg      short $L_clamp_hi_r
    cmp     edx, -32768
    jge     short $L_right_ok
    mov     edx, -32768
    jmp     short $L_right_ok
$L_clamp_hi_r:
    mov     edx, 7fffh
$L_right_ok:

    shl     edx, 16
    and     eax, 0ffffh
    or      edx, eax
    mov     dword ptr [edi+ecx*2-4], edx
    sub     ecx, 2
    jnz     short $L_clip_loop

    pop     ebx
    pop     edi
    pop     esi
    ret

end

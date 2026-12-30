#include "ogl_proc.h"
#include "ogl_texture.h"

extern "C" {
extern OGLRenderer* g_pRenderer;
extern uchar g_abProcedureRgbaUploadBuffer[262144];
extern uint g_dwGlassAsmSavedEbp;
extern uint g_dwGlassAsmSavedEsp;
}

// 0x200031c0: OGLTextureProcedure::UploadOrBind
void OGLTextureProcedure::UploadOrBind(int unit) {
    if (flags & 4) {
        uchar* src = pixel_data;
        if (!src) return;
        if ((flags & 8) && (g_pRenderer->feature_flags & 8)) {
            g_pRenderer->UpdateTextureRecordPixelsVirtual(texture, src, width, height, 1, unit, 1);
            return;
        }
        uint* palette = texture->palette_rgba;
        int count = texture->height * texture->width;
        uchar* dst = g_abProcedureRgbaUploadBuffer;
        __asm {
            push ebp
            mov ecx, count
            shr ecx, 2
            mov edi, dst
            mov esi, src
            mov ebp, palette
            xor eax, eax
            xor edx, edx
            ALIGN 16
        expand_loop:
            mov al, byte ptr [esi]
            mov dl, byte ptr [esi+1]
            mov ebx, dword ptr [ebp+eax*4]
            mov dword ptr [edi], ebx
            mov al, byte ptr [esi+2]
            mov ebx, dword ptr [ebp+edx*4]
            mov dword ptr [edi+4], ebx
            mov dl, byte ptr [esi+3]
            mov ebx, dword ptr [ebp+eax*4]
            add esi, 4
            mov dword ptr [edi+8], ebx
            add edi, 16
            mov ebx, dword ptr [ebp+edx*4]
            dec ecx
            mov dword ptr [edi-4], ebx
            jne expand_loop
            pop ebp
        }
        g_pRenderer->UpdateTextureRecordPixelsVirtual(texture, g_abProcedureRgbaUploadBuffer, width, height, 1, unit, 0);
        return;
    }
    g_pRenderer->BindTextureHandleCachedVirtual(texture->texture_handle, unit);
}

// 0x20005730: OGLWaterWarpProcedure::WarpWaterSourceTexture
void OGLWaterWarpProcedure::WarpWaterSourceTexture() {
    try {
        uchar* dst_base = pixel_data;
        uchar* src_base = texture->indexed_pixels;
        if (!texture) g_pEngine_import->methods->fatal(g_pEngine_import,
            "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", "mSource",
            "F:\\prejects\\shine2\\RENDERDLL\\Common\\ProcTextures\\TexProcs.cpp", 0x5d2);
        if (!texture->indexed_pixels) g_pEngine_import->methods->fatal(g_pEngine_import,
            "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", "mSource->Data",
            "F:\\prejects\\shine2\\RENDERDLL\\Common\\ProcTextures\\TexProcs.cpp", 0x5d3);
        int w = width;
        int wmask = w - 1;
        int h = height;
        for (int y = 0; y < h; ++y) {
            uchar* src_row = src_base + (y << width_shift);
            uchar* dst_row = dst_base + (y << width_shift);
            __asm {
                mov esi, dst_row
                mov edi, src_row
                xor eax, eax
                push ebp
                mov ecx, wmask
                mov ebp, w
                xor edx, edx
                xor ebx, ebx
                mov dl, byte ptr [esi+eax]
                sub ebp, 2
                jmp loop_start
                ALIGN 4
            loop_start:
                add dl, al
                mov bl, byte ptr [esi+eax+1]
                and dl, cl
                add bl, al
                inc bl
                add al, 2
                mov dl, byte ptr [edi+edx]
                and bl, cl
                cmp eax, ebp
                mov byte ptr [esi+eax-2], dl
                mov bl, byte ptr [edi+ebx]
                mov dl, byte ptr [esi+eax]
                mov byte ptr [esi+eax-1], bl
                jb loop_start
                mov bl, byte ptr [esi+eax+1]
                add dl, al
                add bl, al
                inc bl
                and dl, cl
                pop ebp
                and bl, cl
                mov dl, byte ptr [edi+edx]
                mov bl, byte ptr [edi+ebx]
                mov byte ptr [esi+eax], dl
                mov byte ptr [esi+eax+1], bl
            }
        }
    } OGL_CATCH("CWaterProcedure::mfApplyWaterTexture")
}

// 0x20006310: OGLWaterPhongProcedure::WarpWaterPhongSourceTexture
void OGLWaterPhongProcedure::WarpWaterPhongSourceTexture() {
    try {
        uchar* dst_base = pixel_data;
        uchar* src_base = texture->indexed_pixels;
        if (!texture) g_pEngine_import->methods->fatal(g_pEngine_import,
            "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", "mSource",
            "F:\\prejects\\shine2\\RENDERDLL\\Common\\ProcTextures\\TexProcs.cpp", 0x704);
        if (!texture->indexed_pixels) g_pEngine_import->methods->fatal(g_pEngine_import,
            "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", "mSource->Data",
            "F:\\prejects\\shine2\\RENDERDLL\\Common\\ProcTextures\\TexProcs.cpp", 0x705);
        int w = width;
        int wmask = w - 1;
        int h = height;
        for (int y = 0; y < h; ++y) {
            uchar* src_row = src_base + (y << width_shift);
            uchar* dst_row = dst_base + (y << width_shift);
            __asm {
                mov esi, dst_row
                mov edi, src_row
                xor eax, eax
                push ebp
                mov ecx, wmask
                mov ebp, w
                xor edx, edx
                xor ebx, ebx
                mov dl, byte ptr [esi+eax]
                sub ebp, 2
                jmp loop_start
                ALIGN 4
            loop_start:
                add dl, al
                mov bl, byte ptr [esi+eax+1]
                and dl, cl
                add bl, al
                inc bl
                add al, 2
                mov dl, byte ptr [edi+edx]
                and bl, cl
                cmp eax, ebp
                mov byte ptr [esi+eax-2], dl
                mov bl, byte ptr [edi+ebx]
                mov dl, byte ptr [esi+eax]
                mov byte ptr [esi+eax-1], bl
                jb loop_start
                mov bl, byte ptr [esi+eax+1]
                add dl, al
                add bl, al
                inc bl
                and dl, cl
                pop ebp
                and bl, cl
                mov dl, byte ptr [edi+edx]
                mov bl, byte ptr [edi+ebx]
                mov byte ptr [esi+eax], dl
                mov byte ptr [esi+eax+1], bl
            }
        }
    } OGL_CATCH("CWaterPhongProcedure::mfApplyWaterPhongTexture")
}

// 0x20006580: OGLWaterPhongProcedure::UploadOrBind
void OGLWaterPhongProcedure::UploadOrBind(int unit) {
    if (warp_enabled) {
        OGLTextureProcedure::UploadOrBind(unit);
        return;
    }
    if (flags & 4) {
        uchar* spec = pixel_data;
        uchar* dst = g_abProcedureRgbaUploadBuffer;
        uchar* src = texture->indexed_pixels;
        uint* palette = texture->palette_rgba;
        int count = width * height;
        __asm {
            push ebp
            mov ecx, count
            shr ecx, 2
            mov edi, dst
            mov ebx, spec
            mov esi, src
            mov ebp, palette
            jmp loop_start
            ALIGN 4
        loop_start:
            xor eax, eax
            mov al, byte ptr [esi]
            mov edx, dword ptr [ebx]
            mov eax, dword ptr [ebp+eax*4]
            add al, dl
            jae p0_r
            mov al, 0xff
        p0_r:
            add ah, dl
            jae p0_g
            mov ah, 0xff
        p0_g:
            bswap eax
            add ah, dl
            jae p0_b
            mov ah, 0xff
        p0_b:
            bswap eax
            mov dword ptr [edi], eax

            xor eax, eax
            mov al, byte ptr [esi+1]
            mov eax, dword ptr [ebp+eax*4]
            add al, dh
            jae p1_r
            mov al, 0xff
        p1_r:
            add ah, dh
            jae p1_g
            mov ah, 0xff
        p1_g:
            bswap eax
            add ah, dh
            jae p1_b
            mov ah, 0xff
        p1_b:
            bswap eax
            mov dword ptr [edi+4], eax

            xor eax, eax
            mov al, byte ptr [esi+2]
            shr edx, 16
            mov eax, dword ptr [ebp+eax*4]
            add al, dl
            jae p2_r
            mov al, 0xff
        p2_r:
            add ah, dl
            jae p2_g
            mov ah, 0xff
        p2_g:
            bswap eax
            add ah, dl
            jae p2_b
            mov ah, 0xff
        p2_b:
            bswap eax
            mov dword ptr [edi+8], eax

            xor eax, eax
            mov al, byte ptr [esi+3]
            mov eax, dword ptr [ebp+eax*4]
            add al, dh
            jae p3_r
            mov al, 0xff
        p3_r:
            add ah, dh
            jae p3_g
            mov ah, 0xff
        p3_g:
            bswap eax
            add ebx, 4
            add ah, dh
            jae p3_b
            mov ah, 0xff
        p3_b:
            add esi, 4
            bswap eax
            add edi, 16
            dec ecx
            mov dword ptr [edi-4], eax
            jne loop_start
            pop ebp
        }
        g_pRenderer->UpdateTextureRecordPixelsVirtual(texture, g_abProcedureRgbaUploadBuffer, width, height, 1, unit, 0);
        return;
    }
    g_pRenderer->BindTextureHandleCachedVirtual(texture->texture_handle, unit);
}

// 0x2000b380: OGLGlassProcedure::WarpGlassTextureStaticOffsets
void OGLGlassProcedure::WarpGlassTextureStaticOffsets() {
    uchar* src_pixels = texture->indexed_pixels;
    uchar* glass_pixels = glass_texture->indexed_pixels;
    uchar* dst_pixels = pixel_data;
    if (software_mode) return;
    int w = width;
    int h = height;
    int wmask = width_mask;
    int off_x = (int)effective_x & wmask;
    int off_y = (int)effective_y & height_mask;
    for (int y = 0; y < h; ++y) {
        int row_off = y << width_shift;
        int src_row_off = ((y + off_y) & height_mask) << width_shift;
        uchar* dst_row = dst_pixels + row_off;
        uchar* glass_row = glass_pixels + row_off;
        uchar* src_row = src_pixels + src_row_off;
        __asm {
            mov esi, dst_row
            mov edi, src_row
            mov ecx, wmask
            mov ebx, w
            mov edx, glass_row
            mov eax, off_x
            add ebx, eax
            sub edx, eax
            sub esi, eax
            mov g_dwGlassAsmSavedEsp, esp
            mov g_dwGlassAsmSavedEbp, ebp
            sub ebx, 2
            mov ebp, edx
            mov esp, ebx
            xor edx, edx
            xor ebx, ebx
            mov dl, byte ptr [ebp+eax]
            ALIGN 16
        loop_static:
            add dl, al
            mov bl, byte ptr [ebp+eax+1]
            and dl, cl
            add bl, al
            inc bl
            add eax, 2
            mov dl, byte ptr [edi+edx]
            and bl, cl
            cmp esp, eax
            mov byte ptr [esi+eax-2], dl
            mov bl, byte ptr [edi+ebx]
            mov dl, byte ptr [ebp+eax]
            mov byte ptr [esi+eax-1], bl
            jne loop_static
            mov esp, g_dwGlassAsmSavedEsp
            mov bl, byte ptr [ebp+eax+1]
            add dl, al
            add bl, al
            inc bl
            and dl, cl
            mov ebp, g_dwGlassAsmSavedEbp
            and bl, cl
            mov dl, byte ptr [edi+edx]
            mov bl, byte ptr [edi+ebx]
            mov byte ptr [esi+eax], dl
            mov byte ptr [esi+eax+1], bl
        }
    }
}

// 0x2000b4f0: OGLGlassProcedure::WarpGlassTextureMovingOffsets
void OGLGlassProcedure::WarpGlassTextureMovingOffsets() {
    uchar* glass_pixels = glass_texture->indexed_pixels;
    uchar* dst_pixels = pixel_data;
    if (software_mode) return;
    uchar* src_pixels = texture->indexed_pixels;
    int w = width;
    int h = height;
    int wmask = width_mask;
    int off_x = (int)effective_x & wmask;
    int off_y = (int)effective_y & height_mask;
    for (int y = 0; y < h; ++y) {
        int row_off = y << width_shift;
        int src_row_off = ((y + off_y) & height_mask) << width_shift;
        uchar* dst_row = dst_pixels + row_off;
        uchar* src_row = src_pixels + row_off;
        uchar* glass_row = glass_pixels + src_row_off;
        __asm {
            mov esi, dst_row
            mov edi, src_row
            mov ecx, wmask
            mov ebx, w
            xor eax, eax
            sub ebx, off_x
            test ecx, ebx
            je fast_full
            cmp ebx, 7
            ja split_path
            mov edx, glass_row
            call warp_8
            jmp check_tail
        fast_full:
            mov ebx, w
            mov edx, glass_row
            jmp tail_call
        split_path:
            and ebx, 0xf8
            mov edx, glass_row
            add edx, off_x
            call warp_fast
            mov ebx, off_x
            and ebx, 7
            je check_tail
            mov edx, glass_row
            call warp_8
        check_tail:
            cmp eax, w
            je row_done
            mov ebx, w
            mov edx, glass_row
            add edx, off_x
            sub edx, ebx
        tail_call:
            call warp_fast
            jmp row_done
        warp_fast:
            mov g_dwGlassAsmSavedEsp, esp
            mov g_dwGlassAsmSavedEbp, ebp
            sub ebx, 2
            mov ebp, edx
            mov esp, ebx
            xor edx, edx
            xor ebx, ebx
            mov dl, byte ptr [ebp+eax]
            ALIGN 16
        loop_fast:
            add dl, al
            mov bl, byte ptr [ebp+eax+1]
            and dl, cl
            add bl, al
            inc bl
            add eax, 2
            mov dl, byte ptr [edi+edx]
            and bl, cl
            cmp esp, eax
            mov byte ptr [esi+eax-2], dl
            mov bl, byte ptr [edi+ebx]
            mov dl, byte ptr [ebp+eax]
            mov byte ptr [esi+eax-1], bl
            jne loop_fast
            mov esp, g_dwGlassAsmSavedEsp
            mov bl, byte ptr [ebp+eax+1]
            add dl, al
            add bl, al
            inc bl
            and dl, cl
            mov ebp, g_dwGlassAsmSavedEbp
            and bl, cl
            mov dl, byte ptr [edi+edx]
            mov bl, byte ptr [edi+ebx]
            mov byte ptr [esi+eax], dl
            mov byte ptr [esi+eax+1], bl
            add eax, 2
            ret
        warp_8:
            mov ebx, dword ptr [esi+eax]
            mov ebx, off_x
            push ebp
            mov g_dwGlassAsmSavedEsp, esp
            mov ebp, eax
            add ebp, 8
            mov esp, edx
            add ebx, eax
            xor edx, edx
            and ebx, ecx
            ALIGN 16
        loop_8:
            mov dl, byte ptr [esp+ebx]
            add dl, al
            inc ebx
            and dl, cl
            and ebx, ecx
            mov dl, byte ptr [edi+edx]
            mov byte ptr [esi+eax], dl
            inc eax
            cmp ebp, eax
            jne loop_8
            mov esp, g_dwGlassAsmSavedEsp
            pop ebp
            ret
        row_done:
        }
    }
}

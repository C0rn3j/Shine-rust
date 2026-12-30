#include "ogl_dds.h"
#include "ogl_runtime.h"

struct OGLTextureInfo {
    uchar prefix[0x48];
    uint flags;
    uchar unknown[0x90 - 0x4c];
    int width, height;
};

static inline uchar* AllocateTextureBytes(uint count) {
    if (!count) return 0;
    return (uchar*)g_ppMemory_allocator->allocate(count, "malloc");
}

extern "C" {
void* __cdecl memcpy(void*, const void*, uint);
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memcpy, memset)
__declspec(dllimport) void __cdecl free(void*);
extern uint g_texture_upload_pixel_format;
uchar* g_ddsCursor;

void __cdecl ReadFromSharedImageMemoryCursor(uint size, void* dest) {
    memcpy(dest, g_ddsCursor, size);
    g_ddsCursor += size;
}

uchar* __cdecl DecodeCompressedTextureViaDdsMemory(uchar* compressed, OGLTextureInfo* texture, uint size) {
    uchar* file = AllocateTextureBytes(size + 128);
    *(uint*)file = 0x20534444;
    OGLDdsHeader* header = (OGLDdsHeader*)(file + 4);
    memset(header, 0, sizeof(*header));
    memcpy(file + 128, compressed, size);
    header->size = sizeof(*header);
    header->width = texture->width;
    header->height = texture->height;
    header->flags = 0x81007;
    header->pitch = texture->height * texture->width * 4 / ((texture->flags & 0x400000) ? 8 : 16);
    if (texture->flags & 0x400000) header->four_cc = 0x31545844;
    else if (texture->flags & 0x800000) header->four_cc = 0x33545844;
    else if (texture->flags & 0x1000000) header->four_cc = 0x35545844;
    header->pixel_format_size = 32;
    header->pixel_flags = 4;
    header->caps[0] = 0x1000;
    g_ddsCursor = file;
    int w, h, channels, levels, pitch;
    uchar* decoded = DecodeDdsFromSharedMemory(&w, &h, &channels, &levels, &pitch);
    if (file) g_ppMemory_allocator->free_allocation(file);
    uchar* out = AllocateTextureBytes(texture->height * texture->width * 4);
    if (channels == 3) {
        int n = w * h;
        if (g_texture_upload_pixel_format == 0x1908) {
            for (int i = 0; i < n; ++i) {
                out[i*4+2] = decoded[i*3];
                out[i*4+1] = decoded[i*3+1];
                out[i*4] = decoded[i*3+2];
                out[i*4+3] = 255;
            }
        } else {
            for (int i = 0; i < n; ++i) {
                out[i*4] = decoded[i*3];
                out[i*4+1] = decoded[i*3+1];
                out[i*4+2] = decoded[i*3+2];
                out[i*4+3] = 255;
            }
        }
    } else {
        int n = w * h;
        uchar* dst = out;
        uchar* p = decoded;
        if (g_texture_upload_pixel_format == 0x1908) {
            for (int i = 0; i < n; ++i, dst += 4, p += 4) {
                dst[2] = p[0];
                dst[1] = p[1];
                dst[0] = p[2];
                dst[3] = p[3];
            }
        } else {
            for (int i = 0; i < n; ++i, dst += 4, p += 4) {
                dst[0] = p[0];
                dst[1] = p[1];
                dst[2] = p[2];
                dst[3] = p[3];
            }
        }
    }
    free(decoded);
    return out;
}
}

#include "ogl_renderer.h"
#include "ogl_texture.h"
#include "ogl_shader_eval.h"

extern "C" {
extern char* g_szSystem_resource_path;
void __cdecl AppendExtensionIfMissing(char* path, const char* suffix);
__declspec(dllimport) struct _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fclose(struct _iobuf*);
__declspec(dllimport) uint __cdecl fread(void*, uint, uint, struct _iobuf*);
char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(strcpy)
}

static const char* s_fontNames[] = {
    "Font_medium",
    "Font_large",
    "Font_Menu",
    "Font_BoldMenu",
    0
};

struct OGLFontLoaderOwner : OGLRendererBase {
    bool LoadRendererFontsAndGlyphMetrics();
};

bool OGLFontLoaderOwner::LoadRendererFontsAndGlyphMetrics() {
    int loaded = 0;
    int count = 0;
    for (int i = 0; i < 8; ++i) {
        if (!s_fontNames[i]) break;
        OGLStartupFont* font = &fonts[i];
        font->slot_index = i;
        strcpy(font->material_name, s_fontNames[i]);
        font->material = FindOrCreateEffectorVirtual((char*)s_fontNames[i], -1, 6, 0);
        if (font->material->flags & 0x10000) {
            font->material = 0;
            continue;
        }
        char rel_path[128];
        char full_path[128];
        strcpy(rel_path, s_fontNames[i]);
        AppendExtensionIfMissing(rel_path, ".ofs");
        g_pEngine_filesystem->ResolvePath(rel_path, g_szSystem_resource_path, full_path);
        struct _iobuf* fp = fopen(full_path, "rb");
        if (!fp) continue;
        fread(&count, 1, 4, fp);
        if (count > 255) {
            g_pEngine_import->methods->log(g_pEngine_import, 3, "Font '%s' has too many symbols (%d)\n", s_fontNames[i], count);
            fclose(fp);
            continue;
        }
        OGLEffector* ef = font->material;
        int li, ti = -1;
        int flags = ef->render_flags & 0x40;
        int lcount = ef->layers.count;
        for (li = 0; li < lcount; ++li) {
            OGLEffectorLayer& layer = ef->layers[li];
            for (ti = 0; ti < layer.texture_layers.count; ++ti) {
                OGLTextureLayer* map = layer.texture_layers[ti];
                if (flags) {
                    if (map->texgen[3]) goto found;
                } else if (map->current_texture || (map->animation && !map->texgen[2])) {
                    goto found;
                }
            }
        }
    found:
        float w, h;
        if (li == lcount || ti == font->material->layers[li].texture_layers.count) {
            w = 256.0f;
            h = 256.0f;
        } else {
            OGLTextureLayer* map = font->material->layers[li].texture_layers[ti];
            if (!map->current_texture && !map->animation) {
                w = 256.0f;
                h = 256.0f;
            } else {
                OGLTextureInfo* tex = map->current_texture ? map->current_texture : map->animation->first_texture;
                if (!tex) {
                    w = 256.0f;
                    h = 256.0f;
                } else {
                    w = (float)tex->source_width;
                    h = (float)tex->source_height;
                }
            }
        }
        font->texel_scale_x = (float)(1.0 / w);
        font->texel_scale_y = (float)(1.0 / h);
        font->glyph_spacing = 2;
        font->space_advance = 4;
        font->metric_count = count;
        for (int g = 0; g < count; ++g) {
            fread(&font->metrics[g], 1, 8, fp);
            if (g == 0) {
                font->line_height = font->metrics[0].height;
            }
        }
        fclose(fp);
        ++loaded;
    }
    return loaded != 0;
}

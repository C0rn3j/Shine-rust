#include "ogl_texture.h"
#include "ogl_bind.h"
#include "ogl_cvars.h"
#include "ogl_proc.h"

extern "C" {
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
extern float g_flRender_frame_delta;
float __cdecl LookupFogFactor(float, float);

struct OGLTextureFilterOption {
    char* name;
    int min_filter, mag_filter;
};
OGLTextureFilterOption g_textureFilters[] = {
    { "GL_NEAREST",                0x2600, 0x2600 },
    { "GL_LINEAR",                 0x2601, 0x2601 },
    { "GL_NEAREST_MIPMAP_NEAREST", 0x2700, 0x2600 },
    { "GL_LINEAR_MIPMAP_NEAREST",  0x2701, 0x2601 },
    { "GL_NEAREST_MIPMAP_LINEAR",  0x2702, 0x2600 },
    { "GL_LINEAR_MIPMAP_LINEAR",   0x2703, 0x2601 }
};
}

void OGLRenderer::BindTexture2DCached(uint handle) {
    BindTexture2DImpl(this, handle);
}

void OGLRenderer::SelectOpenGLTextureUnitCached(int unit) {
    if (glActiveTextureARB && unit != active_texture_unit) {
        active_texture_unit = unit;
        if (unit == 0) {
            glActiveTextureARB(0x84c0);
            glClientActiveTextureARB(0x84c0);
        } else {
            glActiveTextureARB(0x84c1);
            glClientActiveTextureARB(0x84c1);
        }
    }
}

extern "C" void __cdecl BindGlobalTexture2DCached(uint handle) {
    if (g_pActive_renderer) g_pActive_renderer->BindTexture2DCached(handle);
}

void __cdecl SetSecondTextureUnitEnabled(int enabled) {
    OGLRenderer* renderer = g_pActive_renderer;
    if (!renderer || !(renderer->feature_flags & 1)) return;
    if (enabled) {
        renderer->SelectOpenGLTextureUnitCached(1);
        glEnable(0xde1);
    } else {
        renderer->SelectOpenGLTextureUnitCached(1);
        glDisable(0xde1);
        glDisableClientState(0x8078);
        renderer->SelectOpenGLTextureUnitCached(0);
    }
}

void __cdecl SelectGlobalTextureUnitCached(int unit) {
    if (g_pActive_renderer) g_pActive_renderer->SelectOpenGLTextureUnitCached(unit);
}

void OGLRenderer::SetTextureFilterByName(char* name) {
    int index;
    for (index = 0; index < 6; ++index)
        if (!_stricmp(name, g_textureFilters[index].name)) goto found;
    g_pEngine_import->methods->log(g_pEngine_import, 3, "Bad texture filter name <%s>\n", name);
    return;

found:
    filter_enums[0] = g_textureFilters[index].min_filter;
    filter_enums[1] = g_textureFilters[index].mag_filter;
    for (int i = 0; i < g_nTexture_registry_count; ++i) {
        OGLTextureInfo* texture = g_ppTexture_registry_items[i];
        if (!texture || !texture->state || (texture->flags & 1) || (texture->flags & 0x1000)) continue;
        BindTexture2DCached(texture->texture_handle);
        glTexParameterf(0xde1, 0x2801, (float)filter_enums[0]);
        glTexParameterf(0xde1, 0x2800, (float)filter_enums[1]);
        if (g_pActive_renderer->feature_flags & 0x100) {
            float amount = 2.0f;
            if (!g_cvar_r_Texture_Filter_Anisotropic.integer_value) amount = 1.0f;
            glTexParameterf(0xde1, 0x84fe, amount);
        }
    }
}

void OGLRenderer::InitializeDefaultAndFogTextures() {
    missing_texture = LoadTextureFromArchiveOrImage("T00/notex", 0x4000, 0, 0, -1, 0);
    white_texture = LoadTextureFromArchiveOrImage("T00/white", 0x4000, 0, 0, -1, 0);
    spot_texture = LoadTextureFromArchiveOrImage("Lens/dot_r", 0x104000, 0, 0, -1, 0);
    uchar pixels[32][256][4];
    for (int x = 0; x < 256; ++x) {
        for (int y = 0; y < 32; ++y) {
            float alpha = LookupFogFactor((x + 0.5) / 256, (y + 0.5) / 32);
            pixels[y][x][0] = pixels[y][x][1] = pixels[y][x][2] = 255;
            pixels[y][x][3] = (uchar)(alpha * 255);
        }
    }
    fog_texture = CreateOrUpdateTextureFromPixels("T00/fog", 256, 32, 0x104007,
                                                 pixels[0][0], 101, 0, 0, 0);
}

void OGLRenderer::BindActiveRegistryTexturesSequentially() {
    for (int i = 0; i < g_nTexture_registry_count; ++i) {
        OGLTextureInfo* texture = g_ppTexture_registry_items[i];
        if (texture && texture->state && !(texture->flags & 0x4000))
            BindTexture2DCached(texture->texture_handle);
    }
}

void OGLRenderer::SetTextureEnvironmentModeCached(uchar mode, int unit) {
    if (mode == texture_environment[unit]) return;
    switch (mode) {
    case 0:
        glTexEnvf(0x2300, 0x2200, 0x1e01);
        break;
    case 6:
        glTexEnvf(0x2300, 0x2200, 0x104);
        break;
    case 4:
        glTexEnvf(0x2300, 0x2200, 0x8503);
        glTexEnvf(0x2300, 0x8571, 0x104);
        glTexEnvf(0x2300, 0x8580, 0x1702);
        glTexEnvf(0x2300, 0x8590, 0x300);
        glTexEnvf(0x2300, 0x8581, 0x8577);
        glTexEnvf(0x2300, 0x8591, 0x302);
        glTexEnvf(0x2300, 0x8582, 0x8577);
        glTexEnvf(0x2300, 0x8592, 0x300);
        glTexEnvf(0x2300, 0x8583, 0x8577);
        glTexEnvf(0x2300, 0x8593, 0x303);
        break;
    case 5:
        glTexEnvf(0x2300, 0x2200, 0x8503);
        glTexEnvf(0x2300, 0x8571, 0x104);
        glTexEnvf(0x2300, 0x8580, 0x84c0);
        glTexEnvf(0x2300, 0x8590, 0x300);
        glTexEnvf(0x2300, 0x8581, 0x84c1);
        glTexEnvf(0x2300, 0x8591, 0x300);
        glTexEnvf(0x2300, 0x8582, 0x8577);
        glTexEnvf(0x2300, 0x8592, 0x300);
        glTexEnvf(0x2300, 0x8583, 0x84c1);
        glTexEnvf(0x2300, 0x8593, 0x301);
        break;
    default:
        glTexEnvf(0x2300, 0x2200, 0x2100);
        break;
    }
    texture_environment[unit] = mode;
}

int OGLTextureLayer::DisableTextureLayerTexgen(int unit) {
    OGLRenderer* renderer = g_pActive_renderer;
    if (unit >= 0) renderer->SelectOpenGLTextureUnitCached(unit);
    if (texgen[1] >= 7 && renderer->texgen_mode[renderer->active_texture_unit] != 7) {
        renderer->texgen_mode[renderer->active_texture_unit] = 7;
        glDisable(0xc60);
        glDisable(0xc61);
        glDisable(0xc62);
    }
    return 1;
}

int OGLTextureLayer::BindTextureLayerAndApplyTexgen(int pass, int unit) {
    OGLRenderer* renderer = g_pActive_renderer;
    if (unit >= 0) renderer->SelectOpenGLTextureUnitCached(unit);
    if (current_texture) {
        if (procedure && g_cvar_r_TexProcedures.integer_value)
            procedure->UpdateAndApplyTextureProcedure(g_flRender_frame_delta, this, -1);
        else if (g_cvar_r_NoBindTextures.integer_value && !(current_texture->flags & 0x5000))
            renderer->BindTexture2DCached(256);
        else
            renderer->BindTexture2DCached(current_texture->texture_handle);
        if (texgen[1] >= 7) {
            uchar mode = texgen[1];
            if (renderer->texgen_mode[renderer->active_texture_unit] != mode) {
                renderer->texgen_mode[renderer->active_texture_unit] = mode;
                switch (mode) {
                case 10:
                    glTexGeni(0x2000, 0x2500, 0x2402);
                    glTexGeni(0x2001, 0x2500, 0x2402);
                    glEnable(0xc60);
                    glEnable(0xc61);
                    glDisable(0xc62);
                    break;
                case 9:
                    glTexGeni(0x2000, 0x2500, 0x855f);
                    glTexGeni(0x2001, 0x2500, 0x855f);
                    glTexGeni(0x2002, 0x2500, 0x855f);
                    glEnable(0xc60);
                    glEnable(0xc61);
                    glEnable(0xc62);
                    break;
                case 8:
                    glTexGeni(0x2000, 0x2500, 0x8512);
                    glTexGeni(0x2001, 0x2500, 0x8512);
                    glTexGeni(0x2002, 0x2500, 0x8512);
                    glEnable(0xc60);
                    glEnable(0xc61);
                    glEnable(0xc62);
                    break;
                default:
                    glDisable(0xc60);
                    glDisable(0xc61);
                    glDisable(0xc62);
                }
            }
        }
        renderer->SetTextureEnvironmentModeCached(texgen[0], renderer->active_texture_unit);
        return 1;
    }
    return 0;
}

int OGLTextureLayer::OpenGLBindTextureForLayer(OGLEffectorLayer* layer, int update) {
    OGLTextureProcedure* proc = layer->texture_layers[0]->procedure;
    if (proc && update)
        g_pActive_renderer->UpdateTextureRecordPixelsVirtual(current_texture, (uchar*)proc->pixel_data,
                                                             proc->width, proc->height, 0, 0xa0, 0);
    else
        g_pActive_renderer->BindTexture2DCached(current_texture->texture_handle);
    return 1;
}

OGLTextureInfo* OGLRenderer::CreateTextureFromPixelsVirtual(char* name, int w, uint h, uint flags,
                                                            uchar* pixels, int format) {
    return CreateOrUpdateTextureFromPixels(name, w, h, flags, pixels, format, 0, 0, 0);
}

OGLTextureInfo* OGLRenderer::LoadIndexedTextureArchiveVirtual(char* name, uint flags, uint flags2,
                                                             int unused, int type) {
    return LoadIndexedTextureFromArchive(name, flags, type, flags2, -1);
}

OGLTextureInfo* OGLRenderer::LoadTextureArchiveOrImageVirtual(char* name, uint flags,
                                                             uint flags2, int type) {
    return LoadTextureFromArchiveOrImage(name, flags, type, 0, -1, flags2);
}

int OGLRenderer::UpdateTextureRecordFromPixelsVirtual(uint handle, int width, uint height,
                                                       OGLTextureInfo* info, uchar* pixels, uint size) {
    int old_width = info->width, old_height = info->height;
    uint old_size = info->compressed_payload_size;
    info->width = width;
    info->height = height;
    info = CreateOrUpdateTextureFromPixels(0, width, height, info->flags, pixels, info->flags2,
                                           size, info, handle);
    info->height = old_height;
    info->width = old_width;
    info->compressed_payload_size = old_size;
    return info != 0;
}

void OGLRenderer::UpdateTextureHandlePixelsVirtual(uint handle, uchar* pixels, int w, int h,
                                                   uint flags, uint type) {
    BindTexture2DCached(handle);
    if (g_cvar_gl_MipProcedures.integer_value && g_pBsp_world)
        UpdateRgbaTextureWithMipmaps(pixels, w, h);
    else
        glTexSubImage2D(0xde1, 0, 0, 0, w, h, g_texture_upload_pixel_format, 0x1401, pixels);
}

void OGLRenderer::UpdateTextureRecordPixelsVirtual(OGLTextureInfo* info, uchar* pixels, int w, int h,
                                                   uint flags, int type, int indexed) {
    BindTexture2DCached(info->texture_handle);
    if (type == 0xa0) {
        UploadGeneratedRgbaTextureWithMipmaps(pixels, w, h, w, h, 4.0f,
                                              g_cvar_gl_MipProcedures.integer_value ? 0 : 3, 1);
    } else if (indexed) {
        if (g_cvar_gl_MipProcedures.integer_value && !(info->flags & 2) && g_pBsp_world) {
            UploadIndexedTextureWithMipmaps(0xde1, info, pixels, 1);
            glTexParameterf(0xde1, 0x2801, (float)g_pActive_renderer->filter_enums[0]);
            glTexParameterf(0xde1, 0x2800, (float)g_pActive_renderer->filter_enums[1]);
        } else {
            glTexSubImage2D(0xde1, 0, 0, 0, w, h, 0x1900, 0x1401, pixels);
            glTexParameterf(0xde1, 0x2801, 0x2601);
            glTexParameterf(0xde1, 0x2800, 0x2601);
        }
    } else if (g_cvar_gl_MipProcedures.integer_value && g_pBsp_world) {
        UpdateRgbaTextureWithMipmaps(pixels, w, h);
    } else {
        glTexSubImage2D(0xde1, 0, 0, 0, w, h, g_texture_upload_pixel_format, 0x1401, pixels);
        glTexParameteri(0xde1, 0x2801, 0x2601);
        glTexParameteri(0xde1, 0x2800, 0x2601);
    }
}

void OGLRenderer::BindTextureHandleCachedVirtual(uint handle, int unused) {
    BindTexture2DCached(handle);
}

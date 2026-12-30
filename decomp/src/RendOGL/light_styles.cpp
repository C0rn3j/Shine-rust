#include "ogl_lightmap.h"
#include "ogl_cvars.h"

extern "C" {
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
OGLRenderFrameInput g_OGLRenderFrameInput;
OGLBspSurfaceLightmap* g_aDirty_lightmap_surface_heads[512];
extern OGLRenderer* g_pRenderer;
void* DAT_204b8ea4;

static inline void QueueDirtySurface(OGLBspSurfaceLightmap* surface) {
    surface->queued_next = g_aDirty_lightmap_surface_heads[surface->lightmap_index];
    g_aDirty_lightmap_surface_heads[surface->lightmap_index] = surface;
}

static inline void SyncLightStyle(OGLSurfaceStyle* style, int index) {
    style->rgb[0] = g_OGLRenderFrameInput.lightstyle_colors[index][0];
    style->rgb[1] = g_OGLRenderFrameInput.lightstyle_colors[index][1];
    style->rgb[2] = g_OGLRenderFrameInput.lightstyle_colors[index][2];
}

void __stdcall QueueLightmapIfStylesChanged(OGLBspSurfaceLightmap* surface) {
    if (g_cvar_r_NoLightStylesFlare.integer_value && g_cvar_r_NoLightStyles.integer_value)
        return;
    if (g_nLightmap_build_mode) return;
    int changed = 0;
    for (int i = 0; i < surface->style_count; ++i) {
        OGLSurfaceStyle* style = surface->styles;
        style += i;
        int index = style->index;
        if (g_OGLRenderFrameInput.lightstyle_colors[index][0] != style->rgb[0] ||
            g_OGLRenderFrameInput.lightstyle_colors[index][1] != style->rgb[1] ||
            g_OGLRenderFrameInput.lightstyle_colors[index][2] != style->rgb[2]) {
            if (index >= 128) {
                if (g_cvar_r_NoLightStylesFlare.integer_value) continue;
            } else if (g_cvar_r_NoLightStyles.integer_value) continue;
            SyncLightStyle(style, index);
            changed = 1;
        }
    }
    if (changed) QueueDirtySurface(surface);
}

static inline void ResetLightStyle(OGLSurfaceStyle* style, int index, uint flags,
                                   uint clear, uint sync, int& changed) {
    if (flags & clear) {
        style->rgb[2] = style->rgb[1] = style->rgb[0] = 0;
        changed = 1;
    } else if (flags & sync) {
        if (g_OGLRenderFrameInput.lightstyle_colors)
            SyncLightStyle(style, index);
        else
            style->rgb[2] = style->rgb[1] = style->rgb[0] = 0;
        changed = 1;
    }
}

void __stdcall ResetLightmapStylesAndRefresh(uint flags) {
    if (!g_pBsp_world || !flags || g_nLightmap_build_mode) return;
    memset(g_aDirty_lightmap_surface_heads, 0, sizeof(g_aDirty_lightmap_surface_heads));
    for (int i = 0; i < ((OGLBspLightmapWorld*)g_pBsp_world)->surface_count; ++i) {
        OGLBspSurfaceLightmap* surface = ((OGLBspLightmapWorld*)g_pBsp_world)->surfaces + i;
        if (!surface->element || (surface->element->type != 1 && surface->element->type != 2))
            continue;
        int changed = 0;
        for (int j = 0; j < surface->style_count; ++j) {
            OGLSurfaceStyle* style = surface->styles;
            style += j;
            int index = style->index;
            if (index < 128) ResetLightStyle(style, index, flags, 1, 2, changed);
            else if (index < 256) ResetLightStyle(style, index, flags, 4, 8, changed);
        }
        if (changed) QueueDirtySurface(surface);
    }
    for (int bucket = 0; bucket < 512; ++bucket) {
        if (g_aDirty_lightmap_surface_heads[bucket]) {
            OGLTextureInfo* texture = g_aLightmap_texture_records[bucket];
            if (texture) g_pLightmap_manager->UpdateLightmapTextureStyles(texture);
            // The original only guards the virtual call.
            g_aDirty_lightmap_surface_heads[texture->cache_index] = 0;
        }
    }
}

void __fastcall SetCachedRendererEffectOverride(void* state) {
    if (DAT_204b8ea4 != state) {
        DAT_204b8ea4 = state;
        g_pRenderer->ConfigureOpenGLStateTable(state, 1);
    }
}

void __cdecl ClearCachedRendererEffectOverride() {
    if (DAT_204b8ea4) {
        DAT_204b8ea4 = 0;
        g_pRenderer->ConfigureOpenGLStateTable(0, 0);
    }
}
}

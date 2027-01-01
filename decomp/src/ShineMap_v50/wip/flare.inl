#include "lightmap.h"

static inline Color4f ScaleColor(Color4f& src, float scale) {
    return Color4f(src.r * scale, src.g * scale, src.b * scale, src.a * scale);
}

static inline void NormalizeFlareColor(Color4f& src, Color4f& dst) {
    float peak = src.r;
    if (src.g > peak) peak = src.g;
    if (src.b > peak) peak = src.b;
    if (peak != 0) {
        float scale = 1.0f / peak;
        dst = ScaleColor(src, scale);
    }
}

extern "C" {
extern void AbortCompiler(const char*, ...);
extern int g_nMapDrawSurfaces;
extern MapDrawSurface g_aMapDrawSurfaces[];

// v50 0x0042a940, v51 0x0042bf60: the inventory name describes a flare emitter.
void EmitAreaPortalSurface(MapDrawSurface* surface) {
    MapSurfaceSettings* settings = surface->settings;
    surface->field84 = g_nMapDrawSurfaces;
    if (g_nMapDrawSurfaces > 0x20000) AbortCompiler("MAX_MAP_DRAW_SURFS");
    MapDrawSurface* out = &g_aMapDrawSurfaces[g_nMapDrawSurfaces++];
    float center[3];
    center[0] = center[1] = center[2] = 0;
    for (int i = 0; i < surface->vertexCount; i++) {
        center[0] += surface->vertices[i].position[0];
        center[1] += surface->vertices[i].position[1];
        center[2] += surface->vertices[i].position[2];
    }
    float scale = 1.0f / surface->vertexCount;
    center[0] *= scale;
    center[1] *= scale;
    center[2] *= scale;
    if (settings->flareOffset != 0) {
        float offset = settings->flareOffset;
        center[0] += offset * surface->normal[0];
        center[1] += offset * surface->normal[1];
        center[2] += offset * surface->normal[2];
    } else {
        center[0] += surface->normal[0];
        center[1] += surface->normal[1];
        center[2] += surface->normal[2];
    }
    out->isEffect = 1;
    out->vectors[0][0] = center[0];
    out->vectors[0][1] = center[1];
    out->vectors[0][2] = center[2];
    out->effector = surface->effector;
    out->settings = settings;
    out->normal[0] = surface->normal[0];
    out->normal[1] = surface->normal[1];
    out->normal[2] = surface->normal[2];
    Color4f color, normalized;
    switch (settings->flareStyle) {
    case 0:
        color.r = color.g = color.b = color.a = 1;
        break;
    case 1:
        color.r = settings->flareColor[0];
        color.g = settings->flareColor[1];
        color.b = settings->flareColor[2];
        color.a = settings->flareColor[3];
        break;
    case 2:
        if (settings->flareLight) {
            float* rgb = settings->flareLight->rgb;
            float r = rgb[0], g = rgb[1], b = rgb[2];
            color.r = r;
            color.g = g;
            color.b = b;
            color.a = 1;
            NormalizeFlareColor(color, color);
        } else {
            color.r = color.g = color.b = color.a = 1;
        }
        break;
    default:
        color.r = color.g = color.b = color.a = 1;
    }
    float power = settings->flarePower;
    if (!power) power = 1;
    power *= color.a;
    color.r *= power;
    color.g *= power;
    color.b *= power;
    // The original leaves the destination unwritten for a zero peak.
    NormalizeFlareColor(color, normalized);
    out->vectors[1][0] = normalized.r;
    out->vectors[1][1] = normalized.g;
    out->vectors[1][2] = normalized.b;
    out->page = -1;
    out->fogIndex = surface->fogIndex;
}
}

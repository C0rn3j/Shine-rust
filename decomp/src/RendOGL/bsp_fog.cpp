#include "ogl_bsp_load.h"

extern "C" OGLRenderer* g_pRenderer;

void OGLBspModel::LoadBspFogVolumes() {
    struct DiskFog { char material[64]; int brush, visible_side; };
    uint size = g_pModel_resource->LoadResourceEntryByName("SFog");
    if (!size || g_cvar_r_NoFog.integer_value) {
        fog_volume_count = 0;
        return;
    }
    if (size % sizeof(DiskFog))
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "CModelBsp::mfLoadFog: funny data size in resource <%s>", name);
    DiskFog* src = (DiskFog*)g_pModel_resource->GetCachedResourceEntryBufferByName("SFog");
    int count = size / sizeof(DiskFog) + 1;
    fog_volume_count = count;
    AllocateBspArray(fog_volumes, count);
    size = g_pModel_resource->GetResourceEntryLengthByName("SBrushes");
    DiskBrush* brushes_in = (DiskBrush*)g_pModel_resource->GetCachedResourceEntryBufferByName("SBrushes");
    int num_brushes = size / sizeof(DiskBrush);
    size = g_pModel_resource->GetResourceEntryLengthByName("SBrushSides");
    DiskSide* sides = (DiskSide*)g_pModel_resource->GetCachedResourceEntryBufferByName("SBrushSides");
    int num_sides = size / sizeof(DiskSide);

    // Surface fog index zero means no fog. Disk indices start one slot later.
    for (int i = 1; i < count; ++i, ++src) {
        // Keep the array base load ahead of the running byte offset on VC6.
        OGLBspFogVolume* const volatile& data = fog_volumes.data;
        OGLBspFogVolume* fog = &data[i];
        fog->source_brush_index = g_pfnLittle_long(src->brush);
        if (fog->source_brush_index >= num_brushes)
            g_pEngine_import->methods->fatal(g_pEngine_import,
                "CModelBsp::mfLoadFog: fog brushNumber out of range (%d) in resource <%s>",
                fog->source_brush_index, name);
        DiskBrush* brush = &brushes_in[fog->source_brush_index];
        int first = g_pfnLittle_long(brush->first_side);
        if (first > num_sides)
            g_pEngine_import->methods->fatal(g_pEngine_import,
                "CModelBsp::mfLoadFog: fog brush sideNumber out of range (%d) in resource <%s>",
                first, name);
        DiskSide* side = &sides[g_pfnLittle_long(brush->first_side)];
        fog->bounds_min[0] = -planes[g_pfnLittle_long(side->plane)].distance;
        side = &sides[g_pfnLittle_long(brush->first_side) + 1];
        fog->bounds_max[0] = planes[g_pfnLittle_long(side->plane)].distance;
        side = &sides[g_pfnLittle_long(brush->first_side) + 2];
        fog->bounds_min[1] = -planes[g_pfnLittle_long(side->plane)].distance;
        side = &sides[g_pfnLittle_long(brush->first_side) + 3];
        fog->bounds_max[1] = planes[g_pfnLittle_long(side->plane)].distance;
        side = &sides[g_pfnLittle_long(brush->first_side) + 4];
        fog->bounds_min[2] = -planes[g_pfnLittle_long(side->plane)].distance;
        side = &sides[g_pfnLittle_long(brush->first_side) + 5];
        fog->bounds_max[2] = planes[g_pfnLittle_long(side->plane)].distance;

        OGLEffector* effect = g_pRenderer->FindOrCreateEffectorVirtual(src->material, -1, 1, 0x400);
        uchar color[4];
        color[0] = (uchar)(effect->fog.color[0] * 255);
        color[1] = (uchar)(effect->fog.color[1] * 255);
        color[2] = (uchar)(effect->fog.color[2] * 255);
        color[3] = 255;
        fog->packed_color = *(uint*)color;
        float density = effect->fog.density;
        if (density < 1) density = 1;
        int axis = effect->fog.axis;
        if (!g_cvar_r_FogNoTess.integer_value) {
            if (axis) fog->density_factor = (float)(2.0 / (density * density));
            else fog->density_factor = (float)(1.0 / density);
        } else {
            effect->fog.density = density * 2;
            if (effect->fog.wave.kind != OGL_WAVE_INVALID) {
                effect->fog.wave.base *= 2;
                effect->fog.wave.amplitude *= 2;
            }
            fog->density_factor = (float)(1.0 / (effect->fog.density * 8.0));
        }
        fog->settings = effect->fog;
        if (axis > 0) {
            fog->aPlane_normal[2] = -1;
            fog->flPlane_distance = -fog->bounds_max[2];
        } else if (axis < 0) {
            fog->aPlane_normal[2] = 1;
            fog->flPlane_distance = fog->bounds_min[2];
        }
    }
}

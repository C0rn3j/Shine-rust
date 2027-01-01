#include "ogl_bsp_load.h"

extern "C" {
extern OGLRenderer* g_pRenderer;
__declspec(dllimport) double __cdecl ceil(double);
__declspec(dllimport) double __cdecl floor(double);
}

void OGLBspModel::LoadBspLightGrid() {
    light_grid_step[0] = 64;
    light_grid_step[1] = 64;
    light_grid_step[2] = 128;
    light_grid_inv_step[0] = 1.0f / light_grid_step[0];
    light_grid_inv_step[1] = 1.0f / light_grid_step[1];
    light_grid_inv_step[2] = 1.0f / light_grid_step[2];
    float maxs[3];
    for (int i = 0; i < 3; ++i) {
        light_grid_origin[i] = ceil(submodels[0].mins[i] / light_grid_step[i]) * light_grid_step[i];
        double aligned = (light_grid_step[i] * floor(submodels[0].maxs[i] / light_grid_step[i]));
        maxs[i] = aligned;
        light_grid_bounds[i] = (int)((maxs[i] - light_grid_origin[i]) / light_grid_step[i] + 1);
    }
    uint size = g_pModel_resource->LoadResourceEntryByName("SGridPoints");
    if (!size) {
        light_grid_point_count = 0;
        return;
    }
    int count = light_grid_bounds[0] * light_grid_bounds[1] * light_grid_bounds[2];
    if (size != count * sizeof(OGLWorldLightGridSample)) {
        g_pEngine_import->methods->log(g_pEngine_import, 3, "Light grid mismatch");
        light_grid_point_count = 0;
        return;
    }
    AllocateBspArray(light_grid_points, count);
    light_grid_point_count = count;
    void* src = g_pModel_resource->GetCachedResourceEntryBufferByName("SGridPoints");
    memcpy(light_grid_points.data, src, count * sizeof(OGLWorldLightGridSample));
    for (i = 0; i < count; ++i) {
        int shift = g_cvar_r_MapOverbrightBits.integer_value - g_pRenderer->overbright_bits;
        int r = light_grid_points[i].ambient[0] << shift;
        int g = light_grid_points[i].ambient[1] << shift;
        int b = light_grid_points[i].ambient[2] << shift;
        if ((r | g | b) > 255) {
            int peak = r > g ? r : g;
            peak = peak > b ? peak : b;
            r = r * 255 / peak;
            g = g * 255 / peak;
            b = b * 255 / peak;
        }
        light_grid_points[i].ambient[0] = (uchar)r;
        light_grid_points[i].ambient[1] = (uchar)g;
        light_grid_points[i].ambient[2] = (uchar)b;
        r = light_grid_points[i].direct[0] << shift;
        g = light_grid_points[i].direct[1] << shift;
        b = light_grid_points[i].direct[2] << shift;
        if ((r | g | b) > 255) {
            int peak = r > g ? r : g;
            peak = peak > b ? peak : b;
            r = r * 255 / peak;
            g = g * 255 / peak;
            b = b * 255 / peak;
        }
        light_grid_points[i].direct[0] = (uchar)r;
        light_grid_points[i].direct[1] = (uchar)g;
        light_grid_points[i].direct[2] = (uchar)b;
    }
}

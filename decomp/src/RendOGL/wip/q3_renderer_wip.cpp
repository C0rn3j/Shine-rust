#include "ogl_renderer.h"
#include "ogl_view.h"
#include "ogl_cvars.h"
#include "ogl_shader_eval.h"
#include "ogl_bsp.h"

struct OGLPortalOrient {
    float origin[3];
    float axis[3][3];
};
typedef char CheckPortalOrientSize[sizeof(OGLPortalOrient) == 0x30 ? 1 : -1];

struct OGLPortalSurfaceEntry {
    int pad_00[3];
    OGLClientEffect* element;
};

struct OGLPortalSurfaceGroup {
    int pad_00;
    int count;
    OGLPortalSurfaceEntry* entries[128];
};

struct OGLEffectorHeader {
    const char* name;
    uchar pad_04[0x0c];
    uint flags;
};

extern "C" {
extern float g_aWave_sin_table[1024];
extern float g_aWave_square_table[1024];
extern float g_aWave_triangle_table[1024];
extern float g_flRender_frame_delta;
extern float g_flRender_scene_time;
extern float g_flFloat_to_int_bias;
extern float* g_pBatch_vertex_buffer;
extern float* g_pBatch_vertex_buffer_base;
extern int g_batch_vertex_stride;
extern int g_render_batch_vertex_count;
extern OGLEffectorHeader* g_pCurrent_batch_effector;

extern OGLSceneRenderEntry* g_pCurrent_render_entity;
extern float g_flSampled_ambient_r, g_flSampled_ambient_g, g_flSampled_ambient_b;
extern float g_flSampled_direct_r, g_flSampled_direct_g, g_flSampled_direct_b;
extern OGLPackedColor g_dwSampled_ambient_rgba;
extern int g_nScript_color_bgr_swap;
extern float g_aVec3_zero[3];

void __cdecl SetObjectTransformAndLocalView(float* origin, float* axis);
void __cdecl BuildPerpendicularVectorCandidate(float* dst, float* src);
void __cdecl AnglesToDirectionVectors(float* angles, float* forward, float* right, float* up);
void __cdecl RotateVectorAroundAxis(float* dst, float* dir, float* point, float degrees);
void __cdecl ResetWorldTransformAndViewState();
void __cdecl TransformPointBetweenFrames(float* in, OGLPortalOrient* src, OGLPortalOrient* dst, float* out);
double __cdecl sqrt(double);
double __cdecl floor(double);
#pragma intrinsic(sqrt)

// 0x200432f0: RB_CalcDeformVertexes (Q3 tr_shade_calc.c)
void __cdecl DeformVerticesAlongNormalsWave(OGLVertexWaveDeform* deform) {
    float scale;
    int i;
    float* xyz;
    float* normal;
    int kind = deform->wave.kind;

    if (deform->wave.frequency == 0.0f) {
        if (kind != OGL_WAVE_SIN && kind != OGL_WAVE_SQUARE && kind != OGL_WAVE_TRIANGLE) {
            g_pEngine_import->methods->fatal(g_pEngine_import,
                "ERROR: fWaveDeform_C called with invalid wavefunc %d in Effector '%s'\n",
                kind, g_pCurrent_batch_effector->name);
        }
        int idx = (int)((g_flRender_frame_delta * deform->wave.frequency + deform->wave.phase) * 1024.0f);
        scale = (g_aWave_sin_table[idx & 0x3ff] + deform->wave.base) *
                (deform->wave.amplitude * g_cvar_r_WaveScale.numeric_value);
        xyz = g_pBatch_vertex_buffer;
        normal = g_pBatch_vertex_buffer_base;
        if (!(g_pCurrent_batch_effector->flags & EF_NO_DEFORM_EDGES)) {
            for (i = 0; i < g_render_batch_vertex_count; i++) {
                xyz[0] += scale * normal[0];
                xyz[1] += scale * normal[1];
                xyz[2] += scale * normal[2];
                xyz = (float*)((uchar*)xyz + g_batch_vertex_stride);
                normal += 4;
            }
        } else {
            for (i = 0; i < g_render_batch_vertex_count; i++) {
                if (normal[3] == 0.0f) {
                    xyz[0] += scale * normal[0];
                    xyz[1] += scale * normal[1];
                    xyz[2] += scale * normal[2];
                }
                xyz = (float*)((uchar*)xyz + g_batch_vertex_stride);
                normal += 4;
            }
        }
        return;
    }

    float* table;
    if (kind == OGL_WAVE_SIN) {
        table = g_aWave_sin_table;
    } else if (kind == OGL_WAVE_SQUARE) {
        table = g_aWave_square_table;
    } else if (kind == OGL_WAVE_TRIANGLE) {
        table = g_aWave_triangle_table;
    } else {
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "ERROR: fWaveDeform_C called with invalid wavefunc %d in Effector '%s'\n",
            kind, g_pCurrent_batch_effector->name);
        return;
    }

    xyz = g_pBatch_vertex_buffer;
    normal = g_pBatch_vertex_buffer_base;
    if (!(g_pCurrent_batch_effector->flags & EF_NO_DEFORM_EDGES)) {
        for (i = 0; i < g_render_batch_vertex_count; i++) {
            float off = (xyz[0] + xyz[1] + xyz[2]) * deform->spatial_scale;
            int idx = (int)((g_flRender_frame_delta * deform->wave.frequency + off + deform->wave.phase) * 1024.0f);
            scale = deform->wave.base + table[idx & 0x3ff] * deform->wave.amplitude * g_cvar_r_WaveScale.numeric_value;
            xyz[0] += scale * normal[0];
            xyz[1] += scale * normal[1];
            xyz[2] += scale * normal[2];
            xyz = (float*)((uchar*)xyz + g_batch_vertex_stride);
            normal += 4;
        }
    } else {
        for (i = 0; i < g_render_batch_vertex_count; i++) {
            if (normal[3] == 0.0f) {
                float off = (xyz[0] + xyz[1] + xyz[2]) * deform->spatial_scale;
                int idx = (int)((g_flRender_frame_delta * deform->wave.frequency + off + deform->wave.phase) * 1024.0f);
                scale = deform->wave.base + table[idx & 0x3ff] * deform->wave.amplitude * g_cvar_r_WaveScale.numeric_value;
                xyz[0] += scale * normal[0];
                xyz[1] += scale * normal[1];
                xyz[2] += scale * normal[2];
            }
            xyz = (float*)((uchar*)xyz + g_batch_vertex_stride);
            normal += 4;
        }
    }
}
}

struct OGLQ3RendererHelpers : OGLRenderer {
    // 0x20049420: R_SetupEntityLightingGrid (Q3 tr_light.c)
    void SampleWorldAndDynamicLightingAtPoint(float* world_pos);
    // 0x2004aa00: R_GetPortalOrientations (Q3 tr_main.c)
    int BuildPortalOrMirrorCoordinateFrames(OGLClientEffect* elem, int entity_num,
                                            OGLPortalOrient* surface, OGLPortalOrient* camera,
                                            int* mirror);
    // 0x2004aed0: R_MirrorViewBySurface (Q3 tr_main.c)
    int BuildPortalViewState(OGLPortalSurfaceGroup* group, int entity_num,
                             OGLViewState* old_view, OGLViewState* new_view);
};

void OGLQ3RendererHelpers::SampleWorldAndDynamicLightingAtPoint(float* world_pos) {
    float origin[3];
    origin[0] = world_pos[0];
    origin[1] = world_pos[1];
    origin[2] = world_pos[2];

    if (!g_pBsp_world->light_grid_point_count) {
        g_flSampled_ambient_r = g_flSampled_ambient_g = g_flSampled_ambient_b = identity_light * 255.0f;
        g_flSampled_direct_r = g_flSampled_direct_g = g_flSampled_direct_b = identity_light * 255.0f;
        g_pCurrent_render_entity->world_shadow_light_dir[0] = g_aGlobal_sun_dir[0];
        g_pCurrent_render_entity->world_shadow_light_dir[1] = g_aGlobal_sun_dir[1];
        g_pCurrent_render_entity->world_shadow_light_dir[2] = g_aGlobal_sun_dir[2];
    } else {
        float lightOrigin[3];
        int pos[3], gridStep[3];
        float frac[3];
        lightOrigin[0] = world_pos[0] - g_pBsp_world->light_grid_origin[0];
        lightOrigin[1] = world_pos[1] - g_pBsp_world->light_grid_origin[1];
        lightOrigin[2] = world_pos[2] - g_pBsp_world->light_grid_origin[2];

        for (int i = 0; i < 3; i++) {
            float v = lightOrigin[i] * g_pBsp_world->light_grid_inv_step[i];
            pos[i] = (int)floor(v);
            frac[i] = v - pos[i];
            if (pos[i] < 0) pos[i] = 0;
            else if (pos[i] >= g_pBsp_world->light_grid_bounds[i] - 1) pos[i] = g_pBsp_world->light_grid_bounds[i] - 1;
        }

        g_flSampled_ambient_r = g_flSampled_ambient_g = g_flSampled_ambient_b = 0.0f;
        g_flSampled_direct_r = g_flSampled_direct_g = g_flSampled_direct_b = 0.0f;

        gridStep[0] = 8;
        gridStep[1] = 8 * g_pBsp_world->light_grid_bounds[0];
        gridStep[2] = 8 * g_pBsp_world->light_grid_bounds[0] * g_pBsp_world->light_grid_bounds[1];
        uchar* gridData = (uchar*)g_pBsp_world->light_grid_points.data + pos[0] * gridStep[0] + pos[1] * gridStep[1] + pos[2] * gridStep[2];

        float totalFactor = 0.0f;
        float dir[3] = {0.0f, 0.0f, 0.0f};
        for (int c = 0; c < 8; c++) {
            float factor = 1.0f;
            uchar* data = gridData;
            for (int k = 0; k < 3; k++) {
                if (c & (1 << k)) {
                    factor *= frac[k];
                    data += gridStep[k];
                } else {
                    factor *= (1.0f - frac[k]);
                }
            }
            if (!(data[0] + data[1] + data[2]))
                continue;
            totalFactor += factor;
            g_flSampled_ambient_r += factor * data[0];
            g_flSampled_ambient_g += factor * data[1];
            g_flSampled_ambient_b += factor * data[2];
            g_flSampled_direct_r += factor * data[3];
            g_flSampled_direct_g += factor * data[4];
            g_flSampled_direct_b += factor * data[5];

            int lat = data[7] * 4;
            int lng = data[6] * 4;
            dir[0] += g_aWave_sin_table[(lat + 256) & 0x3ff] * g_aWave_sin_table[lng] * factor;
            dir[1] += g_aWave_sin_table[lat] * g_aWave_sin_table[lng] * factor;
            dir[2] += g_aWave_sin_table[(lng + 256) & 0x3ff] * factor;
        }

        if (totalFactor > 0.0f && totalFactor < 0.99f) {
            float inv = 1.0f / totalFactor;
            g_flSampled_ambient_r *= inv;
            g_flSampled_ambient_g *= inv;
            g_flSampled_ambient_b *= inv;
            g_flSampled_direct_r *= inv;
            g_flSampled_direct_g *= inv;
            g_flSampled_direct_b *= inv;
        }

        g_flSampled_ambient_r *= g_cvar_r_AmbientLightScale.numeric_value;
        g_flSampled_ambient_g *= g_cvar_r_AmbientLightScale.numeric_value;
        g_flSampled_ambient_b *= g_cvar_r_AmbientLightScale.numeric_value;
        g_flSampled_direct_r *= g_cvar_r_DirectLightScale.numeric_value;
        g_flSampled_direct_g *= g_cvar_r_DirectLightScale.numeric_value;
        g_flSampled_direct_b *= g_cvar_r_DirectLightScale.numeric_value;

        float len = (float)sqrt(dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]);
        if (len == 0.0f) {
            g_pCurrent_render_entity->world_shadow_light_dir[0] = 0.0f;
            g_pCurrent_render_entity->world_shadow_light_dir[1] = 0.0f;
            g_pCurrent_render_entity->world_shadow_light_dir[2] = 0.0f;
        } else {
            float inv = 1.0f / len;
            g_pCurrent_render_entity->world_shadow_light_dir[0] = dir[0] * inv;
            g_pCurrent_render_entity->world_shadow_light_dir[1] = dir[1] * inv;
            g_pCurrent_render_entity->world_shadow_light_dir[2] = dir[2] * inv;
        }
    }

    g_flSampled_ambient_r += identity_light * 32.0f;
    g_flSampled_ambient_g += identity_light * 32.0f;
    g_flSampled_ambient_b += identity_light * 32.0f;

    float dmag = (float)sqrt(g_flSampled_direct_r * g_flSampled_direct_r +
                             g_flSampled_direct_g * g_flSampled_direct_g +
                             g_flSampled_direct_b * g_flSampled_direct_b);
    float lightDir[3];
    lightDir[0] = g_pCurrent_render_entity->world_shadow_light_dir[0] * dmag;
    lightDir[1] = g_pCurrent_render_entity->world_shadow_light_dir[1] * dmag;
    lightDir[2] = g_pCurrent_render_entity->world_shadow_light_dir[2] * dmag;

    for (int d = 0; d < g_OGLRenderFrameInput.light_count; d++) {
        OGLDynamicLight* dl = &g_OGLRenderFrameInput.lights[d];
        if (dl->flags & 0x10)
            continue;
        float dv[3];
        dv[0] = dl->world_position[0] - origin[0];
        dv[1] = dl->world_position[1] - origin[1];
        dv[2] = dl->world_position[2] - origin[2];
        float dist = (float)sqrt(dv[0] * dv[0] + dv[1] * dv[1] + dv[2] * dv[2]);
        if (dist != 0.0f) {
            float inv = 1.0f / dist;
            dv[0] *= inv;
            dv[1] *= inv;
            dv[2] *= inv;
        }
        if (dist < 16.0f) dist = 16.0f;
        float contrib = (dl->radius * dl->radius * 16.0f) / (dist * dist);
        g_flSampled_direct_r += dl->color_rgb[0] * contrib;
        g_flSampled_direct_g += dl->color_rgb[1] * contrib;
        g_flSampled_direct_b += dl->color_rgb[2] * contrib;
        lightDir[0] += dv[0] * contrib;
        lightDir[1] += dv[1] * contrib;
        lightDir[2] += dv[2] * contrib;
    }

    float* amb = &g_flSampled_ambient_r;
    for (int j = 0; j < 3; j++) {
        if (amb[j] > (float)identity_light_byte)
            amb[j] = (float)identity_light_byte;
    }

    if (g_cvar_r_ShowLightInfo.integer_value && (g_pCurrent_render_entity->entity_flags & 0x4)) {
        g_pEngine_import->methods->log(g_pEngine_import, 5, "Ambient: %d, Direct: %d\n",
            (int)g_flSampled_ambient_r, (int)g_flSampled_direct_r);
    }

    if (g_nScript_color_bgr_swap) {
        float t = g_flSampled_ambient_r;
        g_flSampled_ambient_r = g_flSampled_ambient_b;
        g_flSampled_ambient_b = t;
        t = g_flSampled_direct_r;
        g_flSampled_direct_r = g_flSampled_direct_b;
        g_flSampled_direct_b = t;
    }

    g_dwSampled_ambient_rgba.b[3] = 255;
    g_dwSampled_ambient_rgba.b[0] = (uchar)(int)g_flSampled_ambient_r;
    g_dwSampled_ambient_rgba.b[1] = (uchar)(int)g_flSampled_ambient_g;
    g_dwSampled_ambient_rgba.b[2] = (uchar)(int)g_flSampled_ambient_b;

    float len = (float)sqrt(lightDir[0] * lightDir[0] + lightDir[1] * lightDir[1] + lightDir[2] * lightDir[2]);
    if (len == 0.0f) {
        g_pCurrent_render_entity->world_shadow_light_dir[0] = 0.0f;
        g_pCurrent_render_entity->world_shadow_light_dir[1] = 0.0f;
        g_pCurrent_render_entity->world_shadow_light_dir[2] = 0.0f;
    } else {
        float inv = 1.0f / len;
        g_pCurrent_render_entity->world_shadow_light_dir[0] = lightDir[0] * inv;
        g_pCurrent_render_entity->world_shadow_light_dir[1] = lightDir[1] * inv;
        g_pCurrent_render_entity->world_shadow_light_dir[2] = lightDir[2] * inv;
    }
}

int OGLQ3RendererHelpers::BuildPortalOrMirrorCoordinateFrames(
    OGLClientEffect* elem, int entity_num, OGLPortalOrient* surface, OGLPortalOrient* camera, int* mirror) {
    OGLPlane originalPlane, transformed;
    OGLSceneObject* e = 0;
    elem->CopyRenderElementPlane(&originalPlane);

    if (entity_num < 0) {
        transformed = originalPlane;
    } else {
        e = g_OGLRenderFrameInput.scene_entities[entity_num];
        SetObjectTransformAndLocalView(e->origin, e->aRender_axis);
        transformed.normal[0] = originalPlane.normal[0] * g_OGLObjectTransformState.aBasis[0] +
                                originalPlane.normal[1] * g_OGLObjectTransformState.aBasis[3] +
                                originalPlane.normal[2] * g_OGLObjectTransformState.aBasis[6];
        transformed.normal[1] = originalPlane.normal[0] * g_OGLObjectTransformState.aBasis[1] +
                                originalPlane.normal[1] * g_OGLObjectTransformState.aBasis[4] +
                                originalPlane.normal[2] * g_OGLObjectTransformState.aBasis[7];
        transformed.normal[2] = originalPlane.normal[0] * g_OGLObjectTransformState.aBasis[2] +
                                originalPlane.normal[1] * g_OGLObjectTransformState.aBasis[5] +
                                originalPlane.normal[2] * g_OGLObjectTransformState.aBasis[8];
        float center[3];
        elem->ComputeCenter(center);
        float wcenter[3];
        wcenter[0] = center[0] * g_OGLObjectTransformState.aBasis[0] +
                     center[1] * g_OGLObjectTransformState.aBasis[3] +
                     center[2] * g_OGLObjectTransformState.aBasis[6] + e->origin[0];
        wcenter[1] = center[0] * g_OGLObjectTransformState.aBasis[1] +
                     center[1] * g_OGLObjectTransformState.aBasis[4] +
                     center[2] * g_OGLObjectTransformState.aBasis[7] + e->origin[1];
        wcenter[2] = center[0] * g_OGLObjectTransformState.aBasis[2] +
                     center[1] * g_OGLObjectTransformState.aBasis[5] +
                     center[2] * g_OGLObjectTransformState.aBasis[8] + e->origin[2];
        transformed.distance = transformed.normal[0] * wcenter[0] +
                               transformed.normal[1] * wcenter[1] +
                               transformed.normal[2] * wcenter[2];
        originalPlane.distance += originalPlane.normal[0] * g_OGLObjectTransformState.aOrigin[0] +
                                  originalPlane.normal[1] * g_OGLObjectTransformState.aOrigin[1] +
                                  originalPlane.normal[2] * g_OGLObjectTransformState.aOrigin[2];
    }

    surface->axis[0][0] = transformed.normal[0];
    surface->axis[0][1] = transformed.normal[1];
    surface->axis[0][2] = transformed.normal[2];
    BuildPerpendicularVectorCandidate(surface->axis[1], surface->axis[0]);
    surface->axis[2][0] = surface->axis[1][2] * surface->axis[0][1] - surface->axis[1][1] * surface->axis[0][2];
    surface->axis[2][1] = surface->axis[1][0] * surface->axis[0][2] - surface->axis[1][2] * surface->axis[0][0];
    surface->axis[2][2] = surface->axis[0][0] * surface->axis[1][1] - surface->axis[0][1] * surface->axis[1][0];

    if (!e || !(e->entity_flags & 0x20)) {
        surface->origin[0] = transformed.normal[0] * transformed.distance;
        surface->origin[1] = transformed.normal[1] * transformed.distance;
        surface->origin[2] = transformed.normal[2] * transformed.distance;
        camera->origin[0] = surface->origin[0];
        camera->origin[1] = surface->origin[1];
        camera->origin[2] = surface->origin[2];
        camera->axis[0][0] = g_aVec3_zero[0] - surface->axis[0][0];
        camera->axis[0][1] = g_aVec3_zero[1] - surface->axis[0][1];
        camera->axis[0][2] = g_aVec3_zero[2] - surface->axis[0][2];
        camera->axis[1][0] = surface->axis[1][0];
        camera->axis[1][1] = surface->axis[1][1];
        camera->axis[1][2] = surface->axis[1][2];
        camera->axis[2][0] = surface->axis[2][0];
        camera->axis[2][1] = surface->axis[2][1];
        camera->axis[2][2] = surface->axis[2][2];
        *mirror = 1;

        float d = (g_OGLViewState.aOrigin[0] * transformed.normal[0] +
                   g_OGLViewState.aOrigin[1] * transformed.normal[1] +
                   g_OGLViewState.aOrigin[2] * transformed.normal[2]) - transformed.distance;
        d *= 2.0f;
        camera->origin[0] = g_OGLViewState.aOrigin[0] - d * transformed.normal[0];
        camera->origin[1] = g_OGLViewState.aOrigin[1] - d * transformed.normal[1];
        camera->origin[2] = g_OGLViewState.aOrigin[2] - d * transformed.normal[2];
        camera->origin[0] = g_OGLViewState.aOrigin[0] + (camera->origin[0] - g_OGLViewState.aOrigin[0]) * 0.499f;
        camera->origin[1] = g_OGLViewState.aOrigin[1] + (camera->origin[1] - g_OGLViewState.aOrigin[1]) * 0.499f;
        camera->origin[2] = g_OGLViewState.aOrigin[2] + (camera->origin[2] - g_OGLViewState.aOrigin[2]) * 0.499f;
        return 1;
    }

    camera->origin[0] = e->old_origin[0];
    camera->origin[1] = e->old_origin[1];
    camera->origin[2] = e->old_origin[2];
    float right[3];
    AnglesToDirectionVectors(e->old_angles, camera->axis[0], right, camera->axis[2]);
    camera->axis[1][0] = g_aVec3_zero[0] - right[0];
    camera->axis[1][1] = g_aVec3_zero[1] - right[1];
    camera->axis[1][2] = g_aVec3_zero[2] - right[2];
    camera->axis[0][0] = g_aVec3_zero[0] - camera->axis[0][0];
    camera->axis[0][1] = g_aVec3_zero[1] - camera->axis[0][1];
    camera->axis[0][2] = g_aVec3_zero[2] - camera->axis[0][2];
    camera->axis[1][0] = g_aVec3_zero[0] - camera->axis[1][0];
    camera->axis[1][1] = g_aVec3_zero[1] - camera->axis[1][1];
    camera->axis[1][2] = g_aVec3_zero[2] - camera->axis[1][2];

    float spin = *(float*)((uchar*)e + 0x3b8);
    if (spin != 0.0f) {
        RotateVectorAroundAxis(camera->axis[1], camera->axis[0], right, (float)(int)spin * g_flRender_scene_time);
    }
    camera->axis[2][0] = camera->axis[1][2] * camera->axis[0][1] - camera->axis[0][2] * camera->axis[1][1];
    camera->axis[2][1] = camera->axis[0][2] * camera->axis[1][0] - camera->axis[1][2] * camera->axis[0][0];
    camera->axis[2][2] = camera->axis[0][0] * camera->axis[1][1] - camera->axis[1][0] * camera->axis[0][1];
    *mirror = 0;
    return 1;
}

int OGLQ3RendererHelpers::BuildPortalViewState(
    OGLPortalSurfaceGroup* group, int entity_num, OGLViewState* old_view, OGLViewState* new_view) {
    float points[1024][8];
    OGLPortalOrient surface, camera;
    *new_view = *old_view;
    if (entity_num > 0)
        g_pCurrent_render_entity = (OGLSceneRenderEntry*)g_OGLRenderFrameInput.scene_entities[entity_num];
    ResetWorldTransformAndViewState();

    int total = 0;
    int first = -1;
    for (int i = 0; i < group->count; i++) {
        OGLClientEffect* elem = group->entries[i]->element;
        int n = elem->TransformElementMatrixRows(0, 0, 0, 0, 0);
        total += n;
        if (total && first < 0) first = i;
        if (total >= 1024) break;
    }
    if (!total) return 0;

    int andBits = -1;
    for (int p = 0; p < total; p++) {
        int bits = 0;
        for (int axis = 0; axis < 3; axis++) {
            if (points[p][axis] >= points[p][3]) bits |= 1 << (axis * 2);
            else if (points[p][axis] <= -points[p][3]) bits |= 1 << (axis * 2 + 1);
        }
        andBits &= bits;
    }

    new_view->flags |= 1;
    int is_mirror = 0;
    if (!BuildPortalOrMirrorCoordinateFrames(group->entries[first]->element, entity_num, &surface, &camera, &is_mirror))
        return 0;
    if (is_mirror)
        new_view->flags |= 2;

    TransformPointBetweenFrames(old_view->aOrigin, &surface, &camera, new_view->aOrigin);
    new_view->mirror_plane.normal[0] = g_aVec3_zero[0] - camera.axis[0][0];
    new_view->mirror_plane.normal[1] = g_aVec3_zero[1] - camera.axis[0][1];
    new_view->mirror_plane.normal[2] = g_aVec3_zero[2] - camera.axis[0][2];
    new_view->mirror_plane.distance = camera.origin[0] * new_view->mirror_plane.normal[0] +
                                      camera.origin[1] * new_view->mirror_plane.normal[1] +
                                      camera.origin[2] * new_view->mirror_plane.normal[2];

    float* src_axes[3] = { old_view->aForward, old_view->right, old_view->up };
    float* dst_axes[3] = { new_view->aForward, new_view->right, new_view->up };
    for (int a = 0; a < 3; a++) {
        dst_axes[a][0] = dst_axes[a][1] = dst_axes[a][2] = 0.0f;
        for (int k = 0; k < 3; k++) {
            float d = surface.axis[k][0] * src_axes[a][0] +
                      surface.axis[k][1] * src_axes[a][1] +
                      surface.axis[k][2] * src_axes[a][2];
            dst_axes[a][0] += d * camera.axis[k][0];
            dst_axes[a][1] += d * camera.axis[k][1];
            dst_axes[a][2] += d * camera.axis[k][2];
        }
    }

    draw_special_entities = (int)group;
    g_nView_vis_stamp++;
    return 1;
}

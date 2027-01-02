#include "ogl_shader_eval.h"
#include "ogl_fast_math.h"

extern "C" {

// External CRT import from MSVCRT.DLL.
__declspec(dllimport) double __cdecl ceil(double x);
double __cdecl pow(double x, double y);
#pragma intrinsic(pow)

// External globals.
extern OGLSceneRenderEntry* g_pCurrent_render_entity;
extern int g_nScript_color_bgr_swap;
extern void* g_pBatch_vertex_buffer;
extern int g_batch_color_field_offset;
extern int g_batch_uv_field_offset;
extern int g_batch_vertex_stride;
extern int g_render_batch_vertex_count;
extern float* g_pBatch_vertex_buffer_base;
extern float* g_batch_separate_uv_array;
extern float* g_pBatch_vertex_fog_factors;
extern OGLEffector* g_pCurrent_batch_effector;
extern OGLBspFogVolume* g_pCurrent_batch_fog_volume;
extern OGLRendererLightScale* g_pRenderer;
extern OGLObjectTransformState g_OGLObjectTransformState;
extern OGLViewState g_OGLViewState;
extern float g_flRender_scene_time;
extern float g_flRender_frame_delta;
extern float g_cvar_r_WaveScale_value;
extern int g_cvar_r_FogNoTess_value;
extern float g_aWave_sin_table[1024];
extern float g_aWave_square_table[1024];
extern float g_aWave_triangle_table[1024];
extern float g_aWave_sawtooth_table[1024];
extern float g_aWave_inv_sawtooth_table[1024];
extern float g_aWave_hill_table[1024];
extern float g_flSpecular_pow_exponent;
extern float g_aflSpecular_pow_table[16384];
extern uint g_dwRenderFrameFlags;
extern OGLDynamicLight* g_pActiveDlights;
extern int g_nActive_dlight_count;
extern float g_flSampled_ambient_r;
extern float g_flSampled_ambient_g;
extern float g_flSampled_ambient_b;
extern uint g_dwSampled_ambient_rgba;
extern float g_flSampled_direct_r;
extern float g_flSampled_direct_g;
extern float g_flSampled_direct_b;
extern float g_aFog_table[256];
extern float g_vDeform_center[3];

static __forceinline int QRoundSigned(float x) {
    double d = (double)(x + 4503601774854144.0f);
    return (*(int*)&d) + (int)0x80000000;
}

static __forceinline float LookupFogFactorImpl(float s, float t) {
    float f = (float)(s - (1.0 / 512.0));
    if (f < 0.0f)
        return 0.0f;
    if (t < (1.0 / 32.0))
        return 0.0f;
    if (t < (31.0 / 32.0))
        f = (float)(f * (t - (1.0 / 32.0)) * 1.0666666);
    f *= 8.0f;
    if (f > 1.0f)
        f = 1.0f;
    return g_aFog_table[-(int)(f * -255.0f)];
}

// 0x20041e30: EvaluateEffectorWaveformAtGlobalTime
float __cdecl EvaluateEffectorWaveformAtGlobalTime(OGLEffectorWaveform* waveform) {
    switch (waveform->kind) {
    case OGL_WAVE_INVALID:
        g_pEngine_import->methods->fatal(g_pEngine_import, "EvalWaveForm called with 'EWF_None' in Effector '%s'\n", g_pCurrent_batch_effector->name);
        return 1.0f;
    case OGL_WAVE_SIN: {
        int idx = QRound((float)((g_flRender_frame_delta * waveform->frequency + waveform->phase) * 1024.0)) & 0x3ff;
        return g_aWave_sin_table[idx] * waveform->amplitude + waveform->base;
    }
    case OGL_WAVE_SAWTOOTH: {
        int idx = QRound((float)((g_flRender_frame_delta * waveform->frequency + waveform->phase) * 1024.0)) & 0x3ff;
        return g_aWave_sawtooth_table[idx] * waveform->amplitude + waveform->base;
    }
    case OGL_WAVE_INVERSE_SAWTOOTH: {
        int idx = QRound((float)((g_flRender_frame_delta * waveform->frequency + waveform->phase) * 1024.0)) & 0x3ff;
        return g_aWave_inv_sawtooth_table[idx] * waveform->amplitude + waveform->base;
    }
    case OGL_WAVE_SQUARE: {
        int idx = QRound((float)((g_flRender_frame_delta * waveform->frequency + waveform->phase) * 1024.0)) & 0x3ff;
        return g_aWave_square_table[idx] * waveform->amplitude + waveform->base;
    }
    case OGL_WAVE_TRIANGLE: {
        int idx = QRound((float)((g_flRender_frame_delta * waveform->frequency + waveform->phase) * 1024.0)) & 0x3ff;
        return g_aWave_triangle_table[idx] * waveform->amplitude + waveform->base;
    }
    case OGL_WAVE_HILL: {
        int idx = QRound((float)((g_flRender_frame_delta * waveform->frequency + waveform->phase) * 1024.0)) & 0x3ff;
        return g_aWave_hill_table[idx] * waveform->amplitude + waveform->base;
    }
    case OGL_WAVE_INVERSE_HILL: {
        int idx = QRound((float)((g_flRender_frame_delta * waveform->frequency + waveform->phase) * 1024.0)) & 0x3ff;
        return (1.0f - g_aWave_hill_table[idx]) * waveform->amplitude + waveform->base;
    }
    default:
        g_pEngine_import->methods->fatal(g_pEngine_import, "EvalWaveForm: bad EWF '%d' in Effector '%s'\n", waveform->kind, g_pCurrent_batch_effector->name);
        return 1.0f;
    }
}

// 0x20042050: EvaluateEffectorWaveformAtInput
float __cdecl EvaluateEffectorWaveformAtInput(OGLEffectorWaveform* waveform, float input) {
    if (waveform->clamp_mode == 0) {
        switch (waveform->kind) {
        case OGL_WAVE_INVALID:
            g_pEngine_import->methods->fatal(g_pEngine_import, "EvalWaveForm2 called with 'EWF_None' in Effector '%s'\n", g_pCurrent_batch_effector->name);
            return 1.0f;
        case OGL_WAVE_SIN: {
            int idx = QRound((float)((input * waveform->frequency + waveform->phase) * 1024.0)) & 0x3ff;
            return g_aWave_sin_table[idx] * waveform->amplitude + waveform->base;
        }
        case OGL_WAVE_SAWTOOTH: {
            int idx = QRound((float)((input * waveform->frequency + waveform->phase) * 1024.0)) & 0x3ff;
            return g_aWave_sawtooth_table[idx] * waveform->amplitude + waveform->base;
        }
        case OGL_WAVE_INVERSE_SAWTOOTH: {
            int idx = QRound((float)((input * waveform->frequency + waveform->phase) * 1024.0)) & 0x3ff;
            return g_aWave_inv_sawtooth_table[idx] * waveform->amplitude + waveform->base;
        }
        case OGL_WAVE_SQUARE: {
            int idx = QRound((float)((input * waveform->frequency + waveform->phase) * 1024.0)) & 0x3ff;
            return g_aWave_square_table[idx] * waveform->amplitude + waveform->base;
        }
        case OGL_WAVE_TRIANGLE: {
            int idx = QRound((float)((input * waveform->frequency + waveform->phase) * 1024.0)) & 0x3ff;
            return g_aWave_triangle_table[idx] * waveform->amplitude + waveform->base;
        }
        case OGL_WAVE_HILL: {
            int idx = QRound((float)((input * waveform->frequency + waveform->phase) * 1024.0)) & 0x3ff;
            return g_aWave_hill_table[idx] * waveform->amplitude + waveform->base;
        }
        case OGL_WAVE_INVERSE_HILL: {
            int idx = QRound((float)((input * waveform->frequency + waveform->phase) * 1024.0)) & 0x3ff;
            return (1.0f - g_aWave_hill_table[idx]) * waveform->amplitude + waveform->base;
        }
        default:
            g_pEngine_import->methods->fatal(g_pEngine_import, "EvalWaveForm2: bad EWF '%d' in Effector '%s'\n", waveform->kind, g_pCurrent_batch_effector->name);
            return 1.0f;
        }
    } else {
        switch (waveform->kind) {
        case OGL_WAVE_SIN: {
            int idx = QRoundSigned((float)((input * waveform->frequency + waveform->phase) * 1024.0));
            if (idx > 0x3ff)
                idx = 0x3ff;
            return g_aWave_sin_table[idx] * waveform->amplitude + waveform->base;
        }
        case OGL_WAVE_SAWTOOTH: {
            int idx = QRoundSigned((float)((input * waveform->frequency + waveform->phase) * 1024.0));
            if (idx > 0x3ff)
                idx = 0x3ff;
            return g_aWave_sawtooth_table[idx] * waveform->amplitude + waveform->base;
        }
        // Case placement makes VC6 share the first switch's invalid-wave handler.
        case OGL_WAVE_INVALID:
            g_pEngine_import->methods->fatal(g_pEngine_import, "EvalWaveForm2 called with 'EWF_None' in Effector '%s'\n", g_pCurrent_batch_effector->name);
            return 1.0f;
        case OGL_WAVE_INVERSE_SAWTOOTH: {
            int idx = QRoundSigned((float)((input * waveform->frequency + waveform->phase) * 1024.0));
            if (idx > 0x3ff)
                idx = 0x3ff;
            return g_aWave_inv_sawtooth_table[idx] * waveform->amplitude + waveform->base;
        }
        case OGL_WAVE_SQUARE: {
            int idx = QRoundSigned((float)((input * waveform->frequency + waveform->phase) * 1024.0));
            if (idx > 0x3ff)
                idx = 0x3ff;
            return g_aWave_square_table[idx] * waveform->amplitude + waveform->base;
        }
        case OGL_WAVE_TRIANGLE: {
            int idx = QRoundSigned((float)((input * waveform->frequency + waveform->phase) * 1024.0));
            if (idx > 0x3ff)
                idx = 0x3ff;
            return g_aWave_triangle_table[idx] * waveform->amplitude + waveform->base;
        }
        case OGL_WAVE_HILL: {
            int idx = QRoundSigned((float)((input * waveform->frequency + waveform->phase) * 1024.0));
            if (idx > 0x3ff)
                idx = 0x3ff;
            return g_aWave_hill_table[idx] * waveform->amplitude + waveform->base;
        }
        case OGL_WAVE_INVERSE_HILL: {
            int idx = QRoundSigned((float)((input * waveform->frequency + waveform->phase) * 1024.0));
            if (idx > 0x3ff)
                idx = 0x3ff;
            return (1.0f - g_aWave_hill_table[idx]) * waveform->amplitude + waveform->base;
        }
        default:
            g_pEngine_import->methods->fatal(g_pEngine_import, "EvalWaveForm2: bad EWF '%d' in Effector '%s'\n", waveform->kind, g_pCurrent_batch_effector->name);
            return 1.0f;
        }
    }
}

// 0x20042460: ComputeVertexSpecularAlpha
void __cdecl ComputeVertexSpecularAlpha(void) {
    float* pos = (float*)g_pBatch_vertex_buffer;
    for (int i = 0; i < g_render_batch_vertex_count; i++, pos = (float*)((uchar*)pos + g_batch_vertex_stride)) {
        float* n = g_pBatch_vertex_buffer_base + i * 4;
        float d = g_OGLObjectTransformState.aLocal_sun_dir[1] * n[1] +
                  g_OGLObjectTransformState.aLocal_sun_dir[2] * n[2] +
                  g_OGLObjectTransformState.aLocal_sun_dir[0] * n[0];
        float r[3];
        r[0] = (d * n[0] + d * n[0]) - g_OGLObjectTransformState.aLocal_sun_dir[0];
        r[1] = (d * n[1] + d * n[1]) - g_OGLObjectTransformState.aLocal_sun_dir[1];
        r[2] = (d * n[2] + d * n[2]) - g_OGLObjectTransformState.aLocal_sun_dir[2];
        float vx = g_OGLObjectTransformState.aLocal_view_origin[0] - pos[0];
        float vy = g_OGLObjectTransformState.aLocal_view_origin[1] - pos[1];
        float vz = g_OGLObjectTransformState.aLocal_view_origin[2] - pos[2];
        float len2 = vz * vz + vy * vy + vx * vx;
        float xhalf = len2 * 0.5f;
        uint bits = 0x5f3759dfu - (*(uint*)&len2 >> 1);
        float inv = *(float*)&bits;
        inv = (1.5f - (xhalf * inv * inv)) * inv;
        if (inv != 0.0f) {
            vx *= inv;
            vy *= inv;
            vz *= inv;
        }
        float spec = vz * r[2] + vy * r[1] + vx * r[0];
        int val;
        if (spec < 0.0f) {
            val = 0;
        } else {
            float p = (spec > 1.0f) ? (float)pow((double)spec, (double)g_flSpecular_pow_exponent) : g_aflSpecular_pow_table[-(int)(spec * -16383.0f)];
            val = QRoundSigned(p * 255.0f);
            if (val > 255)
                val = 255;
        }
        ((uchar*)pos)[0xf] = (uchar)val;
    }
}

// 0x20042840: AccumulatePointLightSpecularAlpha
void __cdecl AccumulatePointLightSpecularAlpha(float* pLightPos, float flRadiusSq) {
    float invRadiusSq = 1.0f / flRadiusSq;
    float* pos = (float*)g_pBatch_vertex_buffer;
    for (int i = 0; i < g_render_batch_vertex_count; i++, pos = (float*)((uchar*)pos + g_batch_vertex_stride)) {
        float light[3];
        light[0] = pLightPos[0] - pos[0];
        light[1] = pLightPos[1] - pos[1];
        light[2] = pLightPos[2] - pos[2];
        float len2 = light[2] * light[2] + light[1] * light[1] + light[0] * light[0];
        float xhalf = len2 * 0.5f;
        // Only the direction is normalized. Attenuation uses squared distance.
        float inv = len2;
        *(uint*)&inv = 0x5f3759dfu - (*(uint*)&inv >> 1);
        inv = (1.5f - (xhalf * inv * inv)) * inv;
        if (inv == 0.0f) {
            len2 = 0.0f;
        } else {
            light[0] *= inv;
            light[1] *= inv;
            light[2] *= inv;
        }
        if (len2 <= flRadiusSq) {
            float atten = (flRadiusSq - len2) * invRadiusSq;
            float* n = g_pBatch_vertex_buffer_base + i * 4;
            float d = light[0] * n[0] + light[2] * n[2] + light[1] * n[1];
            float rx = (d * n[0] + d * n[0]) - light[0];
            float ry = (d * n[1] + d * n[1]) - light[1];
            float rz = (d * n[2] + d * n[2]) - light[2];
            float vx = g_OGLObjectTransformState.aLocal_view_origin[0] - pos[0];
            float vy = g_OGLObjectTransformState.aLocal_view_origin[1] - pos[1];
            float vz = g_OGLObjectTransformState.aLocal_view_origin[2] - pos[2];
            float vlen2 = vz * vz + vy * vy + vx * vx;
            float vhalf = vlen2 * 0.5f;
            uint vbits = 0x5f3759dfu - (*(uint*)&vlen2 >> 1);
            float vinv = *(float*)&vbits;
            vinv = (1.5f - (vhalf * vinv * vinv)) * vinv;
            if (vinv != 0.0f) {
                vx *= vinv;
                vy *= vinv;
                vz *= vinv;
            }
            float spec = vz * rz + vy * ry + vx * rx;
            if (spec >= 0.0f) {
                float p;
                if (spec > 1.0f)
                    p = (float)pow((double)spec, (double)g_flSpecular_pow_exponent);
                else
                    p = g_aflSpecular_pow_table[-(int)(spec * -16383.0f)];
                int add = (int)(p * atten * 255.0f);
                if ((int)(((uchar*)pos)[0xf]) + add > 255)
                    ((uchar*)pos)[0xf] = 0xff;
                else
                    ((uchar*)pos)[0xf] = (uchar)(((uchar*)pos)[0xf] + add);
            }
        }
    }
}

// 0x20042610: ComputeVertexSpecularAlphaWithPointLights
void __cdecl ComputeVertexSpecularAlphaWithPointLights(void) {
    if ((g_dwRenderFrameFlags & RFI_DISABLE_SUN_SPECULAR) == 0) {
        float* pos = (float*)g_pBatch_vertex_buffer;
        for (int i = 0; i < g_render_batch_vertex_count; i++, pos = (float*)((uchar*)pos + g_batch_vertex_stride)) {
            float* n = g_pBatch_vertex_buffer_base + i * 4;
            float d = g_OGLObjectTransformState.aLocal_sun_dir[1] * n[1] +
                      g_OGLObjectTransformState.aLocal_sun_dir[2] * n[2] +
                      g_OGLObjectTransformState.aLocal_sun_dir[0] * n[0];
            float r[3];
            r[0] = (d * n[0] + d * n[0]) - g_OGLObjectTransformState.aLocal_sun_dir[0];
            r[1] = (d * n[1] + d * n[1]) - g_OGLObjectTransformState.aLocal_sun_dir[1];
            r[2] = (d * n[2] + d * n[2]) - g_OGLObjectTransformState.aLocal_sun_dir[2];
            float vx = g_OGLObjectTransformState.aLocal_view_origin[0] - pos[0];
            float vy = g_OGLObjectTransformState.aLocal_view_origin[1] - pos[1];
            float vz = g_OGLObjectTransformState.aLocal_view_origin[2] - pos[2];
            float len2 = vz * vz + vy * vy + vx * vx;
            float xhalf = len2 * 0.5f;
            uint bits = 0x5f3759dfu - (*(uint*)&len2 >> 1);
            float inv = *(float*)&bits;
            inv = (1.5f - (xhalf * inv * inv)) * inv;
            if (inv != 0.0f) {
                vx *= inv;
                vy *= inv;
                vz *= inv;
            }
            float spec = vz * r[2] + vy * r[1] + vx * r[0];
            int val;
            if (spec < 0.0f) {
                val = 0;
            } else {
                float p = (spec > 1.0f) ? (float)pow((double)spec, (double)g_flSpecular_pow_exponent) : g_aflSpecular_pow_table[-(int)(spec * -16383.0f)];
                val = QRoundSigned(p * 255.0f);
                if (val > 255)
                    val = 255;
            }
            ((uchar*)pos)[0xf] = (uchar)val;
        }
    } else {
        uchar* dst = (uchar*)g_pBatch_vertex_buffer + g_batch_color_field_offset + 3;
        for (int i = 0; i < g_render_batch_vertex_count; i++, dst += g_batch_vertex_stride) {
            *dst = 0;
        }
    }
    for (int i = 0; i < g_nActive_dlight_count; i++) {
        if ((g_pActiveDlights[i].flags & 1) == 0) {
            AccumulatePointLightSpecularAlpha(g_pActiveDlights[i].local_position, g_pActiveDlights[i].radius);
        }
    }
}

// 0x20042aa0: ComputeVertexSpecularRgb
void __cdecl ComputeVertexSpecularRgb(void) {
    int ambient[3];
    ambient[0] = (int)g_OGLObjectTransformState.aSun_color[0] >> 2;
    ambient[1] = (int)g_OGLObjectTransformState.aSun_color[1] >> 2;
    ambient[2] = (int)g_OGLObjectTransformState.aSun_color[2] >> 2;
    float* pos = (float*)g_pBatch_vertex_buffer;
    uchar* dst = (uchar*)g_pBatch_vertex_buffer + g_batch_color_field_offset;
    for (int i = 0; i < g_render_batch_vertex_count; i++, pos = (float*)((uchar*)pos + g_batch_vertex_stride), dst += g_batch_vertex_stride) {
        float* n = g_pBatch_vertex_buffer_base + i * 4;
        float d = g_OGLObjectTransformState.aLocal_sun_dir[0] * n[0];
        d += g_OGLObjectTransformState.aLocal_sun_dir[2] * n[2];
        d += g_OGLObjectTransformState.aLocal_sun_dir[1] * n[1];
        float r[3];
        r[0] = (d * n[0] + d * n[0]) - g_OGLObjectTransformState.aLocal_sun_dir[0];
        r[1] = (d * n[1] + d * n[1]) - g_OGLObjectTransformState.aLocal_sun_dir[1];
        r[2] = (d * n[2] + d * n[2]) - g_OGLObjectTransformState.aLocal_sun_dir[2];
        float v[3];
        v[0] = g_OGLObjectTransformState.aLocal_view_origin[0] - pos[0];
        v[1] = g_OGLObjectTransformState.aLocal_view_origin[1] - pos[1];
        v[2] = g_OGLObjectTransformState.aLocal_view_origin[2] - pos[2];
        float len2 = v[2] * v[2] + v[1] * v[1] + v[0] * v[0];
        float xhalf = len2 * 0.5f;
        uint bits = 0x5f3759dfu - (*(uint*)&len2 >> 1);
        float inv = *(float*)&bits;
        inv = (1.5f - (xhalf * inv * inv)) * inv;
        if (inv != 0.0f) {
            v[0] *= inv;
            v[1] *= inv;
            v[2] *= inv;
        }
        float spec = v[2] * r[2];
        spec += v[1] * r[1];
        spec += v[0] * r[0];
        int val;
        if (spec < 0.0f) {
            val = 0;
        } else {
            spec *= spec;
            val = QRoundSigned(spec * spec * 255.0f);
            if (val > 255)
                val = 255;
        }
        dst[0] = (uchar)(ambient[0] + val);
        dst[1] = (uchar)(ambient[1] + val);
        dst[2] = (uchar)(ambient[2] + val);
    }
}

// 0x20042c70: ComputeDirectionalVertexColor
void __cdecl ComputeDirectionalVertexColor(void) {
    float amb[3];
    float dir[3];
    amb[0] = g_flSampled_ambient_r;
    amb[1] = g_flSampled_ambient_g;
    amb[2] = g_flSampled_ambient_b;
    dir[0] = g_flSampled_direct_r;
    dir[1] = g_flSampled_direct_g;
    dir[2] = g_flSampled_direct_b;
    float lx, ly, lz;
    if (g_pCurrent_render_entity != 0) {
        lx = g_pCurrent_render_entity->aLocal_shadow_light_dir[0];
        ly = g_pCurrent_render_entity->aLocal_shadow_light_dir[1];
        lz = g_pCurrent_render_entity->aLocal_shadow_light_dir[2];
    } else {
        lx = 1.0f;
        ly = 0.0f;
        lz = 0.0f;
    }
    uint* dst = (uint*)((uchar*)g_pBatch_vertex_buffer + g_batch_color_field_offset);
    uint amb_rgba = g_dwSampled_ambient_rgba;
    for (int i = 0; i < g_render_batch_vertex_count; i++, dst = (uint*)((uchar*)dst + g_batch_vertex_stride)) {
        float* n = g_pBatch_vertex_buffer_base + i * 4;
        float dot = lz * n[2] + ly * n[1] + lx * n[0];
        if (dot < 0.0f) {
            *dst = amb_rgba;
        } else {
            uint r = (uint)QRoundSigned(dot * dir[0] + amb[0]);
            if (r > 0xffu)
                r = 0xffu;
            ((uchar*)dst)[0] = (uchar)r;
            uint g = (uint)QRoundSigned(dot * dir[1] + amb[1]);
            if (g > 0xffu)
                g = 0xffu;
            ((uchar*)dst)[1] = (uchar)g;
            uint b = (uint)QRoundSigned(dot * dir[2] + amb[2]);
            if (b > 0xffu)
                b = 0xffu;
            ((uchar*)dst)[2] = (uchar)b;
            ((uchar*)dst)[3] = 0xff;
        }
    }
}

// 0x20042df0: ComputeDirectionalVertexColorVariant
void __cdecl ComputeDirectionalVertexColorVariant(void) {
    float amb[3];
    float dir[3];
    amb[0] = g_flSampled_ambient_r;
    amb[1] = g_flSampled_ambient_g;
    amb[2] = g_flSampled_ambient_b;
    dir[0] = g_flSampled_direct_r;
    dir[1] = g_flSampled_direct_g;
    dir[2] = g_flSampled_direct_b;
    float lx, ly, lz;
    if (g_pCurrent_render_entity != 0) {
        lx = g_pCurrent_render_entity->aLocal_shadow_light_dir[0];
        ly = g_pCurrent_render_entity->aLocal_shadow_light_dir[1];
        lz = g_pCurrent_render_entity->aLocal_shadow_light_dir[2];
    } else {
        lx = 1.0f;
        ly = 0.0f;
        lz = 0.0f;
    }
    uint* dst = (uint*)((uchar*)g_pBatch_vertex_buffer + g_batch_color_field_offset);
    uint amb_rgba = g_dwSampled_ambient_rgba;
    for (int i = 0; i < g_render_batch_vertex_count; i++, dst = (uint*)((uchar*)dst + g_batch_vertex_stride)) {
        float* n = g_pBatch_vertex_buffer_base + i * 4;
        float dot = lz * n[2] + ly * n[1] + lx * n[0];
        if (dot < 0.0f) {
            *dst = amb_rgba;
        } else {
            uint r = (uint)QRoundSigned(dot * dir[0] + amb[0]);
            if (r > 0xffu)
                r = 0xffu;
            ((uchar*)dst)[0] = (uchar)r;
            uint g = (uint)QRoundSigned(dot * dir[1] + amb[1]);
            if (g > 0xffu)
                g = 0xffu;
            ((uchar*)dst)[1] = (uchar)g;
            uint b = (uint)QRoundSigned(dot * dir[2] + amb[2]);
            if (b > 0xffu)
                b = 0xffu;
            ((uchar*)dst)[2] = (uchar)b;
            ((uchar*)dst)[3] = 0xff;
        }
    }
}

// 0x20042f70: BatchColorFillFromEntityRgba
void __cdecl BatchColorFillFromEntityRgba(void) {
    if (g_pCurrent_render_entity == 0)
        return;
    OGLPackedColor col = g_pCurrent_render_entity->rgba;
    if (g_nScript_color_bgr_swap != 0) {
        col.u32 = (col.u32 & 0xff00ff00u) | ((col.u32 >> 16) & 0xffu) | ((col.u32 & 0xffu) << 16);
    }
    uint* dst = (uint*)((uchar*)g_pBatch_vertex_buffer + g_batch_color_field_offset);
    for (int i = 0; i < g_render_batch_vertex_count; i++, dst = (uint*)((uchar*)dst + g_batch_vertex_stride)) {
        *dst = col.u32;
    }
}

// 0x20042fe0: BatchColorFillFromEntityRgbaZeroFlag
void __cdecl BatchColorFillFromEntityRgbaZeroFlag(void) {
    if (g_pCurrent_render_entity == 0)
        return;
    OGLPackedColor col;
    col.u32 = (g_pCurrent_render_entity->rgba.u32 == 0) ? 1u : 0u;
    if (g_nScript_color_bgr_swap != 0) {
        col.u32 = (col.u32 & 0xff00ff00u) | ((col.u32 >> 16) & 0xffu) | ((col.u32 & 0xffu) << 16);
    }
    uint* dst = (uint*)((uchar*)g_pBatch_vertex_buffer + g_batch_color_field_offset);
    for (int i = 0; i < g_render_batch_vertex_count; i++, dst = (uint*)((uchar*)dst + g_batch_vertex_stride)) {
        *dst = col.u32;
    }
}

// 0x20043050: BatchAlphaFillFromEntityAlpha
void __cdecl BatchAlphaFillFromEntityAlpha(void) {
    if (g_pCurrent_render_entity == 0)
        return;
    uchar a = g_pCurrent_render_entity->rgba.b[3];
    uchar* dst = (uchar*)g_pBatch_vertex_buffer + g_batch_color_field_offset + 3;
    for (int i = 0; i < g_render_batch_vertex_count; i++) {
        *dst = a;
        dst += g_batch_vertex_stride;
    }
}

// 0x20043090: BatchAlphaFillFromEntityOneMinusAlpha
void __cdecl BatchAlphaFillFromEntityOneMinusAlpha(void) {
    if (g_pCurrent_render_entity == 0)
        return;
    uchar a = (uchar)(255 - g_pCurrent_render_entity->rgba.b[3]);
    uchar* dst = (uchar*)g_pBatch_vertex_buffer + g_batch_color_field_offset + 3;
    for (int i = 0; i < g_render_batch_vertex_count; i++) {
        *dst = a;
        dst += g_batch_vertex_stride;
    }
}

// 0x200430e0: GenerateVertDecayAlpha
void __cdecl GenerateVertDecayAlpha(uchar top_alpha, uchar bottom_alpha, short height) {
    float max_z = -99999.0f;
    float* pos = (float*)g_pBatch_vertex_buffer;
    for (int i = 0; i < g_render_batch_vertex_count;
         i++, pos = (float*)((uchar*)pos + g_batch_vertex_stride)) {
        float z = pos[2];
        if (z > max_z)
            max_z = z;
    }
    float ftop = (float)top_alpha;
    float fbot = (float)bottom_alpha;
    float fheight = (float)height;
    int j = 0;
    uchar* dst = (uchar*)g_pBatch_vertex_buffer + g_batch_color_field_offset + 3;
    pos = (float*)g_pBatch_vertex_buffer;
    for (; j < g_render_batch_vertex_count;
         j++, dst += g_batch_vertex_stride, pos = (float*)((uchar*)pos + g_batch_vertex_stride)) {
        float z = pos[2];
        float t = 1.0f - (max_z - z) / fheight;
        if (t < 0.0f)
            t = 0.0f;
        else if (t >= 1.0f)
            t = 1.0f;
        *dst = (uchar)(int)((ftop - fbot) * t + fbot);
    }
}

// 0x200431e0: ApplyRgbGenWaveformToBatchColors
void __cdecl ApplyRgbGenWaveformToBatchColors(OGLEffectorWaveform* pWaveform) {
    float v = EvaluateEffectorWaveformAtGlobalTime(pWaveform) * g_pRenderer->flColor_scale;
    if (v < 0.0f)
        v = 0.0f;
    else if (v > 1.0f)
        v = 1.0f;
    uchar c = (uchar)(int)(v * 255.0f);
    OGLPackedColor col;
    col.b[2] = c;
    col.b[0] = c;
    col.b[1] = c;
    col.b[3] = 0xff;
    uint* dst = (uint*)((uchar*)g_pBatch_vertex_buffer + g_batch_color_field_offset);
    for (int i = 0; i < g_render_batch_vertex_count; i++) {
        *dst = col.u32;
        dst = (uint*)((uchar*)dst + g_batch_vertex_stride);
    }
}

// 0x20043280: ApplyAlphaGenWaveformToBatchColors
// Preserves original engine bug: computes dst = base + color_offset + 3, then writes dst[3].
void __cdecl ApplyAlphaGenWaveformToBatchColors(OGLEffectorWaveform* pWaveform) {
    int a = (int)(EvaluateEffectorWaveformAtGlobalTime(pWaveform) * 255.0f);
    if (a > 255)
        a = 255;
    else if (a < 0)
        a = 0;
    uchar* dst = (uchar*)g_pBatch_vertex_buffer + g_batch_color_field_offset + 3;
    for (int i = 0; i < g_render_batch_vertex_count; i++) {
        dst[3] = (uchar)a;
        dst += g_batch_vertex_stride;
    }
}

// 0x20043800: ApplyVertexWaveDeformPosition
void __cdecl ApplyVertexWaveDeformPosition(OGLVertexWaveDeform* deform) {
    float* norm = g_pBatch_vertex_buffer_base;
    float* pos = (float*)g_pBatch_vertex_buffer;
    float scale = EvaluateEffectorWaveformAtGlobalTime(&deform->wave);
    if ((g_pCurrent_batch_effector->flags & EF_NO_DEFORM_EDGES) == 0) {
        for (int i = 0; i < g_render_batch_vertex_count; i++, pos = (float*)((uchar*)pos + g_batch_vertex_stride), norm += 4) {
            pos[0] += scale * norm[0];
            pos[1] += scale * norm[1];
            pos[2] += scale * norm[2];
        }
    } else {
        for (int i = 0; i < g_render_batch_vertex_count; i++, pos = (float*)((uchar*)pos + g_batch_vertex_stride), norm += 4) {
            if (*(int*)&norm[3] == 0) {
                pos[0] += scale * norm[0];
                pos[1] += scale * norm[1];
                pos[2] += scale * norm[2];
            }
        }
    }
}

// 0x200438d0: DeformVerticesAlongNormalsWaveWithTexcoords
void __cdecl DeformVerticesAlongNormalsWaveWithTexcoords(OGLVertexWaveDeform* deform) {
    float* norm = g_pBatch_vertex_buffer_base;
    float* pos = (float*)g_pBatch_vertex_buffer;
    if ((g_pCurrent_batch_effector->flags & EF_NO_DEFORM_EDGES) == 0) {
        for (int i = 0; i < g_render_batch_vertex_count;
             i++, pos = (float*)((uchar*)pos + g_batch_vertex_stride), norm += 4) {
            float arg = (g_batch_separate_uv_array[i * 2 + 1] + g_batch_separate_uv_array[i * 2] +
                         pos[2] + pos[1] + pos[0]) * deform->spatial_scale +
                        g_flRender_frame_delta * deform->wave.frequency + deform->wave.phase;
            int idx = QRound(arg * 1024.0f) & 0x3ff;
            float s = (float)(g_cvar_r_WaveScale_value * g_aWave_sin_table[idx]) *
                      deform->wave.amplitude + deform->wave.base;
            float delta[3];
            delta[0] = s * norm[0];
            delta[1] = s * norm[1];
            delta[2] = s * norm[2];
            pos[0] += delta[0];
            pos[1] += delta[1];
            pos[2] += delta[2];
        }
    } else {
        for (int i = 0; i < g_render_batch_vertex_count;
             i++, pos = (float*)((uchar*)pos + g_batch_vertex_stride), norm += 4) {
            if (*(int*)&norm[3] == 0) {
                float arg = (g_batch_separate_uv_array[i * 2 + 1] + g_batch_separate_uv_array[i * 2] +
                             pos[2] + pos[1] + pos[0]) * deform->spatial_scale +
                            g_flRender_frame_delta * deform->wave.frequency + deform->wave.phase;
                int idx = QRound(arg * 1024.0f) & 0x3ff;
                float s = g_aWave_sin_table[idx] * deform->wave.amplitude * g_cvar_r_WaveScale_value +
                          deform->wave.base;
                float delta[3];
                delta[0] = s * norm[0];
                delta[1] = s * norm[1];
                delta[2] = s * norm[2];
                pos[0] += delta[0];
                pos[1] += delta[1];
                pos[2] += delta[2];
            }
        }
    }
}

// 0x20043a70: DeformVerticesFromCenter
void __cdecl DeformVerticesFromCenter(OGLVertexWaveDeform* deform) {
    float center[3];
    center[0] = g_vDeform_center[0];
    center[1] = g_vDeform_center[1];
    center[2] = g_vDeform_center[2];
    float* pos = (float*)g_pBatch_vertex_buffer;
    float amount = EvaluateEffectorWaveformAtInput(
        &deform->wave,
        g_flRender_scene_time - g_pCurrent_render_entity->flStart_time);
    for (int i = 0; i < g_render_batch_vertex_count;
         i++, pos = (float*)((uchar*)pos + g_batch_vertex_stride)) {
        float delta[3];
        delta[0] = pos[0] - center[0];
        delta[1] = pos[1] - center[1];
        delta[2] = pos[2] - center[2];
        // Keep the square and its table-based root in the same stack slot.
        union { float f; uint u; } sq;
        sq.f = delta[2] * delta[2] + delta[1] * delta[1] + delta[0] * delta[0];
        if (!sq.u) {
            sq.f = 0.0f;
        } else {
            sq.u = ((((sq.u + 0xc0800000u) >> 1) + 0x3f800000u) & 0x7f800000u) |
                   g_sqrtMantissa[(sq.u >> 8) & 0xffffu];
        }
        float len = sq.f;
        if (len != 0.0f) {
            float inv = 1.0f / len;
            delta[0] *= inv;
            delta[1] *= inv;
            delta[2] *= inv;
        }
        delta[0] *= amount;
        delta[1] *= amount;
        delta[2] *= amount;
        pos[0] += delta[0];
        pos[1] += delta[1];
        pos[2] += delta[2];
    }
}

// 0x20043bc0: ComputeEnvironmentMapTexcoords
void __cdecl ComputeEnvironmentMapTexcoords(int nTexCoordSet) {
    float* uv = (float*)((uchar*)g_pBatch_vertex_buffer + g_batch_uv_field_offset + nTexCoordSet * 8);
    float* pos = (float*)g_pBatch_vertex_buffer;
    for (int i = 0; i < g_render_batch_vertex_count; i++, pos = (float*)((uchar*)pos + g_batch_vertex_stride), uv = (float*)((uchar*)uv + g_batch_vertex_stride)) {
        float v[3];
        v[0] = g_OGLObjectTransformState.aLocal_view_origin[0] - pos[0];
        v[1] = g_OGLObjectTransformState.aLocal_view_origin[1] - pos[1];
        v[2] = g_OGLObjectTransformState.aLocal_view_origin[2] - pos[2];
        float len2 = v[2] * v[2] + v[1] * v[1] + v[0] * v[0];
        float x2 = len2 * 0.5f;
        uint bits = 0x5f3759dfu - (*(uint*)&len2 >> 1);
        float inv = *(float*)&bits;
        inv = inv * (1.5f - (x2 * inv * inv));
        if (inv != 0.0f) {
            v[0] *= inv;
            v[1] *= inv;
            v[2] *= inv;
        }
        float d = v[2] * g_pBatch_vertex_buffer_base[i * 4 + 2] + v[1] * g_pBatch_vertex_buffer_base[i * 4 + 1] + v[0] * g_pBatch_vertex_buffer_base[i * 4 + 0];
        uv[0] = ((d * g_pBatch_vertex_buffer_base[i * 4 + 1] * 2.0f - v[1]) + 1.0f) * 0.5f;
        uv[1] = 0.5f - (d * g_pBatch_vertex_buffer_base[i * 4 + 2] * 2.0f - v[2]) * 0.5f;
    }
}

// 0x20043d00: ComputeSphereMapModelviewTexcoords
void __cdecl ComputeSphereMapModelviewTexcoords(int texcoord_set) {
    float m0 = g_OGLObjectTransformState.aModelview_matrix[0];
    float m1 = g_OGLObjectTransformState.aModelview_matrix[1];
    float m4 = g_OGLObjectTransformState.aModelview_matrix[4];
    float m5 = g_OGLObjectTransformState.aModelview_matrix[5];
    float m8 = g_OGLObjectTransformState.aModelview_matrix[8];
    float m9 = g_OGLObjectTransformState.aModelview_matrix[9];
    float* uv = (float*)((uchar*)g_pBatch_vertex_buffer + g_batch_uv_field_offset + texcoord_set * 8);
    for (int i = 0; i < g_render_batch_vertex_count; i++, uv = (float*)((uchar*)uv + g_batch_vertex_stride)) {
        float* n = g_pBatch_vertex_buffer_base + i * 4;
        float nx = n[0];
        float ny = n[1];
        float nz = n[2];
        uv[0] = (nz * m8 + ny * m4 + nx * m0 + 1.0f) * 0.5f;
        uv[1] = (1.0f - (nz * m9 + ny * m5 + nx * m1)) * 0.5f;
    }
}

// 0x20043de0: ComputeSphereMapEntityAxisTexcoords
void __cdecl ComputeSphereMapEntityAxisTexcoords(int texcoord_set) {
    float a0 = g_pCurrent_render_entity->aRender_axis[0];
    float a1 = g_pCurrent_render_entity->aRender_axis[1];
    float a3 = g_pCurrent_render_entity->aRender_axis[3];
    float a4 = g_pCurrent_render_entity->aRender_axis[4];
    float a6 = g_pCurrent_render_entity->aRender_axis[6];
    float a7 = g_pCurrent_render_entity->aRender_axis[7];
    float* uv = (float*)((uchar*)g_pBatch_vertex_buffer + g_batch_uv_field_offset + texcoord_set * 8);
    for (int i = 0; i < g_render_batch_vertex_count; i++, uv = (float*)((uchar*)uv + g_batch_vertex_stride)) {
        float* n = g_pBatch_vertex_buffer_base + i * 4;
        float nx = n[0];
        float ny = n[1];
        float nz = n[2];
        uv[0] = (nz * a6 + ny * a3 + nx * a0 + 1.0f) * 0.5f;
        uv[1] = (nz * a7 + ny * a4 + nx * a1 + 1.0f) * 0.5f;
    }
}

// 0x20043ec0: ApplyPositionWaveToTexcoords
void __cdecl ApplyPositionWaveToTexcoords(OGLEffectorWaveform* pModifier, int nTexCoordSet) {
    float phase = g_flRender_frame_delta * pModifier->frequency + pModifier->phase;
    float* uv = (float*)((uchar*)g_pBatch_vertex_buffer + g_batch_uv_field_offset + nTexCoordSet * 8);
    float* pos = (float*)g_pBatch_vertex_buffer;
    for (int i = 0; i < g_render_batch_vertex_count; i++, uv = (float*)((uchar*)uv + g_batch_vertex_stride), pos = (float*)((uchar*)pos + g_batch_vertex_stride)) {
        int idx_u = QRound(((pos[2] + pos[0]) * (1.0f / 1024.0f) + phase) * 1024.0f) & 0x3ff;
        uv[0] += g_aWave_sin_table[idx_u] * pModifier->amplitude;
        int idx_v = QRound((pos[1] * (1.0f / 1024.0f) + phase) * 1024.0f) & 0x3ff;
        uv[1] += g_aWave_sin_table[idx_v] * pModifier->amplitude;
    }
}

// 0x20043f90: ScaleVertexTexcoords
void __cdecl ScaleVertexTexcoords(float* scale_uv, int texcoord_set) {
    float* uv = (float*)((uchar*)g_pBatch_vertex_buffer + g_batch_uv_field_offset + texcoord_set * 8);
    for (int i = 0; i < g_render_batch_vertex_count; i++, uv = (float*)((uchar*)uv + g_batch_vertex_stride)) {
        uv[0] *= scale_uv[0];
        uv[1] *= scale_uv[1];
    }
}

// 0x20043fe0: ScrollVertexTexcoords
void __cdecl ScrollVertexTexcoords(float* scroll_uv, int texcoord_set) {
    float s = g_flRender_frame_delta * scroll_uv[0];
    float t = g_flRender_frame_delta * scroll_uv[1];
    s -= ceil(s);
    t -= ceil(t);
    float* uv = (float*)((uchar*)g_pBatch_vertex_buffer + g_batch_uv_field_offset + texcoord_set * 8);
    for (int i = 0; i < g_render_batch_vertex_count; i++, uv = (float*)((uchar*)uv + g_batch_vertex_stride)) {
        uv[0] = s + uv[0];
        uv[1] = t + uv[1];
    }
}

// 0x20044090: OffsetVertexTexcoords
void __cdecl OffsetVertexTexcoords(float* offset, int texcoord_set) {
    float ox = offset[0];
    float oy = offset[1];
    float* uv = (float*)((uchar*)g_pBatch_vertex_buffer + g_batch_uv_field_offset + texcoord_set * 8);
    for (int i = 0; i < g_render_batch_vertex_count; i++, uv = (float*)((uchar*)uv + g_batch_vertex_stride)) {
        uv[0] = ox + uv[0];
        uv[1] = oy + uv[1];
    }
}

// 0x200440f0: RotateVertexTexcoords
void __cdecl RotateVertexTexcoords(float degrees, int texcoord_set) {
    int idx = (int)(-(g_flRender_frame_delta * degrees) * (1024.0 / 360.0));
    float s = g_aWave_sin_table[idx & 0x3ff];
    float c = g_aWave_sin_table[(idx + 0x100) & 0x3ff];
    float hc = c * 0.5f;
    float hs = (float)(s * 0.5f);
    float tx = (0.5f - hc) + hs;
    float ty = (0.5f - hs) - hc;
    float* uv = (float*)((uchar*)g_pBatch_vertex_buffer + g_batch_uv_field_offset + texcoord_set * 8);
    for (int i = 0; i < g_render_batch_vertex_count; i++, uv = (float*)((uchar*)uv + g_batch_vertex_stride)) {
        float u = uv[0];
        float v = uv[1];
        uv[0] = (u * c - v * s) + tx;
        uv[1] = (u * s + v * c) + ty;
    }
}

// 0x200441d0: StretchVertexTexcoords
void __cdecl StretchVertexTexcoords(OGLEffectorWaveform* wave, int texcoord_set) {
    float inv = (float)(1.0 / EvaluateEffectorWaveformAtGlobalTime(wave));
    float* uv = (float*)((uchar*)g_pBatch_vertex_buffer + g_batch_uv_field_offset + texcoord_set * 8);
    for (int i = 0; i < g_render_batch_vertex_count; i++, uv = (float*)((uchar*)uv + g_batch_vertex_stride)) {
        uv[0] = (float)((uv[0] - 0.5) * inv + 0.5);
        uv[1] = (float)((uv[1] - 0.5) * inv + 0.5);
    }
}

// 0x20044250: TransformVertexTexcoords (covers 0x20044250..0x200442b0)
void __cdecl TransformVertexTexcoords(float* matrix, int uv_set) {
    float* uv = (float*)((uchar*)g_pBatch_vertex_buffer + g_batch_uv_field_offset + uv_set * 8);
    for (int i = 0; i < g_render_batch_vertex_count; i++, uv = (float*)((uchar*)uv + g_batch_vertex_stride)) {
        float u = uv[0];
        float v = uv[1];
        uv[0] = v * matrix[3] + u * matrix[0] + matrix[6];
        uv[1] = v * matrix[4] + u * matrix[1] + matrix[7];
    }
}

// 0x200442b0: ApplyTwoPartFogAdditiveRgb
void __cdecl ApplyTwoPartFogAdditiveRgb(void) {
    uchar* dst = (uchar*)g_pBatch_vertex_buffer + g_batch_color_field_offset;
    for (int i = 0; i < g_render_batch_vertex_count; i++, dst += g_batch_vertex_stride) {
        dst[0] = (uchar)(int)(g_pBatch_vertex_fog_factors[i] * g_pCurrent_batch_fog_volume->settings.color[0] * 255.0f);
        dst[1] = (uchar)(int)(g_pBatch_vertex_fog_factors[i] * g_pCurrent_batch_fog_volume->settings.color[1] * 255.0f);
        dst[2] = (uchar)(int)(g_pBatch_vertex_fog_factors[i] * g_pCurrent_batch_fog_volume->settings.color[2] * 255.0f);
        dst[3] = 0xff;
    }
}

// 0x20044350: ApplyTwoPartFogAttenuationRgb
void __cdecl ApplyTwoPartFogAttenuationRgb(void) {
    uchar* dst = (uchar*)g_pBatch_vertex_buffer + g_batch_color_field_offset;
    for (int i = 0; i < g_render_batch_vertex_count; i++, dst += g_batch_vertex_stride) {
        uchar v = (uchar)(int)((1.0f - g_pBatch_vertex_fog_factors[i]) * 255.0f);
        dst[0] = v;
        dst[1] = v;
        dst[2] = v;
        dst[3] = 0xff;
    }
}

// 0x200443b0: ApplySinglePassFogVertexColors
void __cdecl ApplySinglePassFogVertexColors(void) {
    uint color = g_pCurrent_batch_fog_volume->packed_color;
    uchar* dst = (uchar*)g_pBatch_vertex_buffer + g_batch_color_field_offset;
    for (int i = 0; i < g_render_batch_vertex_count; i++, dst += g_batch_vertex_stride) {
        *(uint*)dst = color;
        dst[3] = (uchar)(int)(g_pBatch_vertex_fog_factors[i] * 255.0f);
    }
}

// 0x20044410: ComputeBatchVertexFogFactors
void __cdecl ComputeBatchVertexFogFactors(void) {
    OGLBspFogVolume* fog = g_pCurrent_batch_fog_volume;
    if (fog->settings.wave.kind != OGL_WAVE_INVALID) {
        float w = EvaluateEffectorWaveformAtGlobalTime(&fog->settings.wave);
        if (w < 1.0f)
            w = 1.0f;
        if (fog->settings.axis == 0)
            fog->density_factor = (float)(1.0 / w);
        else
            fog->density_factor = (float)(2.0 / (w * w));
    }
    float d = fog->density_factor;
    float nx = (g_OGLObjectTransformState.aBasis[0] * fog->aPlane_normal[0] +
                g_OGLObjectTransformState.aBasis[1] * fog->aPlane_normal[1] +
                g_OGLObjectTransformState.aBasis[2] * fog->aPlane_normal[2]) * d;
    float ny = (g_OGLObjectTransformState.aBasis[3] * fog->aPlane_normal[0] +
                g_OGLObjectTransformState.aBasis[4] * fog->aPlane_normal[1] +
                g_OGLObjectTransformState.aBasis[5] * fog->aPlane_normal[2]) * d;
    float nz = (g_OGLObjectTransformState.aBasis[6] * fog->aPlane_normal[0] +
                g_OGLObjectTransformState.aBasis[7] * fog->aPlane_normal[1] +
                g_OGLObjectTransformState.aBasis[8] * fog->aPlane_normal[2]) * d;
    float dist = (fog->flPlane_distance -
                  (g_OGLObjectTransformState.aOrigin[0] * fog->aPlane_normal[0] +
                   g_OGLObjectTransformState.aOrigin[1] * fog->aPlane_normal[1] +
                   g_OGLObjectTransformState.aOrigin[2] * fog->aPlane_normal[2])) * d;
    float view_d = (g_OGLObjectTransformState.aLocal_view_origin[2] * nz +
                    g_OGLObjectTransformState.aLocal_view_origin[1] * ny +
                    g_OGLObjectTransformState.aLocal_view_origin[0] * nx) - dist;
    int view_out = (view_d < 0.0f);
    float* pos = (float*)g_pBatch_vertex_buffer;
    for (int i = 0; i < g_render_batch_vertex_count; i++, pos = (float*)((uchar*)pos + g_batch_vertex_stride)) {
        float vd = (nx * pos[0] + ny * pos[1] + nz * pos[2]) - dist;
        if (vd < 0.0f) {
            g_pBatch_vertex_fog_factors[i] = 0.0f;
            continue;
        }
        float dx = g_OGLObjectTransformState.aLocal_view_origin[0] - pos[0];
        float dy = g_OGLObjectTransformState.aLocal_view_origin[1] - pos[1];
        float dz = g_OGLObjectTransformState.aLocal_view_origin[2] - pos[2];
        union { float f; uint u; } sq;
        sq.f = dx * dx + dy * dy + dz * dz;
        float len;
        if (sq.u == 0) {
            len = 0.0f;
        } else {
            sq.u = ((((sq.u + 0xc0800000u) >> 1) + 0x3f800000u) & 0x7f800000u) |
                   g_sqrtMantissa[(sq.u >> 8) & 0xffffu];
            len = sq.f;
        }
        float f;
        if (view_out) {
            float k = vd / (vd - view_d);
            len *= k;
            f = len * (vd * 0.5f);
        } else {
            // VC6 loads the eye distance separately before the x87 add.
            f = (vd + (const volatile float&)view_d) * len * 0.5f;
        }
        if (f > 1.0f)
            f = 1.0f;
        g_pBatch_vertex_fog_factors[i] = f;
    }
}

// 0x20044670: GenerateFogVertexTexcoords
void __cdecl GenerateFogVertexTexcoords(float* output_texcoords, int output_stride) {
    OGLBspFogVolume* fog = g_pCurrent_batch_fog_volume;
    float local[3];
    float fogDistanceVector[3], fogDepthVector[3];
    float fogDistW, fogDepthW;
    float eyeT;
    int eyeOutside;
    local[0] = g_OGLObjectTransformState.aOrigin[0] - g_OGLViewState.aOrigin[0];
    local[1] = g_OGLObjectTransformState.aOrigin[1] - g_OGLViewState.aOrigin[1];
    local[2] = g_OGLObjectTransformState.aOrigin[2] - g_OGLViewState.aOrigin[2];
    fogDistanceVector[0] = -g_OGLObjectTransformState.aModelview_matrix[2];
    fogDistanceVector[1] = -g_OGLObjectTransformState.aModelview_matrix[6];
    fogDistanceVector[2] = -g_OGLObjectTransformState.aModelview_matrix[10];
    fogDistW = local[0] * g_OGLViewState.aForward[0] + local[1] * g_OGLViewState.aForward[1] + local[2] * g_OGLViewState.aForward[2];
    if (fog->settings.wave.kind != OGL_WAVE_INVALID) {
        float w = EvaluateEffectorWaveformAtGlobalTime(&fog->settings.wave);
        if (w < 1.0f)
            w = 1.0f;
        fog->density_factor = (float)(1.0 / (w * 8.0));
    }
    float d = fog->density_factor;
    fogDistanceVector[0] *= d;
    fogDistanceVector[1] *= d;
    fogDistanceVector[2] *= d;
    fogDistW *= d;
    if (fog->settings.axis != 0) {
        fogDepthVector[0] = g_OGLObjectTransformState.aBasis[0] * fog->aPlane_normal[0] + g_OGLObjectTransformState.aBasis[1] * fog->aPlane_normal[1] + g_OGLObjectTransformState.aBasis[2] * fog->aPlane_normal[2];
        fogDepthVector[1] = g_OGLObjectTransformState.aBasis[3] * fog->aPlane_normal[0] + g_OGLObjectTransformState.aBasis[4] * fog->aPlane_normal[1] + g_OGLObjectTransformState.aBasis[5] * fog->aPlane_normal[2];
        fogDepthVector[2] = g_OGLObjectTransformState.aBasis[6] * fog->aPlane_normal[0] + g_OGLObjectTransformState.aBasis[7] * fog->aPlane_normal[1] + g_OGLObjectTransformState.aBasis[8] * fog->aPlane_normal[2];
        fogDepthW = (g_OGLObjectTransformState.aOrigin[0] * fog->aPlane_normal[0] + g_OGLObjectTransformState.aOrigin[1] * fog->aPlane_normal[1] + g_OGLObjectTransformState.aOrigin[2] * fog->aPlane_normal[2]) - fog->flPlane_distance;
        eyeT = g_OGLObjectTransformState.aLocal_view_origin[0] * fogDepthVector[0] + g_OGLObjectTransformState.aLocal_view_origin[1] * fogDepthVector[1] + g_OGLObjectTransformState.aLocal_view_origin[2] * fogDepthVector[2] + fogDepthW;
    } else {
        eyeT = 1.0f;
    }
    if (eyeT < 0.0f)
        eyeOutside = 1;
    else
        eyeOutside = 0;
    fogDistW += 1.0f / 512.0f;
    float* pos = (float*)g_pBatch_vertex_buffer;
    for (int i = 0; i < g_render_batch_vertex_count; i++, pos = (float*)((uchar*)pos + g_batch_vertex_stride), output_texcoords = (float*)((uchar*)output_texcoords + output_stride)) {
        float s = pos[0] * fogDistanceVector[0] + pos[1] * fogDistanceVector[1] + pos[2] * fogDistanceVector[2] + fogDistW;
        float t = pos[0] * fogDepthVector[0] + pos[1] * fogDepthVector[1] + pos[2] * fogDepthVector[2] + fogDepthW;
        if (eyeOutside) {
            if (t < 1.0f) {
                t = 1.0f / 32.0f;
            } else {
                t = 1.0f / 32.0f + 0.96875f * t / (t - eyeT);
            }
        } else {
            if (t < 0.0f) {
                t = 1.0f / 32.0f;
            } else {
                t = 0.96875f;
            }
        }
        output_texcoords[0] = s;
        output_texcoords[1] = t;
    }
}

// 0x20044900: LookupFogFactor
float __cdecl LookupFogFactor(float flDistance, float flDensity) {
    return LookupFogFactorImpl(flDistance, flDensity);
}

// 0x200449a0: AttenuateVertexRgbByFog
void __cdecl AttenuateVertexRgbByFog(void) {
    uchar* dst = (uchar*)g_pBatch_vertex_buffer + g_batch_color_field_offset;
    if (g_cvar_r_FogNoTess_value == 0) {
        for (int i = 0; i < g_render_batch_vertex_count; i++, dst += g_batch_vertex_stride) {
            float k = 1.0f - g_pBatch_vertex_fog_factors[i];
            dst[0] = (uchar)QRound((float)dst[0] * k);
            dst[1] = (uchar)QRound((float)dst[1] * k);
            dst[2] = (uchar)QRound((float)dst[2] * k);
        }
    } else {
        float st[1024][2];
        GenerateFogVertexTexcoords(&st[0][0], 8);
        for (int i = 0; i < g_render_batch_vertex_count; i++, dst += g_batch_vertex_stride) {
            float k = (float)(1.0 - LookupFogFactorImpl(st[i][0], st[i][1]));
            dst[0] = (uchar)QRound((float)dst[0] * k);
            dst[1] = (uchar)QRound((float)dst[1] * k);
            dst[2] = (uchar)QRound((float)dst[2] * k);
        }
    }
}

// 0x20044bb0: AttenuateVertexAlphaByFog
void __cdecl AttenuateVertexAlphaByFog(void) {
    uchar* dst = (uchar*)g_pBatch_vertex_buffer + g_batch_color_field_offset;
    if (g_cvar_r_FogNoTess_value == 0) {
        for (int i = 0; i < g_render_batch_vertex_count; i++, dst += g_batch_vertex_stride) {
            dst[3] = (uchar)QRound((1.0f - g_pBatch_vertex_fog_factors[i]) * (float)dst[3]);
        }
    } else {
        float st[1024][2];
        GenerateFogVertexTexcoords(&st[0][0], 8);
        for (int i = 0; i < g_render_batch_vertex_count; i++, dst += g_batch_vertex_stride) {
            dst[3] = (uchar)QRound((1.0f - LookupFogFactorImpl(st[i][0], st[i][1])) * (float)dst[3]);
        }
    }
}

// 0x20044d40: AttenuateVertexRgbaByFog
void __cdecl AttenuateVertexRgbaByFog(void) {
    uchar* dst = (uchar*)g_pBatch_vertex_buffer + g_batch_color_field_offset;
    if (g_cvar_r_FogNoTess_value == 0) {
        for (int i = 0; i < g_render_batch_vertex_count; i++, dst += g_batch_vertex_stride) {
            float k = 1.0f - g_pBatch_vertex_fog_factors[i];
            dst[0] = (uchar)QRound((float)dst[0] * k);
            dst[1] = (uchar)QRound((float)dst[1] * k);
            dst[2] = (uchar)QRound((float)dst[2] * k);
            dst[3] = (uchar)QRound((float)dst[3] * k);
        }
    } else {
        float st[1024][2];
        GenerateFogVertexTexcoords(&st[0][0], 8);
        for (int i = 0; i < g_render_batch_vertex_count; i++, dst += g_batch_vertex_stride) {
            float k = 1.0f - LookupFogFactorImpl(st[i][0], st[i][1]);
            dst[0] = (uchar)QRound((float)dst[0] * k);
            dst[1] = (uchar)QRound((float)dst[1] * k);
            dst[2] = (uchar)QRound((float)dst[2] * k);
            dst[3] = (uchar)QRound((float)dst[3] * k);
        }
    }
}

} // extern "C"

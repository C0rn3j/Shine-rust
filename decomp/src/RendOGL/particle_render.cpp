#include "ogl_particle.h"
#include "ogl_renderer.h"
#include "ogl_scene_counters.h"
#include "ogl_fast_math.h"

extern "C" {
extern OGLSceneRenderEntry* g_pCurrent_render_entity;
extern OGLRenderer* g_pRenderer;
extern float g_flRender_scene_time;
extern int g_render_batch_vertex_count, g_render_batch_index_count;
extern int g_render_buffer_vertex_limit, g_render_buffer_triangle_limit;
extern int g_batch_vertex_stride, g_batch_color_field_offset;
extern int g_batch_vertex_format_flags, g_nScript_color_bgr_swap;
extern uint *g_batch_separate_color_array, *g_render_batch_indices;
extern float* g_batch_vertex_write_ptr;
extern OGLEffector* g_pCurrent_batch_effector;
extern int g_nCurrent_batch_fog_volume_index;
void __cdecl BeginEffectorRenderBuffersWithLightmap(OGLEffector*, int);
int g_anParticle_quad_indices[6] = {3, 0, 2, 2, 0, 1};
}

struct ParticleBasis {
    float origin[3], axis[9];
};

static __forceinline void OrientParticleAxis(OGLVec3* dst, OGLVec3* src, ParticleBasis basis) {
    float x = src->flX, y = src->flY, z = src->flZ;
    dst->flX = x*basis.axis[0] + y*basis.axis[1] + z*basis.axis[2];
    dst->flY = x*basis.axis[3] + y*basis.axis[4] + z*basis.axis[5];
    dst->flZ = x*basis.axis[6] + y*basis.axis[7] + z*basis.axis[8];
}

static __forceinline void ScaleCorner(OGLVec3& out, OGLVec3& corner, float size) {
    OGLVec3 scaled(corner.flX * size, corner.flY * size, corner.flZ * size);
    out.flX = scaled.flX;
    out.flY = scaled.flY;
    out.flZ = scaled.flZ;
}

static __forceinline void EmitCorner(float*& vertex, uint*& color, int color_stride,
                                    const OGLVec3& corner, const OGLVec3& pos,
                                    uint rgba, float u, float v) {
    vertex[0] = corner.flX + pos.flX;
    vertex[1] = corner.flY + pos.flY;
    vertex[2] = corner.flZ + pos.flZ;
    *color = rgba;
    vertex[4] = u;
    vertex[5] = v;
    vertex = (float*)((uchar*)vertex + g_batch_vertex_stride);
    color = (uint*)((uchar*)color + color_stride);
}

// Slot +4, RenderParticleSpray. The color cursor survives batch restarts.
void OGLParticleSpray::Slot04() {
    ++g_particle_counters.sprays_rendered;
    int mode = data.primary.mode;
    if (mode == 0 || mode == 1) {
        g_pRenderer->RenderParticlePointsOrLines(&data, active);
        return;
    }
    if (mode != 3 && mode != 2 && mode != 4) return;
    OGLParticleSprayData* spray = &data;
    int old_vertices = g_render_batch_vertex_count;
    int old_indices = g_render_batch_index_count;
    // Initialized only on the nonempty path, even for negative durations.
    int particles;
    if (spray && spray->head) {
        OGLParticle* p = spray->head;
        particles = 0;
        OGLVec3 right = *(OGLVec3*)g_OGLViewState.right;
        OGLVec3 up = *(OGLVec3*)g_OGLViewState.up;
        if (g_OGLViewState.flags & 2) {
            OGLVec3 flipped;
            flipped.SetThreeWordComponents(-up.flX, -up.flY, -up.flZ);
            up.CopyThreeWordsProcedural(flipped);
        }
        OrientParticleAxis(&right, &right, *(ParticleBasis*)&g_OGLObjectTransformState);
        OrientParticleAxis(&up, &up, *(ParticleBasis*)&g_OGLObjectTransformState);
        OGLVec3 a(right.flX + up.flX, right.flY + up.flY, right.flZ + up.flZ);
        OGLVec3 b(-right.flX + up.flX, -right.flY + up.flY, -right.flZ + up.flZ);
        OGLVec3 c(-right.flX - up.flX, -right.flY - up.flY, -right.flZ - up.flZ);
        OGLVec3 d(right.flX - up.flX, right.flY - up.flY, right.flZ - up.flZ);
        OGLVec3 first, second, third, fourth;
        float last_size = -9999.0f;
        int vertices = g_render_batch_vertex_count;
        float* vertex = g_batch_vertex_write_ptr;
        uint* color = (g_batch_vertex_format_flags & 2)
            ? (uint*)((uchar*)vertex + g_batch_color_field_offset)
            : g_batch_separate_color_array + vertices;
        for (; p; p = p->next, ++particles) {
            ++g_particle_counters.particles;
            float size = p->size * .5f;
            int limit, stack;
            float spacing;
            if (p->pool_index) {
                limit = spray->secondary.segment_max;
                mode = spray->secondary.mode;
                spacing = spray->secondary.segment_offset;
                stack = spray->secondary.stack_size;
            } else {
                limit = spray->primary.segment_max;
                mode = spray->primary.mode;
                spacing = spray->primary.segment_offset;
                stack = spray->primary.stack_size;
            }
            if (size != last_size) {
                ScaleCorner(first, a, size);
                ScaleCorner(second, b, size);
                ScaleCorner(third, c, size);
                ScaleCorner(fourth, d, size);
                last_size = size;
            }
            OGLVec3 pos, step;
            int count = 1;
            if (mode == 3) {
                pos = *(OGLVec3*)p->position;
            } else {
                pos = ((OGLVec3*)p->origin)[stack];
                OGLVec3 diff(p->position[0] - pos.flX, p->position[1] - pos.flY, p->position[2] - pos.flZ);
                step = diff;
                float length2 = diff.flZ*diff.flZ + diff.flY*diff.flY + diff.flX*diff.flX;
                if (length2 != 0) {
                    float segments = FastSqrt(length2) / (spacing * p->size);
                    if (segments > 1) {
                        float scale = 1.0f / segments;
                        step.flX = diff.flX * scale;
                        step.flY = diff.flY * scale;
                        step.flZ = diff.flZ * scale;
                        count = (int)(float)(int)(segments + 0.5);
                        if (count > limit) count = limit;
                    }
                }
            }
            OGLPackedColor rgba;
            if ((g_batch_vertex_format_flags & 2) && g_nScript_color_bgr_swap) {
                rgba.b[2] = QRound(p->color[0] * 255);
                rgba.b[1] = QRound(p->color[1] * 255);
                rgba.b[0] = QRound(p->color[2] * 255);
            } else {
                rgba.b[0] = QRound(p->color[0] * 255);
                rgba.b[1] = QRound(p->color[1] * 255);
                rgba.b[2] = QRound(p->color[2] * 255);
            }
            rgba.b[3] = QRound(p->color[3] * 255);
            for (; count > 0; --count) {
                if (vertices + 4 >= g_render_buffer_vertex_limit ||
                    g_render_batch_index_count + 6 >= g_render_buffer_triangle_limit * 3) {
                    g_render_batch_vertex_count = vertices;
                    g_pRenderer->EndEffectorRenderBuffers();
                    BeginEffectorRenderBuffersWithLightmap(g_pCurrent_batch_effector,
                                                           g_nCurrent_batch_fog_volume_index);
                    vertices = 0;
                    vertex = g_batch_vertex_write_ptr;
                }
                for (int* i = g_anParticle_quad_indices; i < g_anParticle_quad_indices + 6; ++i)
                    g_render_batch_indices[g_render_batch_index_count++] = vertices + *i;
#define EMIT_PARTICLE_QUAD(stride) \
                EmitCorner(vertex, color, stride, first, pos, rgba.u32, 0, 0); \
                EmitCorner(vertex, color, stride, second, pos, rgba.u32, 1, 0); \
                EmitCorner(vertex, color, stride, third, pos, rgba.u32, 1, 1); \
                EmitCorner(vertex, color, stride, fourth, pos, rgba.u32, 0, 1)
                if (g_batch_vertex_format_flags & 2) {
                    EMIT_PARTICLE_QUAD(g_batch_vertex_stride);
                } else {
                    EMIT_PARTICLE_QUAD(sizeof(uint));
                }
#undef EMIT_PARTICLE_QUAD
                vertices += 4;
                pos.flX += step.flX;
                pos.flY += step.flY;
                pos.flZ += step.flZ;
            }
        }
        g_batch_vertex_write_ptr = vertex;
        g_render_batch_vertex_count = vertices;
    }
    if (spray->duration != 0) {
        if (spray->duration < 0) {
            if (!particles) g_pCurrent_render_entity->entity_kind = 1;
            return;
        }
        if (g_flRender_scene_time - g_pCurrent_render_entity->flStart_time >= spray->duration) {
            g_pCurrent_render_entity->entity_kind = 1;
            return;
        }
    }
    g_particle_counters.vertices += g_render_batch_vertex_count - old_vertices;
    g_particle_counters.indices += g_render_batch_index_count - old_indices;
}

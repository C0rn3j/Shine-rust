#include "ogl_calls.h"
#include "ogl_texture.h"
#include "ogl_cvars.h"
#include "ogl_shader_eval.h"

struct OGLMeshDebug {
    uchar pad_00[0x0c];
    int vertex_stride;
    uchar pad_10[0x08];
    uchar* vertices;
    uchar pad_1c[0x04];
    uint* indices;
    int index_count;
    int vertex_count;
    uchar pad_2c[0xa8];
    float* normals;
    uchar pad_d8[0x43034];
    short* strips;
};

extern "C" {
extern void* g_pBatch_vertex_buffer;
extern int g_batch_vertex_stride;
extern int g_batch_color_field_offset;
extern int g_batch_uv_field_offset;
extern int g_render_batch_vertex_count;
extern int g_render_batch_index_count;
extern uint* g_render_batch_indices;
extern short* DAT_20542594;
extern int g_bStage_vertex_alpha_zero;
extern int g_bBatch_single_pass_arrays_bound;
extern OGLEffector* g_pCurrent_batch_effector;
extern OGLBspFogVolume* g_pCurrent_batch_fog_volume;
void __cdecl GenerateFogVertexTexcoords(float*, int);
}

static __forceinline void BindTexture2DInline(OGLRenderer* self, uint handle) {
    if (self->bound_texture[self->active_texture_unit] != handle) {
        self->bound_texture[self->active_texture_unit] = handle;
        glBindTexture(0xde1, handle);
    }
}

static __forceinline void SelectTextureUnitInline(OGLRenderer* self, int unit) {
    if (g_pfnActive_LogGlActiveTextureARB && self->active_texture_unit != unit) {
        self->active_texture_unit = unit;
        glActiveTextureARB(0x84c0 + unit);
        glClientActiveTextureARB(0x84c0 + unit);
    }
}

void __stdcall EffectorDrawCb_20072ba0(int index) {
    uchar* v = (uchar*)g_pBatch_vertex_buffer + g_batch_vertex_stride * index;
    glColor4ubv(v + g_batch_color_field_offset);
    float* uv = (float*)(v + g_batch_uv_field_offset);
    if (g_pActive_renderer->active_texture_unit) {
        glMultiTexCoord2fARB(0, uv[0], uv[1]);
        glMultiTexCoord2fARB(1, uv[2], uv[3]);
        glVertex3fv((float*)v);
    } else {
        glTexCoord2fv(uv);
        glVertex3fv((float*)v);
    }
}

void __cdecl EmitTriangleIndicesAsStrips(int count, const uint* indices,
                                         void (__stdcall *emit_index)(uint)) {
    glBegin(5);
    emit_index(indices[0]);
    emit_index(indices[1]);
    emit_index(indices[2]);
    int odd = 0;
    int tris = (count - 1) / 3;
    while (tris) {
        uint a = indices[0], c = indices[2];
        if (!odd) {
            if (indices[3] == c && indices[4] == indices[1]) {
                emit_index(indices[5]);
                odd = 1;
            } else {
                glEnd();
                glBegin(5);
                emit_index(indices[3]);
                emit_index(indices[4]);
                emit_index(indices[5]);
            }
        } else {
            if (indices[4] != c || indices[3] != a) {
                glEnd();
                glBegin(5);
                emit_index(indices[3]);
                emit_index(indices[4]);
            }
            emit_index(indices[5]);
            odd = 0;
        }
        indices += 3;
        --tris;
    }
    glEnd();
}

static __forceinline void DrawBatchPrimitivesReturn(int count, const uint* indices) {
    switch (g_cvar_gl_Primitives.integer_value) {
    case 0:
        if (!g_pfnActive_LogGlLockArraysEXT) goto strips;
    case 2:
        glDrawElements(4, count, 0x1405, indices);
        break;
    case 1:
    strips:
        EmitTriangleIndicesAsStrips(count, indices,
            (void (__stdcall *)(uint))g_pfnActive_LogGlArrayElement);
        break;
    case 3:
        EmitTriangleIndicesAsStrips(count, indices,
            (void (__stdcall *)(uint))EffectorDrawCb_20072ba0);
        break;
    }
}

static __forceinline void DrawBatchPrimitivesSplit(int count, const uint* indices) {
    switch (g_cvar_gl_Primitives.integer_value) {
    case 0:
        if (g_pfnActive_LogGlLockArraysEXT) {
            glDrawElements(4, count, 0x1405, indices);
            break;
        }
        EmitTriangleIndicesAsStrips(count, indices,
            (void (__stdcall *)(uint))g_pfnActive_LogGlArrayElement);
        break;
    case 1:
        EmitTriangleIndicesAsStrips(count, indices,
            (void (__stdcall *)(uint))g_pfnActive_LogGlArrayElement);
        break;
    case 2:
        glDrawElements(4, count, 0x1405, indices);
        break;
    case 3:
        EmitTriangleIndicesAsStrips(count, indices,
            (void (__stdcall *)(uint))EffectorDrawCb_20072ba0);
        break;
    }
}

static __forceinline void DrawStripIndexList() {
    short* p = DAT_20542594;
    while (int count = *p++) {
        if (count < 0) {
            count = -count;
            glDrawElements(6, count, 0x1403, p);
        } else {
            glDrawElements(5, count, 0x1403, p);
        }
        p += count;
    }
}

void OGLRenderer::DrawMeshUntexturedWhite(void* ptr) {
    OGLMeshDebug* mesh = (OGLMeshDebug*)ptr;
    BindTexture2DInline(this, g_pActive_renderer->white_texture->texture_handle);
    glColor3f(1.0f, 1.0f, 1.0f);
    OpenGLApplyPackedRenderState(0x11000);
    glDisableClientState(0x8076);
    glDisableClientState(0x8078);
    glVertexPointer(3, 0x1406, mesh->vertex_stride, mesh->vertices);
    if (g_pfnActive_LogGlLockArraysEXT)
        glLockArraysEXT(0, mesh->vertex_count);
    short* p = mesh->strips;
    if (p) {
        while (int count = *p++) {
            if (count < 0) {
                count = -count;
                glDrawElements(6, count, 0x1403, p);
            } else {
                glDrawElements(5, count, 0x1403, p);
            }
            p += count;
        }
    } else {
        DrawBatchPrimitivesSplit(mesh->index_count, mesh->indices);
    }
    if (g_pfnActive_LogGlUnlockArraysEXT)
        glUnlockArraysEXT();
}

extern "C" void __cdecl DrawEffectorLayerIndexedStrips(OGLEffectorLayer* layer) {
    if (layer->is_temp_copy && g_bStage_vertex_alpha_zero) return;
    if (!g_bBatch_single_pass_arrays_bound)
        glColorPointer(4, 0x1401, g_batch_vertex_stride,
                       (uchar*)g_pBatch_vertex_buffer + g_batch_color_field_offset);
    if (layer->texture_layers.count == 2) {
        g_pActive_renderer->DrawEffectorStripsDualTexture(layer);
        return;
    }
    if (!g_bBatch_single_pass_arrays_bound)
        glTexCoordPointer(2, 0x1406, g_batch_vertex_stride,
                          (uchar*)g_pBatch_vertex_buffer + g_batch_uv_field_offset);
    if (!layer->texture_layers[0]->BindTextureLayerAndApplyTexgen(0, -1)) return;
    g_pActive_renderer->OpenGLApplyPackedRenderState(layer->state_flags);
    DrawStripIndexList();
}

extern "C" void __cdecl DrawEffectorLayerIndexedTriangles(OGLEffectorLayer* layer) {
    if (layer->is_temp_copy && g_bStage_vertex_alpha_zero) return;
    if (layer->texture_layers[0]->texgen[2]) return;
    glColorPointer(4, 0x1401, g_batch_vertex_stride,
                   (uchar*)g_pBatch_vertex_buffer + g_batch_color_field_offset);
    glTexCoordPointer(2, 0x1406, g_batch_vertex_stride,
                      (uchar*)g_pBatch_vertex_buffer + g_batch_uv_field_offset);
    if (!layer->texture_layers[0]->BindTextureLayerAndApplyTexgen(0, -1)) return;
    g_pActive_renderer->OpenGLApplyPackedRenderState(layer->alt_state_flags);
    DrawBatchPrimitivesReturn(g_render_batch_index_count, g_render_batch_indices);
    layer->texture_layers[0]->DisableTextureLayerTexgen(-1);
}

extern "C" void __cdecl EffectorDrawCb_20072800(OGLEffectorLayer* layer) {
    if (layer->is_temp_copy && g_bStage_vertex_alpha_zero) return;
    OGLRenderer* renderer = g_pActive_renderer;
    if (!g_bBatch_single_pass_arrays_bound)
        glColorPointer(4, 0x1401, g_batch_vertex_stride,
                       (uchar*)g_pBatch_vertex_buffer + g_batch_color_field_offset);
    if (layer->texture_layers.count == 3) {
        renderer->OpenGLRenderBumpMappedSurface(layer);
        return;
    }
    if (layer->texture_layers.count == 2) {
        renderer->DrawEffectorTrianglesDualTexture(layer);
        return;
    }
    if (!g_bBatch_single_pass_arrays_bound)
        glTexCoordPointer(2, 0x1406, g_batch_vertex_stride,
                          (uchar*)g_pBatch_vertex_buffer + g_batch_uv_field_offset);
    if (layer->texture_layers[0]->BindTextureLayerAndApplyTexgen(0, -1)) {
        renderer->OpenGLApplyPackedRenderState(layer->state_flags);
        DrawBatchPrimitivesSplit(g_render_batch_index_count, g_render_batch_indices);
        layer->texture_layers[0]->DisableTextureLayerTexgen(-1);
    }
}

void OGLRenderer::DrawEffectorStripsDualTexture(OGLEffectorLayer* layer) {
    OpenGLApplyPackedRenderState(0x100);
    if (feature_flags & 1) {
        SelectTextureUnitInline(this, 1);
        glEnable(0xde1);
    }
    layer->texture_layers[1]->BindTextureLayerAndApplyTexgen(0, 0);
    glTexCoordPointer(2, 0x1406, g_batch_vertex_stride,
                      (uchar*)g_pBatch_vertex_buffer + g_batch_uv_field_offset + 8);
    glEnableClientState(0x8078);
    layer->texture_layers[0]->BindTextureLayerAndApplyTexgen(0, 1);
    glTexCoordPointer(2, 0x1406, g_batch_vertex_stride,
                      (uchar*)g_pBatch_vertex_buffer + g_batch_uv_field_offset);
    glEnableClientState(0x8078);
    DrawStripIndexList();
    if (feature_flags & 1) {
        SelectTextureUnitInline(this, 1);
        glDisable(0xde1);
        glDisableClientState(0x8078);
        SelectTextureUnitInline(this, 0);
    }
}

void OGLRenderer::DrawEffectorTrianglesDualTexture(OGLEffectorLayer* layer) {
    OpenGLApplyPackedRenderState(layer->state_flags);
    layer->texture_layers[1]->BindTextureLayerAndApplyTexgen(0, -1);
    glEnableClientState(0x8078);
    glTexCoordPointer(2, 0x1406, g_batch_vertex_stride,
                      (uchar*)g_pBatch_vertex_buffer + g_batch_uv_field_offset + 8);
    if (feature_flags & 1) {
        SelectTextureUnitInline(this, 1);
        glEnable(0xde1);
    }
    glEnableClientState(0x8078);
    glTexCoordPointer(2, 0x1406, g_batch_vertex_stride,
                      (uchar*)g_pBatch_vertex_buffer + g_batch_uv_field_offset);
    layer->texture_layers[0]->BindTextureLayerAndApplyTexgen(0, -1);
    DrawBatchPrimitivesReturn(g_render_batch_index_count, g_render_batch_indices);
    layer->texture_layers[0]->DisableTextureLayerTexgen(-1);
    if (feature_flags & 1) {
        SelectTextureUnitInline(this, 1);
        glDisable(0xde1);
        glDisableClientState(0x8078);
        SelectOpenGLTextureUnitCached(0);
    }
    layer->texture_layers[1]->DisableTextureLayerTexgen(-1);
}

void OGLRenderer::DrawEffectorFogPass() {
    glEnableClientState(0x8076);
    glColorPointer(4, 0x1401, g_batch_vertex_stride,
                   (uchar*)g_pBatch_vertex_buffer + g_batch_color_field_offset);
    glEnableClientState(0x8078);
    glTexCoordPointer(2, 0x1406, g_batch_vertex_stride,
                      (uchar*)g_pBatch_vertex_buffer + g_batch_uv_field_offset);
    uint color = g_pCurrent_batch_fog_volume->packed_color;
    uint* dst = (uint*)((uchar*)g_pBatch_vertex_buffer + g_batch_color_field_offset);
    for (int i = 0; i < g_render_batch_vertex_count; ++i, dst = (uint*)((uchar*)dst + g_batch_vertex_stride))
        *dst = color;
    GenerateFogVertexTexcoords((float*)((uchar*)g_pBatch_vertex_buffer + g_batch_uv_field_offset),
                               g_batch_vertex_stride);
    BindTexture2DInline(this, fog_texture->texture_handle);
    if (g_pCurrent_batch_effector->render_flags & 0x10)
        OpenGLApplyPackedRenderState(0x65);
    else
        OpenGLApplyPackedRenderState(0x100065);
    DrawBatchPrimitivesReturn(g_render_batch_index_count, g_render_batch_indices);
}

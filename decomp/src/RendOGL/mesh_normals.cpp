#include "ogl_calls.h"
#include "ogl_cvars.h"
#include "ogl_texture.h"

struct OGLNormalMesh {
    uchar pad_00[0x0c];
    int vertex_stride;      // +0x0c
    uchar pad_10[0x08];
    uchar* vertices;        // +0x18
    uchar pad_1c[0x0c];
    int vertex_count;       // +0x28
    uchar pad_2c[0xa8];
    float* normals;         // +0xd4
};

struct OGLNormalLineRenderer : OGLRenderer {
    void DrawMeshNormalLines(OGLNormalMesh* mesh);
};

static __forceinline void BindTexture2DInline(OGLRenderer* self, uint handle) {
    if (self->bound_texture[self->active_texture_unit] != handle) {
        self->bound_texture[self->active_texture_unit] = handle;
        glBindTexture(0xde1, handle);
    }
}

// 0x20072510: OGLRenderer::DrawMeshNormalLines
void OGLNormalLineRenderer::DrawMeshNormalLines(OGLNormalMesh* mesh) {
    BindTexture2DInline(this, white_texture->texture_handle);
    glColor3f(1.0f, 1.0f, 1.0f);
    OpenGLApplyPackedRenderState(0x11000);
    glBegin(1);
    float scale = g_cvar_r_NormalsLength.numeric_value;
    uchar* v = mesh->vertices;
    for (int i = 0; i < mesh->vertex_count; ++i, v += mesh->vertex_stride) {
        glVertex3fv((float*)v);
        float end[3];
        end[0] = ((float*)v)[0] + mesh->normals[i * 4] * (double)scale;
        end[1] = ((float*)v)[1] + mesh->normals[i * 4 + 1] * (double)scale;
        end[2] = ((float*)v)[2] + mesh->normals[i * 4 + 2] * (double)scale;
        glVertex3fv(end);
    }
    glEnd();
}

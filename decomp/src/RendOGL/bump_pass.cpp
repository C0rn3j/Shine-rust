#include "ogl_calls.h"
#include "ogl_texture.h"

extern "C" {
extern void* g_pBatch_vertex_buffer;
extern int g_batch_uv_field_offset;
extern uint* g_render_batch_indices;
extern int g_render_batch_index_count;
void* g_bump_tangent_vectors[8];  // Four light vectors followed by four half vectors.

static inline void BindBaseCoordinates() {
    glClientActiveTextureARB(0x84c0);
    glTexCoordPointer(2, 0x1406, 0, (uchar*)g_pBatch_vertex_buffer + g_batch_uv_field_offset);
    glEnableClientState(0x8078);
}

void __cdecl OpenGLDrawBumpPassGeometry(OGLEffectorLayer*, int mode, int light) {
    switch (mode) {
    case 0:
        glClientActiveTextureARB(0x84c1);
        glDisableClientState(0x8078);
        BindBaseCoordinates();
        break;
    case 1:
    case 2:
        glClientActiveTextureARB(0x84c1);
        glTexCoordPointer(3, 0x1406, 16, g_bump_tangent_vectors[light]);
        glEnableClientState(0x8078);
        BindBaseCoordinates();
        break;
    case 3:
    case 4:
        glClientActiveTextureARB(0x84c1);
        glTexCoordPointer(3, 0x1406, 16, g_bump_tangent_vectors[light + 4]);
        glEnableClientState(0x8078);
        BindBaseCoordinates();
        break;
    }
    glDrawElements(4, g_render_batch_index_count, 0x1405, g_render_batch_indices);
}
}

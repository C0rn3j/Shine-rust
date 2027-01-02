#include "ogl_calls.h"
#include "ogl_programs.h"

struct OGLTerrainSector {
    uchar before_lists[0x68];
    uint display_list[2];
    int frame_stamp;
    uchar visibility, lod, previous_lod, unused;
    void DeleteTerrainSectorDisplayLists();
};
typedef char CheckTerrainSector[sizeof(OGLTerrainSector) == 120 ? 1 : -1];

void OGLTerrainSector::DeleteTerrainSectorDisplayLists() {
    if (display_list[0]) {
        glDeleteLists(display_list[0], 1);
        display_list[0] = 0;
    }
    if (display_list[1]) {
        glDeleteLists(display_list[1], 1);
        display_list[1] = 0;
    }
}

template<class T>
static inline void ClearProgramRegistry(OGLTArray<T*>& registry) {
    int i = 0;
    if (registry.count > 0) {
        T** data = registry.data;
        do {
            if (data[i]) {
                delete data[i];
                data = registry.data;
            }
        } while (++i < registry.count);
    }
    registry.Free();
}

extern "C" {
int g_nReserved_texture_handle_count;

void __cdecl DeleteReservedTextureHandles() {
    if (g_nReserved_texture_handle_count > 0) {
        for (int i = 0; i < g_nReserved_texture_handle_count; ++i) {
            uint handle = 0x1180 + i;
            glDeleteTextures(1, &handle);
        }
    }
    g_nReserved_texture_handle_count = 0;
}

void __cdecl ClearPixelShaderRegistry() {
    ClearProgramRegistry<OGLPixelShader>(OGLPixelShader::registry);
}

void __cdecl ClearVertexProgramRegistry() {
    ClearProgramRegistry<OGLVertexProgram>(OGLVertexProgram::registry);
}
}

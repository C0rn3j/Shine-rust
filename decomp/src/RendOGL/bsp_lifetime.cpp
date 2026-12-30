#include "ogl_bsp.h"
#include "ogl_scene_object.h"

// Expanding this release separately leaves VC6 enough room to inline the
// light_styles cleanup in the compiler-generated destructor epilogue.
static __forceinline void ReleaseSubmodels(OGLTArray<OGLBspSubmodel>& models) {
    if (models.data) {
        g_ppMemory_allocator->free_allocation(models.data);
        models.data = 0;
    }
    models.count = models.capacity = 0;
}

OGLBspModel::~OGLBspModel() {
    try {
        for (int i = 0; i < surfaces.Count(); ++i) {
            OGLBspSurfaceLightmap* surface = &surfaces[i];
            if (surface->client) {
                delete (OGLSceneObject*)surface->client;
                if (surface->element && !(surface->element->active & 4))
                    delete surface->element;
            } else {
                delete surface->element;
            }
        }
        for (i = 0; i < leaves.Count(); ++i)
            if (leaves[i].elements) delete[] leaves[i].elements;
        for (i = 0; i < texture_infos.Count(); ++i)
            if (texture_infos[i].name) delete[] texture_infos[i].name;
        ReleaseSubmodels(submodels);
        planes.Free();
        leaves.Free();
        nodes.Free();
        texture_infos.Free();
        surfaces.Free();
        leaf_faces.Free();
        leaf_brushes.Free();
        brushes.Free();
        brush_sides.Free();
        fog_volumes.Free();
        light_styles.Free();
        light_style_data.Free();
        areas.Free();
        area_connections.Free();
        light_grid_points.Free();
        if (visibility) g_ppMemory_allocator->free_allocation(visibility);
        if (static_lightmap_rgba) g_ppMemory_allocator->free_allocation(static_lightmap_rgba);
        if (entity_text) g_ppMemory_allocator->free_allocation(entity_text);
        g_pBsp_world = 0;
    } OGL_CATCH("CModelBsp::~CModelBsp()")
}

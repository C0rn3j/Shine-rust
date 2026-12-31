#include "ogl_calls.h"
#include "ogl_view.h"
#include "ogl_lightmap.h"
#include "ogl_shader_eval.h"

struct OGLPortalSurfaceEntry {
    uchar pad_00[0x08];
    OGLEffector* effector;
    void* element;
    uchar pad_10[0x20];
    OGLPortalSurfaceEntry* next;
};

struct OGLPortalGroup {
    uchar pad_00[0x04];
    int count;
    OGLPortalSurfaceEntry* entries[128];
    int entity_index;
};

struct OGLPortalEntity {
    uchar pad_00[0x160];
    float origin[3];
    float basis[9];
};

extern "C" {
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
extern OGLPortalEntity** g_ppScene_entities_204be388;
extern float g_aModelview_matrix_204bdf68[16];
void __cdecl DrawEffectorLayerIndexedTriangles(void*);
void __cdecl BeginEffectorRenderBuffersWithLightmap(OGLEffector*, int);
void __cdecl WriteRendererLogIfEnabled(OGLRenderer*, const char*);
}

struct OGLPortalElemVtbl {
    virtual void Slot0();
    virtual void Draw();
};

struct OGLPortalRenderer : OGLRenderer {
    int BuildPortalViewState(OGLPortalGroup*, int, OGLViewState*, OGLViewState*);
    void SetObjectTransformAndLocalView(float*, float*);
    int RenderPortalViewAndSurfaces(OGLPortalGroup* portal, OGLViewState* saved_view);
};

// 0x20075380: OGLRenderer::RenderPortalViewAndSurfaces
int OGLPortalRenderer::RenderPortalViewAndSurfaces(OGLPortalGroup* portal, OGLViewState* saved_view) {
    try {
        OGLViewState portal_view;
        if (!portal->count || !BuildPortalViewState(portal, portal->entity_index, saved_view, &portal_view)) {
            return 0;
        }
        WriteRendererLogIfEnabled(this, "    ********** Start Render Portal **********\n");
        RenderViewAndCollectVisibleScene(&portal_view);
        WriteRendererLogIfEnabled(this, "    ********** End Render Portal **********\n");
        int ent_idx = portal->entity_index;
        g_OGLViewState = *saved_view;
        if (ent_idx >= 0) {
            OGLPortalEntity* ent = g_ppScene_entities_204be388[portal->entity_index];
            SetObjectTransformAndLocalView(ent->origin, ent->basis);
            BeginViewDepthAndClear(0);
            glLoadMatrixf(g_aModelview_matrix_204bdf68);
        } else {
            BeginViewDepthAndClear(0);
        }
        OGLPortalSurfaceEntry* buckets[8];
        int bucket_count = 0;
        memset(buckets, 0, sizeof(buckets));
        for (int i = 0; i < portal->count; ++i) {
            OGLPortalSurfaceEntry* entry = portal->entries[i];
            for (int b = 0; b < bucket_count; ++b) {
                if (buckets[b]->effector->name == entry->effector->name) break;
            }
            if (b == bucket_count) ++bucket_count;
            entry->next = buckets[b];
            buckets[b] = entry;
        }
        for (i = 0; i < bucket_count; ++i) {
            OGLPortalSurfaceEntry* entry = buckets[i];
            OGLEffector* effect = entry->effector;
            BeginEffectorRenderBuffersWithLightmap(effect, 0);
            void* saved_draw = effect->draw_routine;
            effect->draw_routine = (void*)DrawEffectorLayerIndexedTriangles;
            while (entry) {
                ((OGLPortalElemVtbl*)entry->element)->Draw();
                entry = entry->next;
            }
            EndEffectorRenderBuffers();
            effect->draw_routine = saved_draw;
        }
        --current_portal_view;
        return 1;
    } OGL_CATCH("CRender3DOpenGL::mfRenderWarpZone")
}

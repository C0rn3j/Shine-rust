#include "ogl_runtime.h"

extern "C" {
extern void* g_sCREPolyBlend_vtable;
extern void* g_sCREAnimPolyBlend_vtable;
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
}

struct OGLPolyBlendRE {
    void** vtable;
    int kind;
    int default_1;
    int is_surface;
    uint dlight_mask;
    int dlight_frame;
    float width;
    float height;
    int orient_count;
    void* orient_ptrs[16];
    int rgb_style;
    int alpha_style;
    int sprite_type;
    float rgb_decay_duration;
    float alpha_decay_duration;
    float rgb_decay_start;
    float rgb_decay_end;
    float alpha_decay_start;
    float alpha_decay_end;

    void* operator new(uint size) {
        void* p = g_ppMemory_allocator->allocate(size, "new CREPolyBlend");
        memset(p, 0, size);
        return p;
    }

    OGLPolyBlendRE() {
        is_surface = 0;
        height = 0.0f;
        width = 0.0f;
        rgb_style = 0;
        sprite_type = 0;
        rgb_decay_duration = 0.0f;
        rgb_decay_end = 0.0f;
        rgb_decay_start = 0.0f;
        default_1 = 0;
        vtable = &g_sCREPolyBlend_vtable;
        kind = 5;
    }
};

struct OGLAnimPolyBlendRE {
    void** vtable;
    int kind;
    int default_1;
    int is_surface;
    uint dlight_mask;
    int dlight_frame;
    float width;
    float height;
    int orient_count;
    void* orient_ptrs[16];
    int rgb_style;
    int alpha_style;
    int sprite_type;
    float rgb_decay_duration;
    float alpha_decay_duration;
    float rgb_decay_start;
    float rgb_decay_end;
    float alpha_decay_start;
    float alpha_decay_end;
    int unknown_88;

    void* operator new(uint size) {
        void* p = g_ppMemory_allocator->allocate(size, "new CREAnimPolyBlend");
        memset(p, 0, size);
        return p;
    }

    OGLAnimPolyBlendRE() {
        is_surface = 0;
        height = 0.0f;
        width = 0.0f;
        rgb_style = 0;
        sprite_type = 0;
        rgb_decay_duration = 0.0f;
        default_1 = 0;
        vtable = &g_sCREAnimPolyBlend_vtable;
        kind = 6;
    }
};

// 0x20041510: CloneBlendedPolygonRenderElement
OGLPolyBlendRE* __fastcall CloneBlendedPolygonRenderElement(OGLPolyBlendRE* src) {
    OGLPolyBlendRE* dst = new OGLPolyBlendRE();
    dst->kind = src->kind;
    dst->default_1 = src->default_1;
    dst->is_surface = src->is_surface;
    dst->dlight_mask = src->dlight_mask;
    dst->dlight_frame = src->dlight_frame;
    dst->width = src->width;
    dst->height = src->height;
    dst->orient_count = src->orient_count;
    for (int i = 0; i < 16; ++i)
        dst->orient_ptrs[i] = src->orient_ptrs[i];
    dst->rgb_style = src->rgb_style;
    dst->alpha_style = src->alpha_style;
    dst->sprite_type = src->sprite_type;
    dst->rgb_decay_duration = src->rgb_decay_duration;
    dst->alpha_decay_duration = src->alpha_decay_duration;
    dst->rgb_decay_start = src->rgb_decay_start;
    dst->rgb_decay_end = src->rgb_decay_end;
    dst->alpha_decay_start = src->alpha_decay_start;
    dst->alpha_decay_end = src->alpha_decay_end;
    return dst;
}

// 0x20041930: CloneAnimatedBlendedPolygonRenderElement
OGLAnimPolyBlendRE* __fastcall CloneAnimatedBlendedPolygonRenderElement(OGLAnimPolyBlendRE* src) {
    OGLAnimPolyBlendRE* dst = new OGLAnimPolyBlendRE();
    dst->kind = src->kind;
    dst->default_1 = src->default_1;
    dst->is_surface = src->is_surface;
    dst->dlight_mask = src->dlight_mask;
    dst->dlight_frame = src->dlight_frame;
    dst->width = src->width;
    dst->height = src->height;
    dst->orient_count = src->orient_count;
    for (int i = 0; i < 16; ++i)
        dst->orient_ptrs[i] = src->orient_ptrs[i];
    dst->rgb_style = src->rgb_style;
    dst->alpha_style = src->alpha_style;
    dst->sprite_type = src->sprite_type;
    dst->rgb_decay_duration = src->rgb_decay_duration;
    dst->alpha_decay_duration = src->alpha_decay_duration;
    dst->rgb_decay_start = src->rgb_decay_start;
    dst->rgb_decay_end = src->rgb_decay_end;
    dst->alpha_decay_start = src->alpha_decay_start;
    dst->alpha_decay_end = src->alpha_decay_end;
    dst->unknown_88 = src->unknown_88;
    return dst;
}

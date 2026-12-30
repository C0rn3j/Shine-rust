#include "ogl_proc.h"
#include "ogl_texture.h"

extern "C" {
extern OGLRenderer* g_pRenderer;
OGLTextureProcedure* g_pCurrent_texture_procedure;
OGLTextureLayer* g_pCurrent_texture_layer;

void __cdecl DestroyProcedurePointerArray(OGLTArray<OGLTextureProcedure*>* list) {
    try {
        if (list->count) {
            for (int i = 0; i < list->count; ++i)
                if ((*list)[i]) delete (*list)[i];
            list->Free();
        }
    } OGL_CATCH("CTexProcedure::mfClearProcs")
}

void __cdecl DestroyGlobalProcedureRegistry() {
    try {
        DestroyProcedurePointerArray(&OGLProcedureRegistry::procedures);
    } OGL_CATCH("CTexProcedure::mfClearAll")
}
}

void OGLTextureProcedure::UpdateAndApplyTextureProcedure(double time, OGLTextureLayer* layer,
                                                       int unit) {
    try {
        g_pCurrent_texture_procedure = this;
        g_pCurrent_texture_layer = layer;
        OGLTextureInfo* previous = texture;
        texture = layer->current_texture;
        if (type == TEXPROC_SPARKS) {
            if (time == last_time && previous && previous != texture) goto bind;
            pixel_data = texture->indexed_pixels;
        }
        UpdateTextureProcedureTime(time, texture != previous);
bind:
        if (!direct_bind) UploadOrBind(unit);
        else g_pRenderer->BindTextureHandleCachedVirtual(texture->texture_handle, unit);
    } OGL_CATCH("CTexProcedure::mfSetTexture")
}

void OGLTextureProcedure::UpdateTextureProcedureTime(double time, int changed) {
    try {
        if (time == last_time && !changed) {
            flags &= ~4;
            return;
        }
        if (flags & 1) flags |= 4;
        float delta = (float)(time - last_time);
        if (delta < 0) delta = 0;
        StepTextureProcedureOnSchedule(delta);
        last_time = (float)time;
    } OGL_CATCH("CTexProcedure::mfUpdate")
}

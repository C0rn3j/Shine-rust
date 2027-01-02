#include "ogl_animation.h"
#pragma inline_depth(3)

extern "C" void __fastcall FreeRendererDynamicArray(void*);

inline OGLSmdAction::~OGLSmdAction() {
    parameters.Free();
    for (int i = 0; i < tracks.Count(); ++i)
        if (tracks[i]) tracks[i]->DeleteSmdAnimationBoneTrack(1);
    // The explicit free and both implicit member destructors call 0x20013200.
    FreeRendererDynamicArray(&tracks);
}

OGLSmdAnimationResource::~OGLSmdAnimationResource() {
    for (int i = 0; i < actions.count; ++i)
        delete actions[i];
    actions.Free();
}

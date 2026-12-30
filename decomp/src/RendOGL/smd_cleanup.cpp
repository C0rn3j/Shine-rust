#include "ogl_animation.h"

inline OGLSmdAction::~OGLSmdAction() {
    parameters.Free();
    for (int i = 0; i < tracks.count; ++i)
        if (tracks[i]) tracks[i]->DeleteSmdAnimationBoneTrack(1);
    tracks.Free();
}

OGLSmdAnimationResource::~OGLSmdAnimationResource() {
    for (int i = 0; i < actions.count; ++i)
        if (actions[i]) delete actions[i];
    actions.Free();
}

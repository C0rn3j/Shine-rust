#define SHINEMAP_V51
#include "../ShineMap/sma.h"

TArray<SmaAnimation*> SmaAnimation::registry;

inline SmaAction::~SmaAction() {
    parameters.Free();
    for (int i = 0; i < tracks.count; ++i)
        if (tracks[i]) tracks[i]->DeleteSmdAnimationBoneTrack(1);
    tracks.Free();
}

// @va v51=0x00456970 name=Sma_FreeAnimData
SmaAnimation::~SmaAnimation() {
    for (int i = 0; i < actions.count; ++i)
        if (actions[i]) delete actions[i];
    actions.Free();
}

// @va v51=0x00456a70 name=SmaModel::Sma_DeleteActionList
void* SmaBoneTrack::DeleteSmdAnimationBoneTrack(uchar flags) {
    this->~SmaBoneTrack();
    if (flags & 1) operator delete(this);
    return this;
}

// @va v51=0x00456a90 name=Sma_FreeActionArrays
SmaBoneTrack::~SmaBoneTrack() {
    keys.Free();
}

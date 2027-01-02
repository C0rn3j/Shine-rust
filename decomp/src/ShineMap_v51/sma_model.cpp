#define SHINEMAP_V51
#include "../ShineMap/sma.h"

struct CSmdBaseMD3 {
    virtual ~CSmdBaseMD3() {}
#ifdef SHINEMAP_V51
    virtual void LoadModel(int a, int b, int c, int d);
#else
    virtual void LoadModel(int a, int b);
#endif
    char name[256];
    int type;
    int loaded;
    float bounds_min[3];
    float bounds_max[3];
    int pad_124;

    CSmdBaseMD3(int t) {
        loaded = 0;
        type = t;
    }
};

struct CModelMD3 : CSmdBaseMD3 {
    uchar pad_128[0x200];
    void* field_328;

    CModelMD3();
    virtual ~CModelMD3();
};

typedef char CheckCModelMD3[sizeof(CModelMD3) == 0x32c ? 1 : -1];

// @va v51=0x004503c0..0x004503e1 name=SmdModel_InitDefaults
CModelMD3::CModelMD3() : CSmdBaseMD3(1) {
    field_328 = 0;
}

// @va v51=0x00450420 name=SmdModel_Destroy
CModelMD3::~CModelMD3() {
    if (field_328) {
        FreeCompilerMemory(field_328);
        field_328 = 0;
    }
}

// @va v51=0x00451870 name=SmaModel::Sma_FindBoneIndexByName
CSmdBone* CSmdAnimModel::FindSmdBoneByBaseName(char* base_name) {
    char prefix[64];
    for (int i = 0; i < bones.count; ++i) {
        CSmdBone* bone = bones[i];
        char* text = bone->name;
        for (uint j = 0; j < strlen(text); ++j) {
            prefix[j] = text[j];
            if (prefix[j] == '+' || prefix[j] == '-') break;
        }
        prefix[j] = 0;
        int first = prefix[0];
        prefix[0] = (char)toupper(first);
        if (!CompareStringsIgnoreCase(prefix, base_name)) return bone;
    }
    return 0;
}

// @va v51=0x004537a0..0x0045388e name=SmaModel::Sma_LoadModelAnimation
void CSmdAnimModel::LoadTemporarySmdAnimationResource(char* path) {
    SmaAnimation* item = new SmaAnimation;
    item->owner = this;
    SetDefaultFileExtension(path, ".sma");
    _iobuf* file = fopen(path, "rb");
    if (!file) {
        StripFileExtension(path, path);
        SetDefaultFileExtension(path, ".sms");
        file = fopen(path, "r");
        if (!file) return;
        int size = GetFileLengthPreservePosition(file);
        char* text = (char*)AllocateCompilerMemory(size + 1);
        fread(text, 1, size, file);
        item->ParseSmdAnimationText(text);
        FreeCompilerMemory(text);
        fclose(file);
        delete item;
    } else {
        fclose(file);
        item->LoadSmaAnimationSections(path);
        delete item;
    }
}

// @va v51=0x00455340 name=Sma_NormalizeNormal
extern "C" void __cdecl Sma_NormalizeNormal(float* m, float* v, float* out) {
    out[0] = (m[8] * v[2] + m[4] * v[1]) + m[0] * v[0] + m[12];
    out[1] = (m[9] * v[2] + m[5] * v[1]) + m[1] * v[0] + m[13];
    out[2] = (m[10] * v[2] + m[6] * v[1]) + m[2] * v[0] + m[14];
}

inline int CSmdAnimModel::ApplySmdModelActionTracks(SmaModelAnimState* state, int apply) {
    if (animation) {
        animation->owner = this;
        return animation->BindSmdActionSlotsAndApplyTracks(state, apply);
    }
    return 0;
}

inline int CSmdAnimModel::SaveSmdModelActionSlotState(SmaModelAnimState* state, float time) {
    if (animation) {
        animation->owner = this;
        return animation->SaveSmdActionSlotState(state, time);
    }
    return 0;
}

// @va v51=0x004553a0 name=SmaModel::Sma_UpdateAnimation
int CSmdAnimModel::StartSmdAnimationActionWithFrameRanges(
    SmaModelAnimState* state, char* action_name, uint flags, int start, int end,
    int loop_start, int loop_end, SmaActionFrameEvent* events,
    SmaActionCompletion completion, float time, int slot_index) {
    if (!animation || !animation->actions.count) return 0;
    ApplySmdModelActionTracks(state, 0);
    SmaActionSlot* slot = animation->OpenSmdAnimationAction(action_name, flags, slot_index);
    if (!slot) return 0;
    if ((flags & 4) || loop_start >= 0) {
        if (loop_start < 0) {
            loop_start = start;
            loop_end = end;
        }
        slot->flags |= 4;
    } else slot->flags &= ~4u;
    int limit = animation->actions[slot->action_id - 1]->tracks[0]->keys.count;
    if (start >= limit) start = limit;
    if (end >= limit) end = limit;
    if (loop_start >= limit) loop_start = limit;
    if (loop_end >= limit) loop_end = limit;
    if (start > end) slot->flags |= 0x20000000;
    slot->range_start = start;
    slot->range_end = end;
    slot->loop_start = loop_start;
    slot->loop_end = loop_end;
    slot->events = events;
    slot->completion = completion;
    if (!animation->StartSmdAnimationActionSlot(state->position, slot, time)) return 0;
    SaveSmdModelActionSlotState(state, time);
    return (slot - animation->active_state->slots) + 1;
}

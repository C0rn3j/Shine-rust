#include "ogl_animation.h"

extern "C" {
int g_nSuppress_smd_event_timing_write;
extern int g_nApply_entity_world_matrix, g_nUpdate_bone_matrices;
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
char* __cdecl strcpy(char*, const char*);
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(strcpy, memset)
}

int OGLSmdModel::StartSmdAnimationActionWithFrameRanges(
    OGLSmdModelAnimState* state, char* action_name, uint flags, int start, int end,
    int loop_start, int loop_end, OGLSmdActionFrameEvent* events,
    OGLActionCompletion completion, float time, int slot_index) {
    if (!animation || !animation->actions.count) return 0;
    ApplySmdModelActionTracks(state, 0);
    OGLSmdActionSlot* slot = animation->OpenSmdAnimationAction(action_name, flags, slot_index);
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

static inline int UpdateActions(OGLSmdModel* model, OGLSmdModelAnimState* state,
                                void* object, float time) {
    if (!model->animation || !model->animation->actions.count) return 0;
    model->animation->owner = model;
    model->animation->BindSmdActionSlotsAndApplyTracks(state, 0);
    model->animation->UpdateSmdAnimationActionSlots(time, object, state->position);
    return model->animation->SaveSmdActionSlotState(state, time);
}

int OGLSmdModel::UpdateSmdActionsWithEventTiming(OGLSmdModelAnimState* state,
                                                void* object, float time) {
    g_nSuppress_smd_event_timing_write = 0;
    return UpdateActions(this, state, object, time);
}

int OGLSmdModel::UpdateSmdActionsWithoutEventTimingWrite(OGLSmdModelAnimState* state,
                                                        void* object, float time) {
    g_nSuppress_smd_event_timing_write = 1;
    return UpdateActions(this, state, object, time);
}

int OGLSmdModel::ClearSmdActionSlotsByMask(OGLSmdModelAnimState* state, uint mask) {
    if (!animation || !animation->actions.count) return 0;
    animation->active_state = state;
    animation->owner = this;
    if (mask == ~0u) return animation->ClearSmdAnimationActionSlots();
    for (int i = 0; i < 4; ++i) {
        OGLSmdActionSlot* slot = &state->slots[i];
        if ((mask & (1 << i)) && slot->action_id) {
            slot->action_id = 0;
            slot->flags = 0;
        }
    }
    return 1;
}

int OGLSmdModel::SetSmdModelActionParameterByName(OGLSmdModelAnimState* state, uint mask,
                                                 char* param_name, float value) {
    if (!animation || !animation->actions.count) return 0;
    OGLSmdActionParameter param;
    strcpy(param.name, param_name);
    param.float_value = value;
    for (int i = 0; i < 4; ++i) {
        OGLSmdActionSlot* slot = &state->slots[i];
        if ((mask & (1 << i)) && slot->action_id && (slot->flags & 8))
            if (!animation->SetSmdActionParameterByName(&param, slot)) return 0;
    }
    return 1;
}

static inline OGLSmdBone* FindAlias(OGLSmdModel* model, char* alias_name) {
    if (alias_name && *alias_name) {
        for (int i = 0; i < model->aliases.count; ++i)
            if (!_stricmp(model->aliases[i].name, alias_name))
                return model->bones[model->aliases[i].bone_index];
    }
    return 0;
}

int OGLSmdModel::GetSmdBoneAttachmentWorldPosition(OGLSmdModelAnimState* state,
                                                  char* alias_name, float* out) {
    OGLSmdBone* bone = FindAlias(this, alias_name);
    if (!bone) return 0;
    ApplySmdModelActionTracks(state, 1);
    g_nUpdate_bone_matrices = g_nApply_entity_world_matrix = 0;
    float identity[16];
    memset(identity, 0, sizeof(identity));
    identity[0] = identity[5] = identity[10] = identity[15] = 1;
    UpdateSmdBoneHierarchyTransforms(root, identity);
    float* matrix = bone->hierarchy_matrix;
    out[0] = matrix[12];
    out[1] = matrix[13];
    out[2] = matrix[14];
    out[3] = matrix[0];
    out[4] = matrix[1];
    out[5] = matrix[2];
    out[6] = matrix[4];
    out[7] = matrix[5];
    out[8] = matrix[6];
    out[9] = matrix[8];
    out[10] = matrix[9];
    out[11] = matrix[10];
    return 1;
}

int OGLSmdModel::LookupSmdNamedBoneAliasIndex(char* alias_name) {
    OGLSmdBone* bone = FindAlias(this, alias_name);
    if (!bone) return -1;
    return bone->index;
}

void OGLSmdModel::GetSmdBoneBounds(int index, float* mins, float* maxs) {
    if (index >= 0 && index < bones.count) {
        OGLSmdBone* bone = bones[index];
        mins[0] = bone->bounds_min[0];
        mins[1] = bone->bounds_min[1];
        mins[2] = bone->bounds_min[2];
        maxs[0] = bone->bounds_max[0];
        maxs[1] = bone->bounds_max[1];
        maxs[2] = bone->bounds_max[2];
    } else {
        mins[0] = mins[1] = mins[2] = 0;
        maxs[0] = maxs[1] = maxs[2] = 0;
    }
}

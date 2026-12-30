#include "ogl_animation.h"
#include "ogl_shader_eval.h"

extern "C" {
extern void* g_pSmd_anim_debug_log;
extern int g_nSmd_bone_pose_generation;
__declspec(dllimport) int __cdecl fprintf(void*, const char*, ...);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
}

int OGLSmdBone::FindBoneMaterialIndexByName(char* name) {
    for (int i = 0; i < materials.count; ++i)
        if (!_stricmp(materials.data[i]->name, name)) return i;
    return -1;
}

int OGLSmdModel::SaveSmdModelActionSlotState(OGLSmdModelAnimState* state, float time) {
    if (animation) {
        animation->owner = this;
        return animation->SaveSmdActionSlotState(state, time);
    }
    return 0;
}

int OGLSmdModel::ApplySmdModelActionTracks(OGLSmdModelAnimState* state, int apply) {
    if (animation) {
        animation->owner = this;
        return animation->BindSmdActionSlotsAndApplyTracks(state, apply);
    }
    return 0;
}

int OGLSmdModel::ApplySmdModelActionPose(OGLSmdModelAnimState* state, int apply, float blend) {
    if (animation) {
        animation->owner = this;
        return animation->BindSmdActionSlotsAndApplyPose(state, apply, blend);
    }
    return 1;
}

int OGLSmdAnimationResource::SetSmdActionParameterByName(OGLSmdActionParameter* param,
                                                        OGLSmdActionSlot* slot) {
    OGLSmdAction* action = actions[slot->action_id - 1];
    OGLSmdActionParameter* found = 0;
    for (int i = 0; i < action->parameters.count; ++i) {
        OGLSmdActionParameter* item = &action->parameters[i];
        if (!_stricmp(param->name, item->name)) {
            found = item;
            break;
        }
    }
    if (!found) {
        g_pEngine_import->methods->print(g_pEngine_import,
            "CMAnimation::mfParseParam: Can't find param <%s>", param->name);
        return 0;
    }
    found->value = param->value;
    return 1;
}

int OGLSmdAnimationResource::InitializeSmdActionFrameRange(float* position, int) {
    OGLSmdActionSlot* slot = active_slot;
    int current = slot->range_start;
    float duration = slot->frame_time;
    int next;
    if (!(slot->flags & 0x20000000)) {
        next = current + 1;
        if (next >= slot->range_end) next = slot->range_end;
    } else {
        next = current - 1;
        if (next < 0) next = 0;
    }
    slot->current_frame = current;
    slot->next_frame = next;
    OGLSmdBoneTrack* track = actions[slot->action_id - 1]->tracks[0];
    track->current_key = &track->keys[current];
    OGLSmdKeyFrame* key = track->current_key;
    track->next_key = &track->keys[next];
    track->current_time = slot->start_time;
    track->next_time = slot->start_time + duration;
    track->current_frame = current;
    if (!active_slot_index) {
        OGLSmdBone* bone = owner->bones[track->bone_index];
        bone->position[0] = key->pose.position[0];
        bone->position[1] = key->pose.position[1];
        bone->position[2] = key->pose.position[2];
        bone->material_index = key->flags & 255;
        if (key->flags & 0x800) bone->flags |= 0x10;
        else bone->flags &= ~0x10;
        position[0] = bone->position[0];
        position[1] = bone->position[1];
        position[2] = bone->position[2];
    }
    return 1;
}

int OGLSmdAnimationResource::StartSmdAnimationActionSlot(float* position, OGLSmdActionSlot* slot,
                                                        float time) {
    active_slot = slot;
    active_slot_index = slot - active_state->slots;
    if (!(slot->flags & 8)) {
        slot->start_time = time;
        InitializeSmdActionFrameRange(position, slot->blend_mode);
        slot->flags |= 8;
    }
    if (g_pSmd_anim_debug_log)
        fprintf(g_pSmd_anim_debug_log, "Play Action ... pos = (%f %f %f)\n",
                position[0], position[1], position[2]);
    return 1;
}

void OGLSmdAnimationResource::ApplySmdActionBoneTracks() {
    OGLSmdActionSlot* slot = active_slot;
    OGLSmdAction* action = actions[slot->action_id - 1];
    for (int i = 0; i < action->tracks.count; ++i) {
        OGLSmdBoneTrack* track = action->tracks[i];
        track->current_key = &track->keys[slot->current_frame];
        track->next_key = &track->keys[slot->next_frame];
        track->current_frame = slot->current_frame;
        track->current_time = slot->current_key_time;
        track->next_time = slot->next_key_time;
        BlendSmdBoneKeyFrames(track, slot->blend_time, active_slot_index, slot->blend_mode);
    }
}

void OGLSmdAnimationResource::ApplySmdActionTracksAndClearUnanimatedBones() {
    ++g_nSmd_bone_pose_generation;
    OGLSmdActionSlot* slot = active_slot;
    int current = slot->current_frame, next = slot->next_frame;
    float current_time = slot->current_key_time, next_time = slot->next_key_time;
    OGLSmdAction* action = actions[slot->action_id - 1];
    for (int i = 0; i < action->tracks.count; ++i) {
        OGLSmdBoneTrack* track = action->tracks[i];
        track->current_key = &track->keys[current];
        track->next_key = &track->keys[next];
        track->current_frame = current;
        track->current_time = current_time;
        track->next_time = next_time;
        OGLSmdBone* bone = owner->bones[track->bone_index];
        BlendSmdBoneKeyFrames(track, slot->blend_time, active_slot_index, slot->blend_mode);
        bone->pose_generation = g_nSmd_bone_pose_generation;
    }
    if (!active_slot_index) {
        for (i = 0; i < owner->bones.count; ++i) {
            OGLSmdBone* bone = owner->bones[i];
            if (bone->pose_generation != g_nSmd_bone_pose_generation) {
                bone->rotation[0] = bone->rotation[1] = bone->rotation[2] = 0;
                bone->position[0] = bone->position[1] = bone->position[2] = 0;
            }
        }
    }
}

int OGLSmdAnimationResource::SaveSmdActionSlotState(OGLSmdModelAnimState* state, float time) {
    state->combined_flags = 0;
    int count = 0;
    for (int i = 0; i < 4; ++i) {
        OGLSmdActionSlot* slot = &state->slots[i];
        uint flags = slot->flags;
        if (!(flags & 0xfffff00)) flags |= 0x8000000;
        if (!slot->action_id) {
            state->combined_flags |= flags & 0xfffff00;
            continue;
        }
        state->combined_flags |= flags;
        if (flags & 8) ++count;
        if (slot->flags & 0x80000000) {
            slot->flags &= 0x7fffffff;
            continue;
        }
        OGLSmdAction* action = actions[slot->action_id - 1];
        slot->current_frame = action->tracks[0]->current_key - action->tracks[0]->keys.data;
        slot->next_frame = action->tracks[0]->next_key - action->tracks[0]->keys.data;
        slot->current_key_time = action->tracks[0]->current_time;
        slot->next_key_time = action->tracks[0]->next_time;
        slot->blend_time = time;
    }
    return count;
}

int OGLSmdAnimationResource::BindSmdActionSlotsAndApplyTracks(OGLSmdModelAnimState* state,
                                                             int apply) {
    active_state = state;
    if (!apply) return 1;
    active_slot_index = 0;
    for (int i = 0; i < 4; ++i) {
        OGLSmdActionSlot* slot = &active_state->slots[i];
        if (!slot->action_id) continue;
        active_slot = slot;
        ApplySmdActionBoneTracks();
        ++active_slot_index;
    }
    return 1;
}

int OGLSmdAnimationResource::BindSmdActionSlotsAndApplyPose(OGLSmdModelAnimState* state,
                                                           int apply, float blend) {
    active_state = state;
    if (!apply) return 1;
    blend_time = blend;
    active_slot_index = 0;
    for (int i = 0; i < 4; ++i) {
        OGLSmdActionSlot* slot = &active_state->slots[i];
        if (!slot->action_id || slot->current_frame < 0 ||
            slot->action_id - 1 >= actions.count ||
            slot->current_frame >= actions[slot->action_id - 1]->tracks[0]->keys.count) continue;
        active_slot = slot;
        ApplySmdActionTracksAndClearUnanimatedBones();
        ++active_slot_index;
    }
    return 1;
}

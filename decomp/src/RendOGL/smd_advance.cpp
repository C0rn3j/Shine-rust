#include "ogl_animation.h"

extern "C" {
extern void* g_pSmd_anim_debug_log;
__declspec(dllimport) int __cdecl fprintf(void*, const char*, ...);
}

static inline void SetRootKey(OGLSmdBone* root, OGLSmdKeyFrame* key) {
    root->position[0] = key->pose.position[0];
    root->position[1] = key->pose.position[1];
    root->position[2] = key->pose.position[2];
    root->material_index = key->flags & 255;
    if (key->flags & 0x800) root->flags |= 0x10;
    else root->flags &= ~0x10;
}

static __forceinline int Advance(int step, OGLSmdAnimationResource* anim, OGLSmdBoneTrack* track,
                                 float* position) {
    float time = anim->current_time;
    OGLSmdActionSlot* slot = anim->active_slot;
    float frame_time = slot->frame_time;
    int index = anim->active_slot_index;
    OGLSmdBone* root = anim->owner->bones[track->bone_index];
    int end = step > 0 && !slot->range_end ? track->keys.count - 1 : slot->range_end;
    if (!(slot->flags & 0x40000000)) {
        if (!anim->DispatchSmdActionFrameEvents(track->current_frame, position)) return 0;
        slot->flags |= 0x40000000;
    }
    if (slot->range_end == slot->range_start) {
        if (!index) SetRootKey(root, track->current_key);
        if (!anim->DispatchSmdActionFrameEvents(track->current_frame, position)) return 0;
        if (slot->blend_mode == 6 || slot->blend_mode == 7) {
            if ((time - slot->start_time) * (slot->frame_time * 30.30303f) >= 1)
                slot->flags &= ~8u;
        } else if (slot->flags & 4) {
            slot->start_time = time;
            slot->range_start = slot->loop_start;
            slot->range_end = slot->loop_end;
            if (!index) anim->InitializeSmdActionFrameRange(position, slot->blend_mode);
            if (!anim->DispatchSmdActionFrameEvents(track->current_frame, position)) return 0;
        } else slot->flags &= ~8u;
        return 1;
    }
    while (time >= track->next_time) {
        if (step > 0 ? track->next_key < &track->keys[end] : track->next_key > &track->keys[end]) {
            if (!frame_time) return 1;
            track->current_key = track->next_key;
            track->current_frame += step;
            track->next_key = &track->keys[track->current_frame + step];
            track->current_time = track->next_time;
            track->next_time += frame_time;
            if (!index) SetRootKey(root, track->current_key);
            if (!anim->DispatchSmdActionFrameEvents(track->current_frame, position)) return 0;
        } else if (slot->flags & 4) {
            slot->start_time = time;
            slot->range_start = slot->loop_start;
            slot->range_end = slot->loop_end;
            if (!index) anim->InitializeSmdActionFrameRange(position, slot->blend_mode);
            if (!anim->DispatchSmdActionFrameEvents(track->current_frame, position)) return 0;
            if (g_pSmd_anim_debug_log)
                fprintf(g_pSmd_anim_debug_log, "KeyFrame %i (Loop)... pos = (%f %f %f)\n",
                        track->current_frame, position[0], position[1], position[2]);
        } else {
            if (!index) SetRootKey(root, track->next_key);
            slot->current_frame = track->current_frame;
            slot->next_frame = track->current_frame + step;
            slot->flags &= ~8u;
            if (!anim->DispatchSmdActionFrameEvents(end, position)) return 0;
            if (g_pSmd_anim_debug_log)
                fprintf(g_pSmd_anim_debug_log, "KeyFrame %i (Start)... pos = (%f %f %f)\n",
                        track->current_frame, position[0], position[1], position[2]);
            return 1;
        }
    }
    if (!index) anim->InterpolateSmdRootTranslation(track, time, 0);
    return 1;
}

int OGLSmdAnimationResource::AdvanceSmdActionForward(OGLSmdBoneTrack* track, float* position) {
    return Advance(1, this, track, position);
}

int OGLSmdAnimationResource::AdvanceSmdActionReverse(OGLSmdBoneTrack* track, float* position) {
    return Advance(-1, this, track, position);
}

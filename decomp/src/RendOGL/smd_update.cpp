#include "ogl_animation.h"

extern "C" {
extern void* g_pSmd_anim_debug_log;
__declspec(dllimport) int __cdecl fprintf(void*, const char*, ...);
int __cdecl memcmp(const void*, const void*, uint);
#pragma intrinsic(memcmp)
}

int OGLSmdAnimationResource::UpdateSmdAnimationActionSlots(float time, void* object, float* pos) {
    current_time = time;
    active_owner = object;
    if (g_pSmd_anim_debug_log)
        fprintf(g_pSmd_anim_debug_log, "\nUpdate Time %f (Object: 0x%x), Pos (%f %f %f)\n",
                time, object, pos[0], pos[1], pos[2]);
    OGLSmdActionSlot* stepped[4];
    active_state->combined_flags = 0;
    active_slot_index = 0;
    for (int i = 0; i < 4; ++i) {
        OGLSmdActionSlot* slot = &active_state->slots[i];
        if (slot->blend_mode && ((uchar)~(slot->flags >> 3) & 1)) {
            slot->action_id = 0;
            continue;
        }
        if (!slot->action_id) continue;
        active_slot = slot;
        if (active_slot->current_frame < 0 || active_slot->action_id - 1 >= actions.count ||
            active_slot->current_frame >= actions[active_slot->action_id - 1]->tracks[0]->keys.count)
            continue;
        stepped[active_slot_index] = slot;
        int current = slot->current_frame;
        int next = slot->next_frame;
        OGLSmdBoneTrack* root = actions[slot->action_id - 1]->tracks[0];
        root->current_key = &root->keys[current];
        root->current_frame = current;
        root->next_key = &root->keys[next];
        root->current_time = slot->current_key_time;
        root->next_time = slot->next_key_time;
        if (!(slot->flags & 0x20000000))
            AdvanceSmdActionForward(actions[slot->action_id - 1]->tracks[0], pos);
        else AdvanceSmdActionReverse(actions[slot->action_id - 1]->tracks[0], pos);
        ++active_slot_index;
    }
    int count = active_slot_index;
    for (i = 0; i < count; ++i) {
        OGLSmdActionSlot* slot = stepped[i];
        if (!slot->action_id || (slot->flags & 0x90000008)) continue;
        slot->flags |= 0x10000000;
        if (slot->completion) {
            OGLSmdActionSlot snapshot = *slot;
            slot->completion(object);
            if (memcmp(&snapshot, slot, sizeof(snapshot))) slot->flags |= 0x80000000;
        }
    }
    return active_slot_index;
}

void* OGLSmdBoneTrack::DeleteSmdAnimationBoneTrack(uchar flags) {
    this->~OGLSmdBoneTrack();
    if (flags & 1) operator delete(this);
    return this;
}

OGLSmdBoneTrack::~OGLSmdBoneTrack() {
    keys.Free();
}

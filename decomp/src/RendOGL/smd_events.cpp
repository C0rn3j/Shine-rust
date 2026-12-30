#include "ogl_animation.h"

extern "C" {
void* g_pSmd_anim_debug_log;
extern int g_nSuppress_smd_event_timing_write;
__declspec(dllimport) int __cdecl fprintf(void*, const char*, ...);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
int __cdecl memcmp(const void*, const void*, uint);
#pragma intrinsic(memcmp)
}

void OGLSmdAnimationResource::InterpolateSmdRootTranslation(OGLSmdBoneTrack* track,
                                                           float time, int) {
    OGLSmdBone* bone = owner->bones[track->bone_index];
    OGLSmdKeyFrame* a = track->current_key;
    OGLSmdKeyFrame* b = track->next_key;
    float duration = track->next_time - track->current_time;
    float t = duration == 0 ? 0 : (time - track->current_time) / duration;
    float x = a->pose.position[0];
    bone->position[0] = x + (b->pose.position[0] - x) * t;
    float y = a->pose.position[1];
    bone->position[1] = y + (b->pose.position[1] - y) * t;
    float z = a->pose.position[2];
    bone->position[2] = z + (b->pose.position[2] - z) * t;
}

int OGLSmdAnimationResource::DispatchSmdActionFrameEvents(int frame, float* position) {
    OGLSmdActionSlot* slot = active_slot;
    OGLSmdActionFrameEvent* event = slot->events;
    if (!event) return 1;
    int dispatched = 0, proceed = 1;
    OGLSmdAction* action = actions[slot->action_id - 1];
    OGLSmdBone* root = owner->bones[action->tracks[0]->bone_index];
    float saved[3];
    saved[0] = root->position[0];
    saved[1] = root->position[1];
    saved[2] = root->position[2];
    OGLSmdActionSlot snapshot = *slot;
    OGLSmdModelAnimState* state = active_state;
    int index = active_slot_index;
    for (; event->first >= 0; ++event) {
        if (event->first > frame || event->last < frame) continue;
        if (!active_slot_index && event->move) {
            float move[3];
            move[0] = root->position[0] - position[0];
            dispatched = 1;
            move[1] = root->position[1] - position[1];
            move[2] = root->position[2] - position[2];
            position[0] = root->position[0];
            position[1] = root->position[1];
            position[2] = root->position[2];
            if (g_pSmd_anim_debug_log)
                fprintf(g_pSmd_anim_debug_log,
                    "AI Func (Act: '%s; KeyFrame: %i ... move = (%f %f %f) )\n",
                    action->name, frame, move[0], move[1], move[2]);
            event->move(active_owner, move);
            if (memcmp(&snapshot, slot, sizeof(snapshot))) {
                proceed = 0;
                slot->flags |= 0x80000000;
                break;
            }
        }
        if (g_pSmd_anim_debug_log)
            fprintf(g_pSmd_anim_debug_log,
                "AI Event (Act: '%s; KeyFrame: %i ... pos = (%f %f %f) )\n",
                action->name, frame, position[0], position[1], position[2]);
        if (event->event) {
            if (!g_nSuppress_smd_event_timing_write)
                *(float*)((uchar*)active_owner + 0x390) = current_time - slot->start_time;
            dispatched = 1;
            event->event(active_owner);
        }
        if (memcmp(&snapshot, slot, sizeof(snapshot))) {
            proceed = 0;
            slot->flags |= 0x80000000;
            break;
        }
    }
    if (dispatched) {
        active_slot_index = index;
        active_slot = slot;
        active_state = state;
        root->position[0] = saved[0];
        root->position[1] = saved[1];
        root->position[2] = saved[2];
    }
    return proceed;
}

int OGLSmdAnimationResource::ClearSmdAnimationActionSlots() {
    if (!active_state) return 1;
    for (int i = 0; i < 4; ++i) {
        active_state->slots[i].flags &= ~8u;
        active_state->slots[i].action_id = 0;
    }
    return 1;
}

static inline float FrameTime(OGLSmdAction* action) {
    OGLSmdActionParameter* param = 0;
    for (int i = 0; i < action->parameters.count; ++i) {
        OGLSmdActionParameter* item = &action->parameters[i];
        if (!_stricmp("FrameTime", item->name)) {
            param = item;
            break;
        }
    }
    if (!param) return 0;
    return param->float_value;
}

OGLSmdActionSlot* OGLSmdAnimationResource::OpenSmdAnimationAction(char* action_name,
                                                               uint flags, int slot_index) {
    int target = 0;
    if (g_pSmd_anim_debug_log)
        fprintf(g_pSmd_anim_debug_log, "Open Action '%s'\n", action_name);
    OGLSmdAction* action = 0;
    for (int i = 0; i < actions.count; ++i) {
        OGLSmdAction* item = actions[i];
        if (!_stricmp(item->name, action_name)) {
            action = item;
            break;
        }
    }
    if (!action) {
        g_pEngine_import->methods->log(g_pEngine_import, 3, "Can't find action <%s>\n", action_name);
        return 0;
    }
    for (i = 0; i < action->parameters.count; ++i) {
        OGLSmdActionParameter* param = &action->parameters[i];
        param->value = param->default_value;
    }
    action->flags &= ~8u;
    int duplicate = -1;
    if (flags & 3) {
        for (i = 0; i < 4; ++i) {
            if (active_state->slots[i].action_id != action->index + 1 ||
                !(active_state->slots[i].flags & 8)) continue;
            if (flags & 1) return 0;
            if (duplicate <= -1) duplicate = i;
            else active_state->slots[i].action_id = 0;
        }
        if (duplicate >= 0) target = duplicate;
    }
    if (slot_index > 0) target = slot_index - 1;
    uint blend = flags & 0xf0;
#define SET_BLEND_MODE() \
    switch (blend) { \
    case 0x10: active_state->slots[target].blend_mode = 5; break; \
    case 0x20: active_state->slots[target].blend_mode = 1; break; \
    case 0x80: { \
        for (int j = 0; j < target; ++j) active_state->slots[j].frame_time = 0; \
        active_state->slots[target].blend_mode = 6; \
        break; } \
    case 0x40: active_state->slots[target].blend_mode = 7; break; \
    }
    if (blend) {
        if (slot_index > 0) {
            SET_BLEND_MODE()
        } else {
            for (i = 0; i < 4; ++i) {
                target = i;
                if (!(active_state->slots[i].flags & 8)) {
                    if (!i) goto replace;
                    SET_BLEND_MODE()
                    break;
                }
            }
            if (i == 4) return 0;
        }
    } else {
        if (target < 0) ClearSmdAnimationActionSlots();
replace:
        if (!slot_index) target = 0;
        active_state->slots[target].blend_mode = 0;
    }
#undef SET_BLEND_MODE
    active_state->slots[target].action_id = action->index + 1;
    active_state->slots[target].flags = flags;
    active_state->slots[target].flags &= ~0x10000008u;
    active_state->slots[target].events = 0;
    active_state->slots[target].completion = 0;
    active_state->slots[target].frame_time =
        FrameTime(actions[active_state->slots[target].action_id - 1]);
    return &active_state->slots[target];
}

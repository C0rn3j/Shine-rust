#define SHINEMAP_V51
#include "../ShineMap/sma.h"

extern "C" {
extern _iobuf* g_pSmd_anim_debug_log;
}

int SmaAnimation::ClearSmdAnimationActionSlots() {
    if (!active_state) return 1;
    for (int i = 0; i < 4; ++i) {
        active_state->slots[i].flags &= ~8u;
        active_state->slots[i].action_id = 0;
    }
    return 1;
}

static inline float FrameTime(SmaAction* action) {
    SmaActionParameter* param = 0;
    for (int i = 0; i < action->parameters.count; ++i) {
        SmaActionParameter* item = &action->parameters[i];
        if (!CompareStringsIgnoreCase("FrameTime", item->name)) {
            param = item;
            break;
        }
    }
    if (!param) return 0;
    return param->float_value;
}

// @va v51=0x004584b0 name=SmaModel::Sma_OpenAction
SmaActionSlot* SmaAnimation::OpenSmdAnimationAction(char* action_name, uint flags, int slot_index) {
    int target = 0;
    if (g_pSmd_anim_debug_log)
        fprintf(g_pSmd_anim_debug_log, "Open Action '%s'\n", action_name);
    SmaAction* action = 0;
    int i;
    for (i = 0; i < actions.count; ++i) {
        SmaAction* item = actions[i];
        if (!CompareStringsIgnoreCase(item->name, action_name)) {
            action = item;
            break;
        }
    }
    if (!action) {
        PrintCompilerDiagnostic(3, "Can't find action <%s>\n", action_name);
        return 0;
    }
    for (i = 0; i < action->parameters.count; ++i) {
        action->parameters[i].value = action->parameters[i].default_value;
    }
    action->flags &= ~8u;
    int duplicate = -1;
    if (flags & 3) {
        for (i = 0; i < 4; ++i) {
            if (active_state->slots[i].action_id != action->index + 1 ||
                !(active_state->slots[i].flags & 8)) continue;
            if (flags & 1) return 0;
            if (duplicate < 0) duplicate = i;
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
    SmaActionSlot* slot = &active_state->slots[target];
    slot->frame_time = FrameTime(actions[slot->action_id - 1]);
    return &active_state->slots[target];
}

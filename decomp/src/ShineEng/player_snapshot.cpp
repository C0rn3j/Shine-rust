#include "player_move.h"
#include "player_stats.h"
#include "entity_delta.h"
#include "server_trace.h"

struct CCObject;
ServerTraceResult ClientTraceWorldAndSnapshotObjects(const float*, const float*, const float*,
                                                     const float*, int, unsigned, int);
extern "C" {
extern CEntity** g_ppServer_entities;
extern CCObject** g_ppClientMoveObjects;
extern NetworkCvar g_cvar_pl_jump_speed, g_cvar_pl_Friction, g_cvar_pl_maxspeed, g_cvar_pl_maxairspeed;
extern NetworkCvar g_cvar_pl_WaterFriction, g_cvar_pl_FlightFriction, g_cvar_pl_StopSpeed;
extern NetworkCvar g_cvar_pl_DuckScale, g_cvar_pl_SwimScale, g_cvar_pl_WadeScale;
extern NetworkCvar g_cvar_pl_maxladderspeed, g_cvar_pl_maxladder_h_speed, g_cvar_pl_ladder_h_deccel;
extern NetworkCvar g_cvar_pl_Accelerate, g_cvar_pl_AirAccelerate, g_cvar_pl_WaterAccelerate;
extern NetworkCvar g_cvar_pl_FlyAccelerate, g_cvar_tct_min_leg_damage, g_cvar_tct_max_leg_damage;
extern NetworkCvar g_cvar_tct_min_jump_speed, g_cvar_pl_smooth_move, g_cvar_pl_waterjump_factor;
extern NetworkCvar g_cvar_VirtuSphere, g_cvar_VirtuSphere_smooth_move, g_cvar_VirtuSphere_go_forward;
}

void CPlayerMoveLocals::RegisterVariablesOnce_1011e730() {
    if (variablesRegistered)
        return;
    g_cvar_pl_jump_speed.ConsoleVariableRegister();
    g_cvar_pl_Friction.ConsoleVariableRegister();
    g_cvar_pl_maxspeed.ConsoleVariableRegister();
    g_cvar_pl_maxairspeed.ConsoleVariableRegister();
    g_cvar_pl_WaterFriction.ConsoleVariableRegister();
    g_cvar_pl_FlightFriction.ConsoleVariableRegister();
    g_cvar_pl_StopSpeed.ConsoleVariableRegister();
    g_cvar_pl_DuckScale.ConsoleVariableRegister();
    g_cvar_pl_SwimScale.ConsoleVariableRegister();
    g_cvar_pl_WadeScale.ConsoleVariableRegister();
    g_cvar_pl_maxladderspeed.ConsoleVariableRegister();
    g_cvar_pl_maxladder_h_speed.ConsoleVariableRegister();
    g_cvar_pl_ladder_h_deccel.ConsoleVariableRegister();
    g_cvar_pl_Accelerate.ConsoleVariableRegister();
    g_cvar_pl_AirAccelerate.ConsoleVariableRegister();
    g_cvar_pl_WaterAccelerate.ConsoleVariableRegister();
    g_cvar_pl_FlyAccelerate.ConsoleVariableRegister();
    g_cvar_tct_min_leg_damage.ConsoleVariableRegister();
    g_cvar_tct_max_leg_damage.ConsoleVariableRegister();
    g_cvar_tct_min_jump_speed.ConsoleVariableRegister();
    g_cvar_pl_smooth_move.ConsoleVariableRegister();
    g_cvar_pl_waterjump_factor.ConsoleVariableRegister();
    g_cvar_VirtuSphere.ConsoleVariableRegister();
    g_cvar_VirtuSphere_smooth_move.ConsoleVariableRegister();
    g_cvar_VirtuSphere_go_forward.ConsoleVariableRegister();
    variablesRegistered = 1;
}

extern "C" ServerTraceResult TracePlayerMoveBox(float* start, float* mins, float* maxs, float* end,
                                                int ignore, unsigned mask, int flags) {
    if (g_playerMoveLocals.pm->isClient) {
        ServerTraceResult trace;
        trace = ClientTraceWorldAndSnapshotObjects(start, mins, maxs, end,
                                                   (int)g_ppClientMoveObjects[ignore], mask, flags);
        return trace;
    }
    return g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, mins, maxs, end,
                                                                g_ppServer_entities[ignore], mask, flags);
}

static inline void SnapVector(float* v) {
    for (int i = 0; i < 3; ++i) {
        if (v[i] < 0)
            v[i] = (float)(int)(v[i] - 0.5f);
        else
            v[i] = (float)(int)(v[i] + 0.5f);
    }
}

void CPlayerMoveLocals::PlayerStateToClientEntityState(CPlayerState* ps, void* dest, int snap) {
    EntityDeltaState* state = (EntityDeltaState*)dest;
    state->renderFx = ps->renderFlags;
    if (ps->movementType == 5 || ps->movementType == 2)
        state->type = 1;
    else
        state->type = 2;
    state->position.type = 2;
    state->position.base[0] = ps->origin[0];
    state->position.base[1] = ps->origin[1];
    state->position.base[2] = ps->origin[2];
    if (snap)
        SnapVector(state->position.base);
    state->rotation.type = 2;
    state->rotation.base[0] = ps->viewAngles[0];
    state->rotation.base[1] = ps->viewAngles[1];
    state->rotation.base[2] = ps->viewAngles[2];
    if (snap)
        SnapVector(state->rotation.base);
    state->angles2[1] = (float)ps->moveDirection;
    if (ps->stats[Stat::Health] <= 0)
        state->renderFx |= 0x20000;
    else
        state->renderFx &= ~0x20000;
    if (ps->externalEvent && ps->externalEvent > 32) {
        state->event = ps->externalEvent;
        state->eventParm = ps->externalEventParam;
    } else {
        int index = (ps->eventSequence - 1) & 1;
        state->event = ps->events[index] | ((ps->eventSequence & 3) << 8);
        state->eventParm = ps->eventParams[index];
    }
    state->weapon = (unsigned char)ps->stats[Stat::Weapon];
    state->weaponSwitch = (unsigned char)ps->pendingWeapon;
    state->groundObject = ps->groundObject;
    state->powerupBits = 0;
    for (int i = 0; i < 16; ++i)
        if (ps->powerups[i])
            state->powerupBits |= 1 << i;
}

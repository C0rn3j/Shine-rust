#include "game_flags.h"
// VC6 schedules the two argument reloads in the alternate capture path
// in the original order with the client effects declarations in scope.
#include "client_effects.h"

extern "C" {

void __cdecl ResetGameModeFlagGlobals() {
    g_pAssault_blue_flag_entity = 0;
    g_pAssault_red_flag_entity = 0;
    g_nAssault_blue_flag_item_index = 0;
    g_nAssault_red_flag_item_index = 0;
}

// Despite the name, the mode dispatcher uses this for Assault. Only a
// visible Red flag awards the periodic ten points.
void __cdecl StartCtfFlagReturnTimer(CEntity* flag) {
    if (flag == g_pAssault_red_flag_entity && !(flag->serverFlags & SVF_NOCLIENT)) {
        g_cvar_sv_ScoreRed.ConsoleVariableSetFloatValue(g_cvar_sv_ScoreRed.numericValue + 10);
        flag->nextThinkTime = g_flServer_game_time + 60;
    }
}

void __cdecl CtfInitializeTeamFlags(int team) {
    char* name;
    if (team == TEAM_BLUE) name = "team_CTF_blueflag";
    else if (team == TEAM_RED) name = "team_CTF_redflag";
    else return;

    CEntity* flag = 0;
    while ((flag = FindNextEntityByStringField(flag, 0x8c, name)) != 0) {
        if (flag->spawnFlags & DROPPED_ITEM) {
            flag->removedOrInvalid = 1;
            continue;
        }
        if (team == TEAM_BLUE) {
            name = "team_CTF_blueflag";
            g_pAssault_blue_flag_entity = flag;
        } else if (team == TEAM_RED) {
            name = "team_CTF_redflag";
            g_pAssault_red_flag_entity = flag;
        } else return;
        flag->think = StartCtfFlagReturnTimer;
        flag->nextThinkTime = g_flServer_game_time + 60;
        flag->serverFlags &= ~SVF_NOCLIENT;
        flag->solidType = 1;
        flag->LinkToWorld();
    }
}

// VC6 folds the inlined override checks into one probe. Keeping the
// lookup separate also preserves the register allocation for the frag bonus.
static inline FlagLocalizedText* FlagOverrideAt(const NameHandle& name) {
    return ((FlagLocalizedText**)Localization::overrides.data)[name.index];
}

static inline FlagLocalizedText* FindFlagOverride(const NameHandle& name) {
    if (name.index >= Localization::overrides.count || !FlagOverrideAt(name))
        return 0;
    return FlagOverrideAt(name);
}

static inline const char* FlagMessageText(const NameHandle& name) {
    if (FindFlagOverride(name))
        return FindFlagOverride(name)->text;
    return name.Text();
}

// The dispatcher selects this entry for Assault and the Alternate entry for CTF.
int __cdecl CtfHandleFlagPickupOrCapture(CEntity* flag, CEntity* player) {
    char message[256];
    CPlayerState* ps = player->playerState;
    int team, otherTeam, powerup, otherPowerup;
    char *color, *otherColor;
    CItemDef* item = ((CSFlagObject*)flag)->itemDef;
    if (item->ammoType == FLAG_BLUE) {
        team = TEAM_BLUE;
        otherTeam = TEAM_RED;
        powerup = FLAG_BLUE;
        otherPowerup = FLAG_RED;
        color = TeamToken("CTF_Blue");
        otherColor = TeamToken("CTF_Red");
    } else if (item->ammoType == FLAG_RED) {
        team = TEAM_RED;
        otherTeam = TEAM_BLUE;
        powerup = FLAG_RED;
        otherPowerup = FLAG_BLUE;
        color = TeamToken("CTF_Red");
        otherColor = TeamToken("CTF_Blue");
    } else {
        g_pEngineHost->ErrorFormatted("ctf_flagpickup(): unknown team\n");
    }
    if (player->health < 1) return 0;
    if (team == player->playerState->persistent[1]) {
        if (ps->powerups[otherPowerup]) {
            ps->powerups[FLAG_BLUE] = 0;
            ps->powerups[FLAG_RED] = 0;
            player->powerups = 0;
            for (int i = 0; i < 16; ++i)
                if (ps->powerups[i]) player->powerups |= 1 << i;
            CtfInitializeTeamFlags(otherTeam);
            if (team == TEAM_BLUE)
                g_cvar_sv_ScoreBlue.ConsoleVariableSetFloatValue(g_cvar_sv_ScoreBlue.numericValue + 25);
            player->playerState->frags += 5;
            sprintf(message, FormatSharedBuffer("%s \n", FlagMessageText(NameHandle("CTF_FlagCaptured", 0))),
                    ps->netName, otherColor);
            ServerBroadcastFormattedPrint(&g_server, 1, 5, message);
            ServerSpawnTemporaryEventWithParameter(CAPTURE_FLAG, g_vectorOrigin, team)->serverFlags = SVF_BROADCAST;
        }
        return 0;
    }
    if (team == TEAM_RED) {
        ps->powerups[powerup] = 1000000;
        flag->serverFlags |= SVF_NOCLIENT;
        flag->solidType = 0;
        sprintf(message, FormatSharedBuffer("%s \n", FlagMessageText(NameHandle("CTF_FlagTaken", 0))),
                player->playerState->netName, color);
        ServerBroadcastFormattedPrint(&g_server, 1, 5, message);
        ServerCreateGlobalSoundEvent(-1, "teamplay/flagtake.wav", 0.8f);
        return 1;
    }
    return 0;
}

void __cdecl AssaultReturnFlag(CEntity* flag) {
    char message[256];
    int team;
    char* color;
    CItemDef* item = ((CSFlagObject*)flag)->itemDef;
    if (item->ammoType == FLAG_RED) {
        team = TEAM_RED;
        color = TeamToken("CTF_Red");
    } else {
        g_pEngineHost->ErrorFormatted("assault_flagreturn(): unknown team\n");
    }
    sprintf(message, FormatSharedBuffer("%s \n", Localized(NameHandle("Assault_FlagReturned", 0))), color);
    ServerBroadcastFormattedPrint(&g_server, 1, 5, message);
    ServerSpawnTemporaryEventWithParameter(RETURN_FLAG, g_vectorOrigin, team)->serverFlags = SVF_BROADCAST;
    CtfInitializeTeamFlags(team);
    g_pAssault_dropped_flag_entity = 0;
    flag->removedOrInvalid = 1;
}

void __cdecl AssaultFlagTouch(CEntity* flag, CEntity* other, ShineCollisionPlane* plane, ShineCollisionSurface* surface) {
    if (surface && (surface->flags & 4) && plane->normal[2] != -1.0) {
        AssaultReturnFlag(flag);
        return;
    }
    if (other && other->solidType == 4)
        flag->QueueEvent(&g_Ideal_ai_event_heap, 29, 4, 0.15f, 1, 0, 0, 1024, 256);
    // The following health check is unconditional, even after the null check above.
    if (other->health < 1) return;

    char message[256];
    CPlayerState* ps = other->playerState;
    int team, powerup;
    char* color;
    CEntity** base;
    CItemDef* item = ((CSFlagObject*)flag)->itemDef;
    if (item->ammoType == FLAG_BLUE) {
        team = TEAM_BLUE;
        powerup = FLAG_BLUE;
        color = TeamToken("CTF_Blue");
        base = &g_pAssault_blue_flag_entity;
    } else if (item->ammoType == FLAG_RED) {
        team = TEAM_RED;
        powerup = FLAG_RED;
        color = TeamToken("Assault_Red");
        base = &g_pAssault_red_flag_entity;
    } else {
        g_pEngineHost->ErrorFormatted("assault_flagtouch(): unknown team\n");
    }
    if (team == other->playerState->persistent[1]) {
        sprintf(message, FormatSharedBuffer("%s \n", Localized(NameHandle("Assault_FlagReturnedBy", 0))),
                other->playerState->netName, color);
        ServerBroadcastFormattedPrint(&g_server, 1, 5, message);
        ServerSpawnTemporaryEventWithParameter(RETURN_FLAG, g_vectorOrigin, team)->serverFlags = SVF_BROADCAST;
        CtfInitializeTeamFlags(team);
    } else {
        ps->powerups[powerup] = 1000000;
        sprintf(message, FormatSharedBuffer("%s \n", Localized(NameHandle("Assault_FlagTaken", 0))),
                other->playerState->netName, color);
        ServerBroadcastFormattedPrint(&g_server, 1, 5, message);
        ServerCreateGlobalSoundEvent(-1, "teamplay/flagtake.wav", 0.9f);
        char* name = (*base)->className;
        *base = 0;
        while ((*base = FindNextEntityByStringField(*base, 0x8c, name)) != 0) {
            if (*base != flag && !((*base)->spawnFlags & DROPPED_ITEM)) break;
        }
    }
    g_pAssault_dropped_flag_entity = 0;
    flag->removedOrInvalid = 1;
}


void __cdecl AssaultSpawnDroppedFlag(CEntity* owner, CItemDef* item) {
    CEntity* flag = SpawnDroppedItemEntity(owner, item);
    if (!flag) return;
    CPlayerState* ps = owner->playerState;
    flag->touch = AssaultFlagTouch;
    flag->think = AssaultReturnFlag;
    g_pAssault_dropped_flag_entity = flag;
    if (owner->health <= 0 && g_nMeans_of_death == MOD_TRIGGER_HURT)
        flag->nextThinkTime = g_flServer_game_time + 1;
    else
        flag->nextThinkTime = g_flServer_game_time + 30;
    ps->powerups[FLAG_BLUE] = 0;
    ps->powerups[FLAG_RED] = 0;
}

CEntity* __cdecl CtfSelectTeamSpawnPoint(CEntity* player) {
    char* name;
    if (player->teamNumber == TEAM_BLUE) name = "info_player_team1";
    else if (player->teamNumber == TEAM_RED) name = "info_player_team2";
    else {
        if (player->className && !_stricmp(player->className, "bot") && player->entityType == 41)
            return 0;
        g_pEngineHost->PrintFormatted(3, "ctf_selectspawnpoint(): unknown team: %d (Use Blue team)\n",
                                      player->teamNumber);
        player->teamNumber = TEAM_BLUE;
        name = "info_player_team1";
    }
    // An unused spawn wins immediately, even before checking occupancy.
    CEntity *best = 0, *point = 0;
    float longest = 0;
    while ((point = FindNextEntityByStringField(point, 0x8c, name)) != 0) {
        if (!point->style) {
            best = point;
            break;
        }
        float elapsed = g_flServer_game_time - point->style;
        if (elapsed > longest && !CheckSpawnPointOccupied(point)) {
            best = point;
            longest = elapsed;
        }
    }
    if (!best) best = FindNextEntityByStringField(0, 0x8c, name);
    g_pCtf_spawn_point = best;
    if (!g_pCtf_spawn_point) {
        point = SelectFallbackPlayerSpawnPoint(1);
        if (point) return point;
        g_pEngineHost->ErrorFormatted("ctf_selectspawnpoint(): couldn't find spawn point\n");
    }
    g_pCtf_spawn_point->style = g_flServer_game_time;
    return g_pCtf_spawn_point;
}

void __cdecl CtfRestoreTeamFlagEntities(int team) {
    char* name;
    if (team == TEAM_BLUE) name = "team_CTF_blueflag";
    else if (team == TEAM_RED) name = "team_CTF_redflag";
    else return;

    CEntity* flag = 0;
    while ((flag = FindNextEntityByStringField(flag, 0x8c, name)) != 0) {
        if (flag->spawnFlags & DROPPED_ITEM) {
            flag->removedOrInvalid = 1;
            continue;
        }
        if (team == TEAM_BLUE) {
            name = "team_CTF_blueflag";
            g_pCtf_blue_flag_entity = flag;
        } else if (team == TEAM_RED) {
            name = "team_CTF_redflag";
            g_pCtf_red_flag_entity = flag;
        } else return;
        flag->serverFlags &= ~SVF_NOCLIENT;
        flag->solidType = 1;
        flag->LinkToWorld();
        flag->QueueEvent(&g_Ideal_ai_event_heap, 29, 0, 0.19f, 1, 0, 0, 4096, 2048);
    }
}

int __cdecl CtfHandleFlagPickupOrCaptureAlternate(CEntity* flag, CEntity* player) {
    char message[256];
    CPlayerState* ps = player->playerState;
    int team, otherTeam, powerup, otherPowerup;
    char *color, *otherColor;
    if (((CSFlagObject*)flag)->itemDef->ammoType == FLAG_BLUE) {
        team = TEAM_BLUE;
        otherTeam = TEAM_RED;
        powerup = FLAG_BLUE;
        otherPowerup = FLAG_RED;
        color = TeamToken("CTF_Blue");
        otherColor = TeamToken("CTF_Red");
    } else if (((CSFlagObject*)flag)->itemDef->ammoType == FLAG_RED) {
        team = TEAM_RED;
        otherTeam = TEAM_BLUE;
        powerup = FLAG_RED;
        otherPowerup = FLAG_BLUE;
        color = TeamToken("CTF_Red");
        otherColor = TeamToken("CTF_Blue");
    } else {
        g_pEngineHost->ErrorFormatted("ctf_flagpickup(): unknown team\n");
    }
    if (player->health < 1) return 0;
    if (team == player->playerState->persistent[1]) {
        if (ps->powerups[otherPowerup]) {
            ps->powerups[FLAG_BLUE] = 0;
            ps->powerups[FLAG_RED] = 0;
            player->powerups = 0;
            for (int i = 0; i < 16; ++i)
                if (ps->powerups[i]) player->powerups |= 1 << i;
            CtfRestoreTeamFlagEntities(otherTeam);
            if (team == TEAM_BLUE)
                g_cvar_sv_ScoreBlue.ConsoleVariableSetFloatValue(g_cvar_sv_ScoreBlue.numericValue + 1);
            else
                g_cvar_sv_ScoreRed.ConsoleVariableSetFloatValue(g_cvar_sv_ScoreRed.numericValue + 1);
            player->playerState->frags += 5;
            sprintf(message, FormatSharedBuffer("%s \n", FlagMessageText(NameHandle("CTF_FlagCaptured", 0))),
                    ps->netName, otherColor);
            ServerBroadcastFormattedPrint(&g_server, 1, 5, message);
            ServerSpawnTemporaryEventWithParameter(CAPTURE_FLAG, g_vectorOrigin, team)->serverFlags = SVF_BROADCAST;
        }
        return 0;
    }
    ps->powerups[powerup] = 1000000;
    flag->serverFlags |= SVF_NOCLIENT;
    flag->solidType = 0;
    sprintf(message, FormatSharedBuffer("%s \n", FlagMessageText(NameHandle("CTF_FlagTaken", 0))),
            player->playerState->netName, color);
    ServerBroadcastFormattedPrint(&g_server, 1, 5, message);
    ServerCreateGlobalSoundEvent(-1, "teamplay/flagtake.wav", 0.8f);
    return 1;
}

void __cdecl CtfReturnDroppedFlag(CEntity* flag) {
    char message[256];
    int team;
    char* color;
    CItemDef* item = ((CSFlagObject*)flag)->itemDef;
    if (item->ammoType == FLAG_BLUE) {
        team = TEAM_BLUE;
        color = TeamToken("CTF_Blue");
    } else if (item->ammoType == FLAG_RED) {
        team = TEAM_RED;
        color = TeamToken("CTF_Red");
    } else {
        g_pEngineHost->ErrorFormatted("ctf_flagreturn(): unknown team\n");
    }
    sprintf(message, FormatSharedBuffer("%s \n", Localized(NameHandle("CTF_FlagReturned", 0))), color);
    ServerBroadcastFormattedPrint(&g_server, 1, 5, message);
    ServerSpawnTemporaryEventWithParameter(RETURN_FLAG, g_vectorOrigin, team)->serverFlags = SVF_BROADCAST;
    CtfRestoreTeamFlagEntities(team);
    flag->removedOrInvalid = 1;
}

void __cdecl CtfHandleDroppedFlagTouch(CEntity* flag, CEntity* other, ShineCollisionPlane* plane, ShineCollisionSurface* surface) {
    if (surface && (surface->flags & 4) && plane->normal[2] != -1.0) {
        CtfReturnDroppedFlag(flag);
        return;
    }
    if (other && other->solidType == 4)
        flag->QueueEvent(&g_Ideal_ai_event_heap, 29, 4, 0.15f, 1, 0, 0, 1024, 256);
    // The following health check is unconditional, even after the null check above.
    if (other->health < 1) return;

    char message[256];
    CPlayerState* ps = other->playerState;
    int team, powerup;
    char* color;
    CEntity** base;
    CItemDef* item = ((CSFlagObject*)flag)->itemDef;
    if (item->ammoType == FLAG_BLUE) {
        team = TEAM_BLUE;
        powerup = FLAG_BLUE;
        color = TeamToken("CTF_Blue");
        base = &g_pCtf_blue_flag_entity;
    } else if (item->ammoType == FLAG_RED) {
        team = TEAM_RED;
        powerup = FLAG_RED;
        color = TeamToken("CTF_Red");
        base = &g_pCtf_red_flag_entity;
    } else {
        g_pEngineHost->ErrorFormatted("ctf_flagtouch(): unknown team\n");
    }
    if (team == other->playerState->persistent[1]) {
        sprintf(message, FormatSharedBuffer("%s \n", Localized(NameHandle("CTF_FlagReturnedBy", 0))),
                other->playerState->netName, color);
        ServerBroadcastFormattedPrint(&g_server, 1, 5, message);
        ServerSpawnTemporaryEventWithParameter(RETURN_FLAG, g_vectorOrigin, team)->serverFlags = SVF_BROADCAST;
        CtfRestoreTeamFlagEntities(team);
    } else {
        ps->powerups[powerup] = 1000000;
        sprintf(message, FormatSharedBuffer("%s \n", Localized(NameHandle("CTF_FlagTaken", 0))),
                other->playerState->netName, color);
        ServerBroadcastFormattedPrint(&g_server, 1, 5, message);
        ServerCreateGlobalSoundEvent(-1, "teamplay/flagtake.wav", 0.9f);
        char* name = (*base)->className;
        *base = 0;
        while ((*base = FindNextEntityByStringField(*base, 0x8c, name)) != 0) {
            if (*base != flag && !((*base)->spawnFlags & DROPPED_ITEM)) break;
        }
    }
    flag->removedOrInvalid = 1;
}


void __cdecl CtfSpawnDroppedFlag(CEntity* owner, CItemDef* item) {
    CEntity* flag = SpawnDroppedItemEntity(owner, item);
    if (!flag) return;
    CPlayerState* ps = owner->playerState;
    flag->touch = CtfHandleDroppedFlagTouch;
    flag->think = CtfReturnDroppedFlag;
    if (owner->health <= 0 && g_nMeans_of_death == MOD_TRIGGER_HURT)
        flag->nextThinkTime = g_flServer_game_time + 1;
    else
        flag->nextThinkTime = g_flServer_game_time + 30;
    ps->powerups[FLAG_BLUE] = 0;
    ps->powerups[FLAG_RED] = 0;
}

void __cdecl TeamControlPointThink(CEntity* scheduled) {
    float blue = 0, red = 0, total = 0;
    if (g_nServerScoreLimitHit || g_nServerTimeLimitHit || !g_pDom_cpoint_list_head) return;
    for (CEntity* point = g_pDom_cpoint_list_head; point; point = point->targetObject) {
        if (point->teamNumber == TEAM_BLUE) blue += 1.0;
        else if (point->teamNumber == TEAM_RED) red += 1.0;
        total += 1.0;
    }
    if (!total) return;
    // Losing every point leaves the existing deadline intact. A zero deadline
    // arms the timer without awarding the team a point.
    if (g_flDom_next_blue_score_time < g_flServer_game_time) {
        if (g_flDom_next_blue_score_time && blue) {
            g_cvar_sv_ScoreBlue.ConsoleVariableSetFloatValue(g_cvar_sv_ScoreBlue.GetInteger() + 1);
            g_flDom_next_blue_score_time = 0;
        }
        if (blue) g_flDom_next_blue_score_time = g_flServer_game_time + 2 * total / blue;
    }
    if (g_flDom_next_red_score_time < g_flServer_game_time) {
        if (g_flDom_next_red_score_time && red) {
            g_cvar_sv_ScoreRed.ConsoleVariableSetFloatValue(g_cvar_sv_ScoreRed.GetInteger() + 1);
            g_flDom_next_red_score_time = 0;
        }
        if (red) g_flDom_next_red_score_time = g_flServer_game_time + 2 * total / red;
    }
    scheduled->nextThinkTime = g_flServer_game_time + 0.1;
}

void __cdecl ResetDominationControlPoints() {
    g_pDom_cpoint_list_head = 0;
    g_flDom_next_blue_score_time = 0;
    g_flDom_next_red_score_time = 0;
    g_cvar_sv_DomStat.ConsoleVariableSetFloatValue(0);
    g_cvar_sv_DomPoints.ConsoleVariableSetFloatValue(0);
}

}

#ifndef SHINE_ENGINE_GAME_FLAGS_H
#define SHINE_ENGINE_GAME_FLAGS_H

#include "startup.h"
#include "entity_client.h"
#include "item_defs.h"
#include "item_spawn_flags.h"
#include "registration_targets.h"

extern CServer g_server;
extern float g_vectorOrigin[3];

extern "C" {
extern ShineEngineHost* g_pEngineHost;
extern CWorldEventHeap g_Ideal_ai_event_heap;
extern float g_flServer_game_time;
extern int g_nMeans_of_death, g_nServerScoreLimitHit, g_nServerTimeLimitHit;
extern NetworkCvar g_cvar_sv_ScoreRed, g_cvar_sv_ScoreBlue, g_cvar_sv_DomStat, g_cvar_sv_DomPoints;
extern CEntity *g_pAssault_blue_flag_entity, *g_pAssault_red_flag_entity, *g_pAssault_dropped_flag_entity;
extern int g_nAssault_blue_flag_item_index, g_nAssault_red_flag_item_index;
extern CEntity *g_pCtf_blue_flag_entity, *g_pCtf_red_flag_entity, *g_pCtf_spawn_point;
extern CEntity* g_pDom_cpoint_list_head;
extern float g_flDom_next_blue_score_time, g_flDom_next_red_score_time;
extern char g_szLocalizationTokenRing[16][64];
extern unsigned g_nLocalizationTokenCursor;

char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
char* __cdecl FormatSharedBuffer(char*, ...);
void __cdecl ServerBroadcastFormattedPrint(CServer*, int, int, const char*, ...);
void __cdecl ServerCreateGlobalSoundEvent(int, char*, float);
CEntity* __cdecl ServerSpawnTemporaryEventWithParameter(int, float*, int);
CEntity* __cdecl SpawnDroppedItemEntity(CEntity*, CItemDef*);
CEntity* __cdecl FindNextEntityByStringField(CEntity*, int, char*);
CEntity* __cdecl SelectFallbackPlayerSpawnPoint(int);
int __cdecl CheckSpawnPointOccupied(CEntity*);
}

enum {
    TEAM_BLUE = 1, TEAM_RED = 2,
    FLAG_BLUE = 2, FLAG_RED = 3,
    SVF_NOCLIENT = 1, SVF_BROADCAST = 0x20,
    MOD_TRIGGER_HURT = 23, RETURN_FLAG = 0x54, CAPTURE_FLAG = 0x55
};

struct FlagLocalizedText {
    int fields00[3];
    const char* text;
};

static inline const char* Localized(const NameHandle& name) {
    FlagLocalizedText* entry;
    if (name.index < Localization::overrides.count &&
        (entry = ((FlagLocalizedText**)Localization::overrides.data)[name.index]) != 0)
        return entry->text;
    return name.Text();
}

static inline char* TeamToken(const char* key) {
    unsigned index = g_nLocalizationTokenCursor & 15;
    g_szLocalizationTokenRing[index][0] = '$';
    strcpy(&g_szLocalizationTokenRing[index][1], key);
    strcat(g_szLocalizationTokenRing[index], "$");
    ++g_nLocalizationTokenCursor;
    return g_szLocalizationTokenRing[index];
}

#endif

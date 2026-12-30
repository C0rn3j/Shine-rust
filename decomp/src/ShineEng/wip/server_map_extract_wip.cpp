#include "startup.h"
#include "rules_profile.h"
#include "network_schedule.h"
#include "server_movement.h"
#include "console_variables.h"
#include "loading_text.h"
#include "guard.h"

extern "C" {
CEntity* __cdecl ServerAllocateGenericIndexedObject();
extern float g_flServer_game_time, *g_entityFreeTimes;
extern int g_allowMapCvarOverrides;
extern float g_eyeOrigin[3], g_eyeAngles[3];
extern EngineSlvBspCollisionFields* g_worldBsp;
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl rand();
char* __cdecl strcpy(char*, const char*);
void* __cdecl memset(void*, int, unsigned);
}

static inline void ReleaseMapEntity(CEntity* entity) {
    int number = entity->number;
    entity->ServerDestroyIndexedObject();
    g_entityFreeTimes[number] = g_flServer_game_time - 2.1;
}

static __forceinline int ReadMapEntity(CSObjectParser& parser, char* volatile& text, CEntity*& entity) {
    char* current = text;
    if (current) {
        entity = ServerAllocateGenericIndexedObject();
        parser.Reset();
        text = parser.Parse(current);
        entity->ApplyMapKeyValuePairs(&parser);
        return 1;
    }
    return 0;
}

void ServerExtractMapNameAndIntermissionSpawn(char* mapName) {
    CEntity* spawns[4][8];
    int counts[4];
    int total = 0;
    mapName[0] = 0;
    memset(spawns, 0, sizeof(spawns));
    char* volatile text = g_worldBsp->entityText;
    int types = 0;
    memset(counts, 0, sizeof(counts));
    int found = 0;
    g_allowMapCvarOverrides = 0;
    CSObjectParser parser;
    CEntity* entity;
    while (ReadMapEntity(parser, text, entity)) {
        if (entity->className && !_stricmp(entity->className, "worldspawn")) {
            if (entity->message)
                strcpy(mapName, entity->message);
            found |= 1;
            ReleaseMapEntity(entity);
        } else if (entity->className && !_stricmp(entity->className, "info_player_intermission")) {
            if (counts[0] < 8) {
                spawns[0][counts[0]++] = entity;
                types |= 1;
                ++total;
            }
        } else if (entity->className && !_stricmp(entity->className, "info_player_start")) {
            if (counts[1] < 8) {
                spawns[1][counts[1]++] = entity;
                types |= 2;
                ++total;
            }
        } else if (entity->className && !_stricmp(entity->className, "info_player_deathmatch")) {
            if (counts[2] < 8) {
                spawns[2][counts[2]++] = entity;
                types |= 4;
                ++total;
            }
        } else if (entity->className && (!_stricmp(entity->className, "info_player_team1") ||
                                         !_stricmp(entity->className, "info_player_team2"))) {
            if (counts[3] < 8) {
                spawns[3][counts[3]++] = entity;
                types |= 8;
                ++total;
            }
        } else {
            ReleaseMapEntity(entity);
        }
    }
    if (!total) {
        g_eyeOrigin[0] = g_eyeOrigin[1] = g_eyeOrigin[2] = 0;
        g_eyeAngles[0] = g_eyeAngles[1] = g_eyeAngles[2] = 0;
    } else {
        int selected = rand() % total;
        int index = 0;
        for (int i = 0; i < 4; ++i) {
            for (int j = 0; j < counts[i]; ++j) {
                if (selected == index) {
                    CEntity* entity = spawns[i][j];
                    g_eyeOrigin[0] = entity->origin[0];
                    g_eyeOrigin[1] = entity->origin[1];
                    g_eyeOrigin[2] = entity->origin[2];
                    g_eyeAngles[0] = entity->angles[0];
                    g_eyeAngles[1] = entity->angles[1];
                    g_eyeAngles[2] = entity->angles[2];
                }
                ++index;
                ReleaseMapEntity(spawns[i][j]);
            }
        }
    }
    if (!*mapName)
        strcpy(mapName, "No Name");
    g_allowMapCvarOverrides = 1;
}

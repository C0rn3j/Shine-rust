#ifndef SHINE_SERVER_SERVICES_H
#define SHINE_SERVER_SERVICES_H

struct CEntity;
struct ServerGameServices {
    char* ResolveEntityModelOrInlineName(char*);
    int ServerFindOrPrecacheSoundIndex(char*);
    void ServerPrecacheSound(char*);
    void ServerPrecacheModel(char*);
    bool ServerObjectHashContainsPointer(CEntity*);
    int ServerAllocateObjectIndex();
    CEntity* ServerCreateAndLinkObjectByClassName(char*);
    int GameRulesGetCurrentType();
    void PlaySound(CEntity*, int, const char*, int, float);
};

extern "C" ServerGameServices g_serverServices;

struct SpawnEntry {
    char* name;
    void (__cdecl* spawn)(CEntity*);
};
extern "C" SpawnEntry g_spawnTable[];

#endif

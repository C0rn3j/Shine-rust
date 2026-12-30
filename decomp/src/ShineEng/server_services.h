#ifndef SHINE_SERVER_SERVICES_H
#define SHINE_SERVER_SERVICES_H

struct CEntity;
struct IdealRuleSettings {
    char field00[0x50];
    int tactical;
};
struct IdealServerRules {
    int gameType;
    char field04[0x48 - 4];
    IdealRuleSettings* settings;
};
extern IdealServerRules* g_pServer_game_rules;

struct ServerGameServices {
    char* ResolveEntityModelOrInlineName(char*);
    int ServerFindOrPrecacheSoundIndex(char*);
    void ServerPrecacheSound(char*);
    void ServerPrecacheModel(char*);
    bool ServerObjectHashContainsPointer(CEntity*);
    int ServerFindOrPrecacheModelIndex(char*);
    void ServerPrecacheEffector(char*, unsigned);
    int ServerFindPrecachedEffectorIndex(char*);
    int ServerAllocateObjectIndex();
    CEntity* ServerCreateAndLinkObjectByClassName(char*);
    CEntity* ServerCreateAndLinkObjectByType(int, int, int);
    CEntity* ServerCreateAndLinkObjectByNameAndType(char*, int, int);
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

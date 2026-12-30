#ifndef SHINE_SERVER_SERVICES_H
#define SHINE_SERVER_SERVICES_H

struct CEntity;
struct ServerGameServices {
    char* ResolveEntityModelOrInlineName(char*);
    int ServerFindOrPrecacheSoundIndex(char*);
    void ServerPrecacheSound(char*);
    int ServerAllocateObjectIndex();
    CEntity* ServerCreateAndLinkObjectByClassName(char*);
    int GameRulesGetCurrentType();
    void PlaySound(CEntity*, int, const char*, int, float);
};

extern "C" ServerGameServices g_serverServices;

#endif

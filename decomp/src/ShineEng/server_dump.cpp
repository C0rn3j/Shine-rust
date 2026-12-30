#include "startup.h"
#include "class_metadata.h"
#include "path_host.h"
#include "rules_profile.h"
#include "player_move.h"
#include "network_schedule.h"
#include "client_effects.h"

extern CommandEntry* g_commandList;
extern ShineNamedCallbackNode* g_namedCallbacks;
void __cdecl DumpIdealObjectTemplatesToDir(char*);
extern "C" {
extern char g_szEmptyString[];
extern float g_flServer_game_time;
extern ShineSizeBuffer g_entityStrings;
extern int g_numPatchPlanes, g_numPatchFacets;
_iobuf* g_pServerDumpFile;
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
unsigned __cdecl strlen(const char*);
void* __cdecl memset(void*, int, unsigned);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl _mkdir(const char*);
__declspec(dllimport) char* __cdecl _strtime(char*);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);
__declspec(dllimport) int __cdecl fflush(_iobuf*);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
extern CvarLink g_registeredCvars;
}

static inline unsigned ObjectHash(unsigned value) {
    unsigned sum = value & 255;
    value >>= 8;
    sum += value & 255;
    value >>= 8;
    sum += value & 255;
    value >>= 8;
    sum += value;
    return sum & 255;
}

static inline ShineEntityFactory* Factory(ShineIntrusiveLink* link) {
    return (ShineEntityFactory*)((char*)link - 24);
}

typedef CShineObject* (__cdecl* CreateServerObject)(const char*, int, int);

void CServer::ServerWriteDiagnosticDumps(char* directory) {
    if (!directory) return;
    char path[1024], time[256], name[256], params[256];
    g_pRealShineApp->BuildPath("CServer.dump", directory, path);
    g_pServerDumpFile = fopen(path, "w");
    if (!g_pServerDumpFile) return;
    fprintf(g_pServerDumpFile, "        \xf1\xee\xf1\xf2\xee\xff\xed\xe8\xe5 \xf1\xe5\xf0\xe2\xe5\xf0\xe0\n");
    fprintf(g_pServerDumpFile, "-----------------------------------\n");
    _strtime(time);
    fprintf(g_pServerDumpFile, "time - %s; hosttime = %7.2f\n", time, g_flServer_game_time);
    fprintf(g_pServerDumpFile, "      CServer size = %i\n", sizeof(CServer));
    int total = objectCapacity * sizeof(CEntity*) + freeTimeCapacity * sizeof(float)
              + freeIndices.capacity * sizeof(int);
    fprintf(g_pServerDumpFile, " Server Arrays size = %i\n", total);
    int objectBytes = 0;
    for (int i = 0; i < edictCount; ++i)
        if (objectTable[i]) objectBytes += objectTable[i]->GetClassSize();
    fprintf(g_pServerDumpFile, "       Objects size = %i\n", objectBytes);
    CWorldEventHeap* heap = &events;
    fprintf(g_pServerDumpFile, "    Event_Heap size = %i\n", heap->GetClassSize());
    total += sizeof(CServer) + objectBytes + heap->GetClassSize();
    fprintf(g_pServerDumpFile, " total CServer size = %i\n", total);
    fprintf(g_pServerDumpFile, "  global_id_counter = %i\n", nextUniqueId);
    fprintf(g_pServerDumpFile, " SServerStatic size = %i\n", sizeof(RuleWorldState));
    fprintf(g_pServerDumpFile, " CServerPhysic size = %i\n", 1);
    fprintf(g_pServerDumpFile, "  CServerWorld size = %i\n", sizeof(CWorld));
    fprintf(g_pServerDumpFile, " CServerPlayer size = %i\n", 1);
    fprintf(g_pServerDumpFile, "active   = %i\n", serverActive);
    fprintf(g_pServerDumpFile, "paused   = %i\n", paused);
    fprintf(g_pServerDumpFile, "loadgame = %i\n", loadingSave);
    fprintf(g_pServerDumpFile, "mLeaf    = %i\n", leaf);
    fprintf(g_pServerDumpFile, "mTime    = %f\n", matchTime);
    fprintf(g_pServerDumpFile, "mIntermissionQueued = %f\n", intermissionQueuedTime);
    fprintf(g_pServerDumpFile, "mIntermissionTime   = %f\n", intermissionTime);
    fprintf(g_pServerDumpFile, "mbReadyToExit = %i\n", readyToExit);
    fprintf(g_pServerDumpFile, "mExitTime     = %f\n", exitTime);
    fprintf(g_pServerDumpFile, "serverId  = %i\n", serverId);
    fprintf(g_pServerDumpFile, "serverId1 = %i\n", serverId1);
    fprintf(g_pServerDumpFile, "lastcheck = %i\n", lastCheck);
    fprintf(g_pServerDumpFile, "   lastchecktime = %f\n", (float)lastCheckTime);
    fprintf(g_pServerDumpFile, "           mName = %s\n", mapName);
    fprintf(g_pServerDumpFile, "lightstyles size = %i\n", sizeof(lightStyles));
    fprintf(g_pServerDumpFile, "num_objects = %i\n", edictCount);
    fprintf(g_pServerDumpFile, "max_objects = %i\n", maxEdicts);
    fprintf(g_pServerDumpFile, "datagram_buf size = %i\n", sizeof(frameStorage));
    fprintf(g_pServerDumpFile, "reliable_datagram_buf size = %i\n", sizeof(reliableStorage));
    fprintf(g_pServerDumpFile, "\ngBufStr.cursize = %i; gBufStr.maxsize = %i;\n\n",
            g_entityStrings.used, g_entityStrings.capacity);
    int column = 0;
    for (i = 0; i < g_entityStrings.used; ) {
        int length = strlen((char*)g_entityStrings.data + i);
        if (column && column + length + 2 > 79) {
            fprintf(g_pServerDumpFile, "\n");
            column = length + 2;
        } else column += length + 2;
        fprintf(g_pServerDumpFile, "%s  ", g_entityStrings.data + i);
        while (g_entityStrings.data[i] && i < g_entityStrings.used) ++i;
        while (!g_entityStrings.data[i] && i < g_entityStrings.used) ++i;
    }

    fprintf(g_pServerDumpFile, "\n\n______________\n");
    int objects = 0, lights = 0;
    for (i = 0; i < edictCount; ++i) {
        CEntity* ent = objectTable[i];
        if (!ent) continue;
        ++objects;
        if (ent->removedOrInvalid) fprintf(g_pServerDumpFile, "FREE! ");
        if (ent->className) {
            fprintf(g_pServerDumpFile, "%25s", ent->className);
            if (!_stricmp(ent->className, "light")) ++lights;
        } else fprintf(g_pServerDumpFile, "                         ");
        fprintf(g_pServerDumpFile, "(%3i/%3i); ", ent->entityType, ent->spawnParam);
        fprintf(g_pServerDumpFile, "org=(%4.0f, %4.0f, %4.0f); ",
                ent->origin[0], ent->origin[1], ent->origin[2]);
        if (ent->playerState && ent->playerState->netName)
            fprintf(g_pServerDumpFile, "(%8s); ", ent->playerState->netName);
        fprintf(g_pServerDumpFile, "ID=%3i; Num=%3i; size=%i\n",
                ent->uniqueId, ent->number, ent->GetClassSize());
    }
    fprintf(g_pServerDumpFile, "NObjects = %i\n", objects);
    fprintf(g_pServerDumpFile, "NLights  = %i\n", lights);
    fprintf(g_pServerDumpFile, "           CClient size - %i bytes\n", sizeof(ClientRuntime));
    fprintf(g_pServerDumpFile, "       CClientGame size - %i bytes\n", sizeof(CClientGame));
    fprintf(g_pServerDumpFile, "              CCmd size - %i bytes\n", sizeof(CCommandBuffer));
    fprintf(g_pServerDumpFile, "        CCurvWorld size - %i bytes\n", 0x48);
    fprintf(g_pServerDumpFile, "   static in CCurvWorld - %i\n", 0x5c000);
    fprintf(g_pServerDumpFile, "gcCurvWorld.mNumPatchPlanes = %i (%i MAX)\n", g_numPatchPlanes, 2048);
    fprintf(g_pServerDumpFile, "gcCurvWorld.mNumPatchFacets = %i (%i MAX)\n", g_numPatchFacets, 1024);
    fprintf(g_pServerDumpFile, "CEngProfileManager size - %i bytes\n", 1);
    fprintf(g_pServerDumpFile, "           SWeapon size - %i bytes, * MAX_WEAPONS - %i\n",
            sizeof(WeaponMedia), sizeof(WeaponMedia) * 16);
    fprintf(g_pServerDumpFile, "              CNet size - %i bytes\n", sizeof(CNetworkSubsystem));
    fprintf(g_pServerDumpFile, "       CPlayerMove size - %i bytes\n", sizeof(CPlayerMoveLocals));
    fprintf(g_pServerDumpFile, "          CProgram size - %i bytes\n", 1);
    fprintf(g_pServerDumpFile, "           CScreen size - %i bytes\n", 0x1c);
    fprintf(g_pServerDumpFile, "            CSound size - %i bytes\n", 0x50);
    fprintf(g_pServerDumpFile, "    CStringManager size - %i bytes\n", 1);
    fprintf(g_pServerDumpFile, "            CWorld size - %i bytes\n", sizeof(CWorldCollision));
    fprintf(g_pServerDumpFile, "       CLightStyle size - %i bytes, *MAX_LIGHTSTYLES - %i\n",
            sizeof(CLightStyle), sizeof(CLightStyle) * 256);
    fprintf(g_pServerDumpFile, "       CScoreBoard size - %i bytes, *16 - %i\n", 0x11c, 0x11c * 16);
    fprintf(g_pServerDumpFile, "          SRefView size - %i bytes\n", 0xc0);
    fprintf(g_pServerDumpFile, "        SPrGlobals size - %i bytes\n", 0x17c);
    fprintf(g_pServerDumpFile, "           SPushed size - %i bytes, *MAX_COBJECTS - %i\n", 32, 32 * 1024);
    int counts[256];
    memset(counts, 0, sizeof(counts));
    if (edictCount > 0) {
        CEntity** slot = objectTable;
        for (i = edictCount; i > 0; --i, ++slot) {
            if (*slot) {
                int index = ObjectHash((unsigned)*slot);
                ++counts[index];
            }
        }
    }
    fprintf(g_pServerDumpFile, "___Server objects HashResults___\n");
    for (i = 0; i < 16; ++i) {
        fprintf(g_pServerDumpFile, "\n");
        for (int j = 0; j < 16; ++j) fprintf(g_pServerDumpFile, "%3i ", counts[i * 16 + j]);
    }

    fprintf(g_pServerDumpFile, "\nCVars...\n");
    i = 1;
    CvarLink* link = g_registeredCvars.next;
    while (link != &g_registeredCvars) {
        NetworkCvar* var = (NetworkCvar*)(link - 3);
        link = link->next;
        fprintf(g_pServerDumpFile, "%3i) ", i);
        fprintf(g_pServerDumpFile, "\"%15s\"; ", var->name);
        fprintf(g_pServerDumpFile, "mDefString=\"%5s\"; ", var->defaultValue);
        fprintf(g_pServerDumpFile, "mValue=%7.2f; ", var->numericValue);
        fprintf(g_pServerDumpFile, "mIValue=%5i; ", var->integerValue);
        fprintf(g_pServerDumpFile, "mString=\"%5s\"\n", var->stringValue);
        ++i;
    }
    i = 1;
    fprintf(g_pServerDumpFile, "\nConsole Commands...\n");
    for (CommandEntry* cmd = g_commandList; cmd; cmd = cmd->next, ++i) {
        fprintf(g_pServerDumpFile, "%3i) ", i);
        fprintf(g_pServerDumpFile, "\"%15s\"\n", cmd->name);
    }
    fprintf(g_pServerDumpFile, "\nRegistered objects functions...\n");
    i = 1;
    for (ShineNamedCallbackNode* node = g_namedCallbacks; node; node = node->next, ++i)
        fprintf(g_pServerDumpFile, "%3i) \"%s\"\n", i, node->name);
    fprintf(g_pServerDumpFile, "____Registered classes of server objects___\n\n");
    i = 1;
    int bucket = 0;
    ShineIntrusiveLink* head;
    for (bucket = 0; bucket < 256; ++bucket) {
        head = &ServerFactories::registry.nameBuckets[bucket];
        for (ShineIntrusiveLink* p = head->next; p != head; p = p->next) {
            ShineEntityFactory* factory = Factory(p);
            if (factory->name) {
                const char* type = "UNKNOWN";
                if (factory->hierarchy) type = factory->hierarchy->name;
                fprintf(g_pServerDumpFile, "%3i) %-25s (%3i) %s\n", i, factory->name, bucket, type);
                ++i;
            }
        }
    }
    fflush(g_pServerDumpFile);
    fclose(g_pServerDumpFile);

    g_pRealShineApp->BuildPath("AI_XData.classes", directory, path);
    g_pServerDumpFile = fopen(path, "w");
    fprintf(g_pServerDumpFile, "____Registered XData classes___\n\n");
    for (bucket = 0; bucket < 256; ++bucket) {
        head = &CIdealExtendedDataMetadata::registry.nameBuckets[bucket];
        for (ShineIntrusiveLink* p = head->next; p != head; p = p->next) {
            ShineEntityFactory* factory = Factory(p);
            if (factory->name) fprintf(g_pServerDumpFile, "%s\n", factory->name);
        }
    }
    fflush(g_pServerDumpFile);
    fclose(g_pServerDumpFile);
    g_pRealShineApp->BuildPath("Classes.tree", directory, path);
    g_pServerDumpFile = fopen(path, "w");
    CShineObjectMetadata::node.PrintTree(g_pServerDumpFile, g_szEmptyString);
    fflush(g_pServerDumpFile);
    fclose(g_pServerDumpFile);

    i = 1;
    strcpy(params, directory);
    strcat(params, "/params");
    if (_mkdir(params)) return;
    for (bucket = 0; bucket < 256; ++bucket) {
        head = &ServerFactories::registry.nameBuckets[bucket];
        for (ShineIntrusiveLink* p = head->next; p != head; p = p->next) {
            ShineEntityFactory* factory = Factory(p);
            if (!factory->name) continue;
            sprintf(name, "%s(%i).params", factory->name, i);
            g_pRealShineApp->BuildPath(name, params, path);
            g_pServerDumpFile = fopen(path, "w");
            if (g_pServerDumpFile) {
                fprintf(g_pServerDumpFile, "list of possible parameters for object with classname = %s\n",
                        factory->name);
                fprintf(g_pServerDumpFile, "ObjectType = %3i, ObjectSubType = %3i\n",
                        factory->entityType, factory->spawnParam);
                fprintf(g_pServerDumpFile, "Internal class name = %s\n", factory->hierarchy->name);
                fprintf(g_pServerDumpFile, "___________________________________\n");
                CShineObject* object = ((CreateServerObject)factory->create)(
                    factory->name, factory->entityType, factory->spawnParam);
                if (object) {
                    object->PrintFieldDescriptors(g_pServerDumpFile);
                    delete object;
                }
                fflush(g_pServerDumpFile);
                fclose(g_pServerDumpFile);
            }
            ++i;
        }
    }
    DumpIdealObjectTemplatesToDir(directory);
    g_pRealShineApp->BuildPath("AI_Functs.list", directory, path);
    g_pServerDumpFile = fopen(path, "w");
    fprintf(g_pServerDumpFile, "____Registered AI functions___\n\n");
    i = 1;
    for (bucket = 0; bucket < 256; ++bucket) {
        head = &CIdeal_AI_WorldMetadata::registry.buckets[bucket];
        for (ShineIntrusiveLink* p = head->next; p != head; p = p->next) {
            ShineAiCallbackRegistration* reg = (ShineAiCallbackRegistration*)((char*)p - 16);
            if (reg->name) {
                fprintf(g_pServerDumpFile, "%3i) %35s (%3i); %2i %2i\n", i, reg->name,
                        bucket, reg->objectType, reg->procedureType);
                ++i;
            }
        }
    }
    fflush(g_pServerDumpFile);
    fclose(g_pServerDumpFile);
}

#include "entity_client.h"
#include "startup.h"
#include "registration_targets.h"

extern "C" {
extern float g_flServer_game_time;
extern ShineTypedFieldDescriptor botFields[];
extern int g_nBotHullRadius, g_nBotHullMinZ;
extern ShineEngineHost* g_pEngineHost;
extern int (__cdecl* g_pfnBot_spawn_callback)(CEntity*, int);
void __cdecl ResetPlayerStateOnRespawn(CPlayerState*);
void __cdecl ProcessPlayerEntityDamageAndPhysics(CEntity*);
__declspec(dllimport) int __cdecl rand();
__declspec(dllimport) int __cdecl _mkdir(const char*);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
void* __cdecl memset(void*, int, unsigned);
}
#pragma intrinsic(strcpy, strcat, memset)

struct ClientMovementProcessor {
    void ServerProcessClientMoveCommand(CEntity*, CUserCmd*);
};
extern ClientMovementProcessor g_clientMovementProcessor;
extern ShineIntrusiveLink g_botList;
ShineTypedFieldDescriptor g_botAiFields[] = {
    {"aifile", 0x2fb0, 3}, {0, 0, 41}
};
ShineTypedFieldDescriptor g_botSaveFields[] = {
    {"ThinModel", 0x508, 0}, {"LowModel", 0x50c, 0}, {"skill_string", 0x510, 3},
    {"BotCmd.serverTime", 0x514, 2}, {"BotCmd.viewangles", 0x518, 17},
    {"BotCmd.forwardmove", 0x51e, 19}, {"BotCmd.sidemove", 0x51f, 19},
    {"BotCmd.upmove", 0x520, 19}, {"BotCmd.buttons", 0x522, 18},
    {"AI_World_mapfile_name", 0x2fb0, 3}, {0, 0, 41}
};

void CSVPIdealBotObject::WriteFields(void* writer) {
    CSBotObject::WriteFields(writer);
    WriteFieldTable((_iobuf*)writer, g_botSaveFields, 0);
}

int CSVPIdealBotObject::ReadFields(char* key, char* value) {
    if (!FindCaseInsensitiveEntry(key, value, g_botSaveFields, 0)) return 0;
    return CSBotObject::ReadFields(key, value);
}

void CSVPIdealBotObject::ResolveSavedFields() {
    ServerObjectResolveSavedObjectIdFields(g_botSaveFields);
    CSBotObject::ResolveSavedFields();
}

CSVPIdealBotObject::CSVPIdealBotObject() {
    hullRadius = hullMinZ = 0;
    aiFile = 0;
    skillDigits = "99999";
    world.owner = this;
    world.inputOwner = this;
}

int CSVPIdealBotObject::ParseKeyValue(char* key, char* value) {
    if (!key || !value) return 0;
    if (!FindCaseInsensitiveEntry(key, value, g_botAiFields, 0)) return 0;
    if (!FindCaseInsensitiveEntry(key, value, botFields, 0)) return 0;
    return CEntity::ParseKeyValue(key, value);
}

void CSVPIdealBotObject::PrintFieldDescriptors(_iobuf* file) {
    if (file) {
        PrintTypedFieldDescriptors(file, g_botAiFields);
        PrintTypedFieldDescriptors(file, botFields);
        CEntity::PrintFieldDescriptors(file);
    }
}

CSVPIdealBotObject::~CSVPIdealBotObject() {
    botLink.Unlink();
    botLink.Reset();
}

void CSVPIdealBotObject::OnSpawn() {
    tempEventType = 2;
    playerState->clientEntityIndex = number;
    if (target) {
        strncpy(playerState->netName, target, 127);
        playerState->netName[127] = 0;
        target = 0;
    } else {
        strcpy(playerState->netName, BotChooseRandomUnusedName());
    }
    inWater = 0;
    playerState->viewHeight = 48;
    health = 100;
    maxHealth = 100;
    playerState->frags = 0;
    enemy = 0;
    playerState->stats[7] = 1;
    weapon = 0;
    memset(playerState->ammo, 0, sizeof(playerState->ammo));
    playerState->ammo[3] = 25;
    playerState->stats[4] = 50;
    if (!teamNumber) teamNumber = 2;
    touchDebounceTime = 2;
    nextThinkTime = g_flServer_game_time + (rand() & 32767) * (1.0f / 32767) * 0.1;
    nextThinkTime += 0.1;
    flags |= 0x4000;
    className = "bot";
    solidType = 3;
    mass = 100;
    // The generic death callback has two trailing arguments unused by PlayerDie.
    die = (void (__cdecl*)(void*, void*, void*, void*, void*))PlayerDie;
    LinkToWorld();
    botLink.InsertAfter(&g_botList);
    if (aiFile) {
        world.owner = this;
        world.inputOwner = this;
        world.InitializeBotIdealWorldSession();
        world.aiFile = aiFile;
        world.LoadBotIdealScriptFile(0);
    }
    movementType = 17;
    playerState->viewAngles[0] = playerState->viewAngles[1] = playerState->viewAngles[2] = 0;
    clipMask = 0x2010103;
    if (!teamNumber) teamNumber = 3;
    takeDamage = 2;
    ResetPlayerStateOnRespawn(playerState);
    if (g_pfnBot_spawn_callback && !g_pfnBot_spawn_callback(this, 0)) {
        g_pEngineHost->PrintFormatted(3, "Error! Bot not spawned: PutClientObjInServer returned illegal value!\n");
        removedOrInvalid = 1;
    }
    nextThinkTime = g_flServer_game_time + 0.1;
}

// Slot +0xc0 processes the command prepared by the embedded ideal world.
void CSVPIdealBotObject::UpdateEntityTimedThink() {
    if (!movementType) return;
    if (hullRadius) g_nBotHullRadius = hullRadius;
    if (hullMinZ) g_nBotHullMinZ = hullMinZ;
    command.serverTime = g_flServer_game_time;
    g_clientMovementProcessor.ServerProcessClientMoveCommand(this, &command);
    g_nBotHullRadius = 0;
    g_nBotHullMinZ = 0;
}

void CSVPIdealBotObject::SlotAc() {
    UpdateEntityTimedThink();
}

void CSVPIdealBotObject::OnThink() {
    if (aiFile) {
        world.ThinkIdealWorldFrame();
        playerState->latchedWeaponButtons = ~playerState->oldWeaponButtons & playerState->weaponButtons;
        playerState->oldWeaponButtons &= playerState->weaponButtons;
    }
    ProcessPlayerEntityDamageAndPhysics(this);
    nextThinkTime = g_flServer_game_time + 0.1;
}

int CSVPIdealBotObject::GetClassSize() {
    return (world.*world.methods->getMemorySize)() + sizeof(*this) - sizeof(world);
}

int CSVPIdealBotObject::Slot60(int type, int subtype, int lifetime, int brightness, int flags, int option) {
    return (int)QueueEvent(&world.eventHeap, type, subtype, *(float*)&lifetime,
                           *(float*)&brightness, flags, option, 1024, 256);
}

unsigned char CSVPIdealBotObject::Slot20(int directory) {
    if (aiFile) {
        char name[32], path[1024];
        sprintf(name, "/AI%i", number);
        strcpy(path, (char*)directory);
        strcat(path, name);
        if (_mkdir(path) != 2) world.SaveIdealObjectsMapFile(path);
    }
    return 1;
}

void CSVPIdealBotObject::Slot18(int directory) {
    botLink.InsertAfter(&g_botList);
    world.owner = this;
    world.inputOwner = this;
    if (aiFile) {
        char name[32], path[1024];
        sprintf(name, "/AI%i", number);
        strcpy(path, (char*)directory);
        strcat(path, name);
        world.LoadIdealObjectsMapFile(path);
    }
}

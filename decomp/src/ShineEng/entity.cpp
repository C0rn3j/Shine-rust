#include "factories/entity.h"

extern "C" void* __cdecl memset(void*, int, unsigned);
#pragma intrinsic(memset)

static inline void ClearVector(float v[3]) {
    v[0] = v[1] = v[2] = 0;
}

// 1005ba90. Four link constructors run before the body. The area link
// starts detached, while the other three are circular list heads.
CEntity::CEntity() {
    list.Reset();
    thinkFunctionId = 0;
    lastTeleportTime = 0;
    teamNumber = 0;
    team = 0;
    style = 0;
    enemy = 0;
    touchDebounceTime = 0;
    nextThinkTime = 0;
    targetName = 0;
    targetObject = 0;
    backTargetObject = 0;
    spawnFlags = 0;
    flags = 0;
    health = 0;
    owner = 0;
    movementType = 0;
    solidType = 0;
    speed = 0;
    className = 0;
    target = 0;
    takeDamage = 0;
    maxHealth = 0;
    clipMask = 0;
    ClearVector(origin);
    ClearVector(velocity);
    ClearVector(angularVelocity);
    ClearVector(angles);
    ClearVector(absMin);
    ClearVector(absMax);
    ClearVector(mins);
    ClearVector(maxs);
    ClearVector(savedOrigin);
    ClearVector(savedAngles);
    mass = 0;
    groundEntity = 0;
    gibHealth = 0;
    clefName = 0;
    activator = 0;
    message = 0;
    radius = 0;
    touch = 0;
    use = 0;
    think = 0;
    blocked = 0;
    pain = 0;
    die = 0;
    damage = 0;
    inWater = 0;
    waterContents = 0;
    entityType = 0;
    spawnParam = 0;
    bleedDropTimer = 0;
    for (int i = 0; i < 4; ++i) {
        hitDamage[i] = 0;
        hitTimer[i] = 0;
        hitBleed[i] = 0;
    }
    cargoOrigin[0] = cargoOrigin[1] = cargoOrigin[2] = 0;
    cargoAngles[0] = cargoAngles[1] = cargoAngles[2] = 0;
    children.Reset();
    attachment.Reset();
    unknown408 = 0;
    unknown414 = 0;
    unknown454 = 0;
    freeOnEventExpire = 0;
    removedOrInvalid = 0;
    linkCount = 0;
    area.prev = area.next = 0;
    clusterCount = 0;
    for (int j = 0; j < 16; ++j)
        clusters[j] = 0;
    headNode = 0;
    areaNumber = areaNumber2 = 0;
    memset(&number, 0, 0xb0);  // Snapshot state: number through powerups.
    memset(&model, 0, 0x1b4);  // Model state through the bone overrides.
    serverFlags = 0;
    freeTime = 0;
    client = 0;
    playerState = 0;
    hasAttachedChildren = 0;
    deadFlag = 0;
    currentWaypoint = 0;
    waypointEnvironment = 0;
}

CEntity::~CEntity() {}

void CEntity::InvokeDie(void* a, void* b, void* c, void* d, void* e) {
    if (die)
        die(a, b, c, d, e);
}

void CEntity::InvokeBlocked(void* other) {
    if (blocked)
        blocked(this, other);
}

float CEntity::GetClampedPlayerStatSum(CPlayerState*) {
    float sum = hitDamage[1] + hitTimer[1];
    if (sum > 1000)
        sum = 1000;
    return sum;
}

extern "C" {
extern CEntity** g_ppServer_entities;
extern int g_nNum_server_entities;
}

CEntity* CEntity::ServerObjectFindAttachmentParent() {
    if (attachment.next != &attachment) {
        for (int i = 0; i < g_nNum_server_entities; ++i) {
            CEntity* parent = g_ppServer_entities[i];
            if (parent && !parent->removedOrInvalid && parent->hasAttachedChildren) {
                ShineIntrusiveLink* head = &parent->attachment;
                for (ShineIntrusiveLink* p = head->next; p != head; p = p->next)
                    if (p == &attachment)
                        return parent;
            }
        }
    }
    return 0;
}

int CEntity::GetClassSize() {
    return sizeof(CEntity);
}

unsigned char __fastcall HashDwordByteSum(unsigned value) {
    unsigned copy = value;
    unsigned char* bytes = (unsigned char*)&copy;
    return bytes[0] + bytes[1] + bytes[2] + bytes[3];
}

int CEntity::Slot60(int, int, int, int, int, int) {
    return 0;
}

extern "C" __declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);

void CEntity::ServerObjectWriteSaveRecord(_iobuf* file, int flags) {
    if (file && Slot20(flags)) {
        fprintf(file, "{\n");
        InvokeSlot34(file);
        fprintf(file, "}\n");
    }
}

struct CSObjectParser {
    void* vtable;
    int count;
    char className[256];
    struct { char key[256], value[256]; } pairs[128];
};

void CEntity::ApplyFields(void* source) {
    CSObjectParser* parser = (CSObjectParser*)source;
    if (parser) {
        for (int i = 0; i < parser->count; ++i)
            ReadFields(parser->pairs[i].key, parser->pairs[i].value);
        if (model)
            ServerObjectSetModelByName(model);
    }
}

extern ShineTypedFieldDescriptor g_entitySaveFields[];
extern ShineTypedFieldDescriptor g_entityMapFields[];

int CEntity::ReadFields(char* key, char* value) {
    return FindCaseInsensitiveEntry(key, value, g_entitySaveFields, 0) != 0;
}

void CEntity::WriteFields(void* file) {
    WriteFieldTable((_iobuf*)file, g_entitySaveFields, 0);
}

void CEntity::InvokeSlot34(void* file) {
    if (file)
        WriteFields(file);
}

int CEntity::ServerObjectResolveSavedObjectIdFields(ShineTypedFieldDescriptor* fields) {
    enum { DTYPE_OTHER_GLOBAL_ID = 34 };
    int resolved = 0;
    for (ShineTypedFieldDescriptor* p = fields; p->name; ++p) {
        if (p->type == DTYPE_OTHER_GLOBAL_ID) {
            CEntity** ref = (CEntity**)((char*)this + p->offset);
            // A save record holds the object's integer ID in the pointer
            // field until this pass replaces it with a live reference.
            int id = *(int*)((char*)this + p->offset);
            for (int i = 0; i < g_nNum_server_entities; ++i) {
                CEntity* entity = g_ppServer_entities[i];
                if (entity && !entity->removedOrInvalid && entity->uniqueId == id) {
                    *ref = g_ppServer_entities[i];
                    ++resolved;
                    goto nextField;
                }
            }
            *ref = 0;
        }
    nextField:;
    }
    return resolved;
}

void CEntity::ResolveSavedFields() {
    ServerObjectResolveSavedObjectIdFields(g_entitySaveFields);
}

void CEntity::PrintFieldDescriptors(_iobuf* file) {
    if (file)
        PrintTypedFieldDescriptors(file, g_entityMapFields);
}

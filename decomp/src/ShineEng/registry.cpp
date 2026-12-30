#include "registry.h"
#include "eng_types.h"

extern "C" {
extern ShineEngineHost* g_pEngineHost;
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
}

// The original clears bit 5 even for punctuation. The final string
// comparison uses the CRT's case-insensitive comparison.
static inline int NameBucket(const char* name) {
    if (!name)
        return 0;
    int hash = 0;
    int c;
    while ((c = *name++) != 0)
        hash += c & ~0x20;
    return hash & 255;
}

static inline int IdBucket(int type, int param) {
    int key = type + (param << 4);
    return (key + (key >> 8)) & 255;
}

ShineAiCallbackRegistry::ShineAiCallbackRegistry() {}
ShineAiCallbackRegistry::~ShineAiCallbackRegistry() {}

ShineAiCallbackRegistration* ShineAiCallbackRegistry::Find(const char* name, short type, short procedure) {
    ShineIntrusiveLink* head = &buckets[NameBucket(name)];
    for (ShineIntrusiveLink* p = head->next; p != head; p = p->next) {
        ShineAiCallbackRegistration* item = (ShineAiCallbackRegistration*)((char*)p - 0x10);
        if (item->name && !_stricmp(name, item->name) &&
            (item->objectType == -1 || type == -1 || item->objectType == type))
            return item;
    }
    return 0;
}

void ShineAiCallbackRegistry::Insert(ShineAiCallbackRegistration* item) {
    if (!item || !item->callback || !item->name)
        return;
    ShineIntrusiveLink* head = &buckets[NameBucket(item->name)];
    ShineIntrusiveLink* p = head->next;
    if (!p) {
        InitializeBuckets();
        p = head->next;
    }
    for (; p != head; p = p->next) {
        ShineAiCallbackRegistration* other = (ShineAiCallbackRegistration*)((char*)p - 0x10);
        if (other->name && !_stricmp(other->name, item->name) && item->objectType == other->objectType) {
            g_pEngineHost->vtable->PrintFormatted(g_pEngineHost, 3,
                "Error!!! Double registration of AI function %s\n", item->name);
            return;
        }
    }
    item->link.InsertAfter(head);
}

void ShineAiCallbackRegistry::InitializeBuckets() {
    for (int i = 0; i < 256; ++i)
        buckets[i].Reset();
}

ShineAiCallbackRegistration::ShineAiCallbackRegistration(void* target, ShineAiCallbackRegistry* table,
        const char* label, short type, short procedure) {
    callback = target;
    name = label;
    procedureType = procedure;
    objectType = type;
    link.Reset();
    if (table)
        table->Insert(this);
}

ShineAiCallbackRegistration::~ShineAiCallbackRegistration() {
    link.Unlink();
}

void ShineDualIndexRegistry::InitializeBuckets() {
    for (int i = 0; i < 256; ++i) {
        nameBuckets[i].Reset();
        idBuckets[i].Reset();
    }
}

ShineDualIndexRegistry::ShineDualIndexRegistry() {
    // Static factories can register before this constructor runs.
    for (int i = 0; i < 256; ++i) {
        if (!nameBuckets[i].next || !nameBuckets[i].prev ||
            !idBuckets[i].next || !idBuckets[i].prev) {
            InitializeBuckets();
            break;
        }
    }
}

ShineDualIndexRegistry::~ShineDualIndexRegistry() {}

typedef void* (__cdecl *Creator)(const char*, int, int);

static inline ShineEntityFactory* FromNameLink(ShineIntrusiveLink* p) {
    return (ShineEntityFactory*)((char*)p - 0x18);
}

void* ShineDualIndexRegistry::Create(const char* name, int* type, int* param) {
    ShineIntrusiveLink* head = &nameBuckets[NameBucket(name)];
    for (ShineIntrusiveLink* p = head->next; p != head; p = p->next) {
        ShineEntityFactory* item = FromNameLink(p);
        if (item->name && !_stricmp(name, item->name)) {
            void* result = ((Creator)item->create)(name, item->entityType, item->spawnParam);
            if (result) {
                if (type) *type = item->entityType;
                if (param) *param = item->spawnParam;
                return result;
            }
        }
    }
    return 0;
}

void* ShineDualIndexRegistry::Create(int type, int param) {
    ShineIntrusiveLink* head = &idBuckets[IdBucket(type, param)];
    for (ShineIntrusiveLink* p = head->next; p != head; p = p->next) {
        ShineEntityFactory* item = (ShineEntityFactory*)((char*)p - 0x20);
        if (item->entityType == type && item->spawnParam == param) {
            void* result = ((Creator)item->create)(item->name, type, param);
            if (result)
                return result;
        }
    }
    return 0;
}

void ShineDualIndexRegistry::Insert(ShineEntityFactory* item) {
    if (!item || !item->create || !item->name)
        return;
    ShineIntrusiveLink* head = &nameBuckets[NameBucket(item->name)];
    ShineIntrusiveLink* p = head->next;
    if (!p) {
        InitializeBuckets();
        p = head->next;
    }
    for (; p != head; p = p->next) {
        ShineEntityFactory* other = FromNameLink(p);
        if (other->name && !_stricmp(other->name, item->name) &&
            item->entityType == other->entityType && item->spawnParam == other->spawnParam) {
            g_pEngineHost->vtable->PrintFormatted(g_pEngineHost, 3,
                "Error!!! Double registration!!! classname = %s\n", item->name);
            return;
        }
    }
    item->first.InsertAfter(head);
    item->second.InsertAfter(&idBuckets[IdBucket(item->entityType, item->spawnParam)]);
}

void* ShineDualIndexRegistry::Create(const char* name, int type, int param) {
    ShineIntrusiveLink* head = &nameBuckets[NameBucket(name)];
    for (ShineIntrusiveLink* p = head->next; p != head; p = p->next) {
        ShineEntityFactory* item = FromNameLink(p);
        if (item->name && !_stricmp(name, item->name) &&
            item->entityType == type && item->spawnParam == param) {
            void* result = ((Creator)item->create)(name, type, param);
            if (result)
                return result;
        }
    }
    return 0;
}

const char* ShineDualIndexRegistry::FindName(const char* name) {
    if (!name)
        return 0;
    ShineIntrusiveLink* head = &nameBuckets[NameBucket(name)];
    for (ShineIntrusiveLink* p = head->next; p != head; p = p->next) {
        ShineEntityFactory* item = FromNameLink(p);
        if (item->name && !_stricmp(name, item->name))
            return item->name;
    }
    return 0;
}

ShineEntityFactory::ShineEntityFactory(void* creator, ShineDualIndexRegistry* table,
        const char* label, int type, int param, ShineClassHierarchyNode* node) {
    hierarchy = node;
    create = creator;
    name = label;
    entityType = type;
    spawnParam = param;
    first.Reset();
    second.Reset();
    if (table)
        table->Insert(this);
}

ShineEntityFactory::~ShineEntityFactory() {
    first.Unlink();
    second.Unlink();
}

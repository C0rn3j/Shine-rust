#ifndef SHINE_DECOMP_REGISTRY_H
#define SHINE_DECOMP_REGISTRY_H

struct _iobuf;

struct ShineIntrusiveLink {
    ShineIntrusiveLink* prev;
    ShineIntrusiveLink* next;

    ShineIntrusiveLink();
};

struct ShineClassHierarchyNode {
    const char* name;
    ShineClassHierarchyNode* parent;
    ShineIntrusiveLink registry, sibling, children;

    ShineClassHierarchyNode(const char*, ShineClassHierarchyNode*);
    virtual ~ShineClassHierarchyNode();
    void PrintTree(_iobuf* file, const char* prefix);
};

struct ShineNamedCallbackNode {
    ShineNamedCallbackNode* next;
    const char* name;
    void* callback;

    ShineNamedCallbackNode(void*, const char*);
    virtual ~ShineNamedCallbackNode();
};

struct ShineAiCallbackRegistry {
    ShineIntrusiveLink buckets[256];

    ShineAiCallbackRegistry();
    virtual ~ShineAiCallbackRegistry();
};

struct ShineAiCallbackRegistration {
    void* callback;
    const char* name;
    short objectType, procedureType;
    ShineIntrusiveLink link;

    ShineAiCallbackRegistration(void*, ShineAiCallbackRegistry*, const char*, short, short);
    virtual ~ShineAiCallbackRegistration();
};

struct ShineDualIndexRegistry {
    ShineIntrusiveLink idBuckets[256], nameBuckets[256];

    ShineDualIndexRegistry();
    virtual ~ShineDualIndexRegistry();
};

struct ShineEntityFactory {
    ShineClassHierarchyNode* hierarchy;
    void* create;
    const char* name;
    int entityType, spawnParam;
    ShineIntrusiveLink first, second;

    ShineEntityFactory(void*, ShineDualIndexRegistry*, const char*, int, int,
                       ShineClassHierarchyNode*);
    virtual ~ShineEntityFactory();
};

typedef char CheckLink[sizeof(ShineIntrusiveLink) == 8 ? 1 : -1];
typedef char CheckHierarchy[sizeof(ShineClassHierarchyNode) == 36 ? 1 : -1];
typedef char CheckNamedCallback[sizeof(ShineNamedCallbackNode) == 16 ? 1 : -1];
typedef char CheckAiRegistry[sizeof(ShineAiCallbackRegistry) == 0x804 ? 1 : -1];
typedef char CheckAiCallback[sizeof(ShineAiCallbackRegistration) == 24 ? 1 : -1];
typedef char CheckDualRegistry[sizeof(ShineDualIndexRegistry) == 0x1004 ? 1 : -1];
typedef char CheckFactory[sizeof(ShineEntityFactory) == 40 ? 1 : -1];

#endif

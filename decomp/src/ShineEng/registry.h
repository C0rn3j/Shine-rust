#ifndef SHINE_DECOMP_REGISTRY_H
#define SHINE_DECOMP_REGISTRY_H

struct _iobuf;
struct ShineAiCallbackRegistration;
struct ShineEntityFactory;

struct ShineIntrusiveLink {
    ShineIntrusiveLink* prev;
    ShineIntrusiveLink* next;

    ShineIntrusiveLink();
    void Reset() { prev = next = this; }
    void Unlink() {
        next->prev = prev;
        prev->next = next;
    }
    void InsertAfter(ShineIntrusiveLink* head) {
        next = head->next;
        prev = head;
        head->next = this;
        next->prev = this;
    }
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
    void InitializeBuckets();
    void Insert(ShineAiCallbackRegistration*);
    ShineAiCallbackRegistration* Find(const char*, short objectType, short procedureType);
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
    void InitializeBuckets();
    void Insert(ShineEntityFactory*);
    void* Create(const char*, int*, int*);
    void* Create(int, int);
    void* Create(const char*, int, int);
    const char* FindName(const char*);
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

#include "ideal_subscriptions.h"

extern "C" void* __cdecl memset(void*, int, unsigned);

CIdealSubscriptionList::CIdealSubscriptionList() {
    count = 0;
}

// The linker folds this with CLightStyle::~CLightStyle at 1000a5a0.
CIdealSubscriptionList::~CIdealSubscriptionList() {}

static inline void ClearEntries(ShineArray& entries) {
    if (entries.data) {
        g_pMemoryAllocator->Free(entries.data);
        entries.data = 0;
    }
    entries.count = entries.capacity = 0;
}

static inline void* ReallocateEntries(void* data, unsigned bytes) {
    return g_pMemoryAllocator->Reallocate(data, bytes, (unsigned)"TArray");
}

static inline void SetSize(ShineArray& entries, int size) {
    entries.count = entries.capacity = size;
    entries.data = ReallocateEntries(entries.data, entries.capacity * sizeof(IdealBucketEntry));
    memset(entries.data, 0, entries.count * sizeof(IdealBucketEntry));
}

void CIdealSubscriptionList::Resize(int size, unsigned char* keys) {
    count = size;
    SetSize(entries, size);
    if (!size)
        return;
    if (!keys) {
        ClearEntries(entries);
        count = 0;
        return;
    }
    for (int i = 0; i < size && keys[i] != 0xff; ++i) {
        Entry(i).key = keys[i];
        Entry(i).order.Reset();
        Entry(i).equal.Reset();
        Entry(i).subscription = this;
    }
}

void CIdealSubscriptionList::Relink() {
    for (int i = 0; i < entries.capacity; ++i) {
        if (Entry(i).order.next != &Entry(i).order && Entry(i).equal.next != &Entry(i).equal) {
            // Promote another subscriber for this key before removing the representative.
            IdealBucketEntry* replacement = (IdealBucketEntry*)((char*)Entry(i).equal.next
                - sizeof(ShineIntrusiveLink));
            replacement->order.Unlink();
            replacement->order.InsertAfter(&Entry(i).order);
        }
        Entry(i).order.Unlink();
        Entry(i).equal.Unlink();
        Entry(i).order.Reset();
        Entry(i).equal.Reset();
    }
    ClearEntries(entries);
}

CIdealWorldBuckets::CIdealWorldBuckets() {
    for (int i = 0; i < BucketCount; ++i)
        buckets[i].Reset();
}

CIdealWorldBuckets::~CIdealWorldBuckets() {}

ShineIntrusiveLink* CIdealWorldBuckets::Find(int type, int key) {
    if (type <= 0 || type >= BucketCount)
        return 0;
    ShineIntrusiveLink* p = buckets[type].next;
    // The world lookup reads the key even when p is the bucket sentinel.
    int current = ((IdealBucketEntry*)p)->key;
    while (p != &buckets[type]) {
        if (current >= key)
            break;
        p = p->next;
        current = ((IdealBucketEntry*)p)->key;
    }
    if (p == &buckets[type] || ((IdealBucketEntry*)p)->key > key)
        return 0;
    return &((IdealBucketEntry*)p)->equal;
}

CIdealBucketTable::CIdealBucketTable() {
    for (int i = 0; i < BucketCount; ++i)
        buckets[i].Reset();
}

CIdealBucketTable::~CIdealBucketTable() {}

ShineIntrusiveLink* CIdealBucketTable::Find(int type, int key) {
    if (type <= 0 || type >= BucketCount)
        return 0;
    ShineIntrusiveLink* p;
    for (p = buckets[type].next; p != &buckets[type]; p = p->next) {
        if (((IdealBucketEntry*)p)->key >= key)
            break;
    }
    if (p == &buckets[type] || ((IdealBucketEntry*)p)->key > key)
        return 0;
    return &((IdealBucketEntry*)p)->equal;
}

static inline void InsertBefore(ShineIntrusiveLink* item, ShineIntrusiveLink* next) {
    item->next = next;
    item->prev = next->prev;
    item->prev->next = item;
    item->next->prev = item;
}

#define DEFINE_INSERT(Table) \
int Table::Insert(CIdealSubscriptionList* list) { \
    if (!list) \
        return -1; \
    if (list->type <= 0 || list->type >= BucketCount) \
        return -2; \
    for (int i = 0; i < list->count; ++i) { \
        ShineIntrusiveLink* p; \
        for (p = buckets[list->type].next; p != &buckets[list->type]; p = p->next) { \
            if (((IdealBucketEntry*)p)->key >= list->Entry(i).key) \
                break; \
        } \
        if (p == &buckets[list->type]) \
            InsertBefore(&list->Entry(i).order, p); \
        else if (((IdealBucketEntry*)p)->key > list->Entry(i).key) \
            InsertBefore(&list->Entry(i).order, p); \
        else \
            InsertBefore(&list->Entry(i).equal, &((IdealBucketEntry*)p)->equal); \
    } \
    return 0; \
}

DEFINE_INSERT(CIdealWorldBuckets)
DEFINE_INSERT(CIdealBucketTable)
#undef DEFINE_INSERT

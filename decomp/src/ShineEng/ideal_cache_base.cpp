#include "ideal_cache.h"

IdealObjectCacheBase::IdealObjectCacheBase() {
    context = 0;
}

IdealObjectCacheBase::~IdealObjectCacheBase() {}

void IdealObjectCacheBase::Set(int, IdealCacheObject*, CacheIndex) {}
IdealCacheObject* IdealObjectCacheBase::Get(int) { return 0; }
int IdealObjectCacheBase::Capacity() { return 0; }
void IdealObjectCacheBase::Dump(_iobuf*) {}
void IdealObjectCacheBase::Add(IdealCacheObject*, CacheIndex) {}
int IdealObjectCacheBase::ClassSize() { return sizeof(*this); }
IdealCacheObject* IdealObjectCacheBase::Find(char*, int, CacheIndex, CacheIndex) { return 0; }

// All specializations place the link array immediately after the base.
void IdealObjectCacheBase::Unlink(CacheIndex slot, CacheIndex bucket) {
    IdealCacheLink* links = (IdealCacheLink*)(this + 1);
    unsigned prev = links[slot].prev;
    links[slot].prev = Empty;
    unsigned next = links[slot].next;
    links[slot].next = Empty;
    if (prev != Empty)
        links[prev].next = next;
    else if (links[bucket].head == slot)
        links[bucket].head = next;
    if (next != Empty)
        links[next].prev = prev;
}

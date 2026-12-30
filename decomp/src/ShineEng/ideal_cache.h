#ifndef SHINE_IDEAL_CACHE_H
#define SHINE_IDEAL_CACHE_H

#include "ideal_object.h"
typedef unsigned char CacheIndex;
typedef CIdealObject IdealCacheObject;
struct IdealCacheLink {
    unsigned next : 7;
    unsigned prev : 7;
    unsigned head : 7;
    unsigned object : 10;
};

struct IdealObjectCacheBase {
    CIdealObject* context;
    IdealObjectCacheBase();
    virtual void Set(int, IdealCacheObject*, CacheIndex);
    virtual IdealCacheObject* Get(int);
    virtual int Capacity();
    virtual void Dump(_iobuf*);
    virtual void Add(IdealCacheObject*, CacheIndex);
    virtual int ClassSize();
    virtual IdealCacheObject* Find(char*, int, CacheIndex, CacheIndex);
    virtual ~IdealObjectCacheBase();

    enum { Empty = 127 };
    void Unlink(CacheIndex, CacheIndex);
};

typedef char CheckCacheLink[sizeof(IdealCacheLink) == 4 ? 1 : -1];

inline int CIdealObject::TemplateBytes() {
    int bytes = 0;
    if (isTemplate) {
        if (indexed)
            bytes = floatCount * sizeof(float);
        for (IdealNamedFloatEntry* it = named; it; it = it->next)
            bytes += sizeof(*it);
    }
    return bytes;
}

inline int CIdealObject::StorageBytes() {
    int bytes = 0;
    if (storage)
        bytes = blockCount * sizeof(IdealStorageBlock);
    return bytes;
}

inline int CIdealObject::CacheBytes() {
    int bytes = 0;
    if (cache)
        bytes = cache->ClassSize();
    return bytes;
}

#endif

#ifndef SHINE_IDEAL_CACHE_H
#define SHINE_IDEAL_CACHE_H

struct _iobuf;
typedef unsigned char CacheIndex;

// Prefix used by the cache, through the generation ID at +0x3c.
struct IdealCacheObject {
    char header[13];
    CacheIndex mode, field0e, options;
    char field10[24];
    char* name;
    int field2c, key;
    unsigned deleted : 1;
    unsigned field1 : 1;
    unsigned type : 4;
    unsigned field6 : 14;
    unsigned index : 10;
    unsigned field30 : 2;
    int field38, id;

    bool FormatDebugDescription(char*);
};
struct IdealCacheWorld {
    char prefix[0x1a68];
    IdealCacheObject** objects;
};
struct IdealCacheContext {
    void* vtable;
    IdealCacheWorld* world;
};
struct IdealCacheLink {
    unsigned next : 7;
    unsigned prev : 7;
    unsigned head : 7;
    unsigned object : 10;
};

struct IdealObjectCacheBase {
    IdealCacheContext* context;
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

typedef char CheckCacheObject[sizeof(IdealCacheObject) == 64 ? 1 : -1];
typedef char CheckCacheLink[sizeof(IdealCacheLink) == 4 ? 1 : -1];

#endif

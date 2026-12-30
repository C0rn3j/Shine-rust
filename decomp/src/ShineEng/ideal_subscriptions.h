#ifndef SHINE_IDEAL_SUBSCRIPTIONS_H
#define SHINE_IDEAL_SUBSCRIPTIONS_H

#include "registry.h"
#include "static_arrays.h"

struct CIdealObject;
struct CIdealSubscriptionList;

struct IdealBucketEntry {
    ShineIntrusiveLink order, equal;
    CIdealSubscriptionList* subscription;
    unsigned char key;
};

struct CIdealSubscriptionList {
    CIdealObject* owner;
    ShineArray entries;
    short count, type;

    CIdealSubscriptionList();
    ~CIdealSubscriptionList();
    void Resize(int, unsigned char*);
    void Relink();
    IdealBucketEntry& Entry(int i) { return ((IdealBucketEntry*)entries.data)[i]; }
};

struct CIdealWorldBuckets {
    enum { BucketCount = 41 };
    ShineIntrusiveLink buckets[BucketCount];

    CIdealWorldBuckets();
    virtual ~CIdealWorldBuckets();
    ShineIntrusiveLink* Find(int, int);
    int Insert(CIdealSubscriptionList*);
};

struct CIdealBucketTable {
    enum { BucketCount = 13 };
    ShineIntrusiveLink buckets[BucketCount];

    CIdealBucketTable();
    virtual ~CIdealBucketTable();
    ShineIntrusiveLink* Find(int, int);
    int Insert(CIdealSubscriptionList*);
};

typedef char CheckIdealBucketEntry[sizeof(IdealBucketEntry) == 24 ? 1 : -1];
typedef char CheckIdealSubscriptionList[sizeof(CIdealSubscriptionList) == 20 ? 1 : -1];
typedef char CheckIdealWorldBuckets[sizeof(CIdealWorldBuckets) == 0x14c ? 1 : -1];
typedef char CheckIdealBucketTable[sizeof(CIdealBucketTable) == 0x6c ? 1 : -1];

#endif

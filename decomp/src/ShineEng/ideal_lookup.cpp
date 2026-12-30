#include "ideal_cache_impl.h"

CIdealObject* CIdealObject::LookupIdealObjectInBucket(char* name, int key, unsigned char type, bool useCache) {
    unsigned char hash;
    if (!name) hash = 0;
    else {
        unsigned char sum = 0;
        char* p = name;
        char ch;
        while ((ch = *p++) != 0) sum += ch & ~0x20;
        hash = sum;
    }
    CIdealObject* obj;
    if (useCache && cache) {
        obj = cache->Find(name, key, type, hash);
        if (obj) return obj;
    }
    obj = world->FindIdealObjectInHashBucket(name, key, type, hash);
    if (obj && useCache) {
        if (!cache) {
            switch (cacheSize) {
            case 0: cache = new IdealObjectCache<4>; break;
            case 1: cache = new IdealObjectCache<8>; break;
            case 2: cache = new IdealObjectCache<12>; break;
            case 3: cache = new IdealObjectCache<16>; break;
            case 4: cache = new IdealObjectCache<24>; break;
            case 5: cache = new IdealObjectCache<32>; break;
            case 6: cache = new IdealObjectCache<41>; break;
            case 7: cache = new IdealObjectCache<48>; break;
            case 8: cache = new IdealObjectCache<56>; break;
            default: cache = new IdealObjectCache<32>; break;
            }
            cache->context = this;
        }
        cache->Add(obj, hash);
    }
    return obj;
}

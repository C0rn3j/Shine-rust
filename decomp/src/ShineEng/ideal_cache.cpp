#include "ideal_cache.h"

extern "C" {
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);
}

template<int N> struct IdealCacheState {
    CacheIndex buckets[N], cursor;
    void Clear(int i) { buckets[i] = 0; }
    void Reset() { cursor = 0; }
};

// VC6 packs consecutive unsigned bitfields into 32-bit words. Six five-bit
// indices fit in a word; the next index starts in the following word.
#define SLOTS_4(F) F(0) F(1) F(2) F(3)
#define SLOTS_8(F) SLOTS_4(F) F(4) F(5) F(6) F(7)
#define SLOTS_12(F) SLOTS_8(F) F(8) F(9) F(10) F(11)
#define SLOTS_16(F) SLOTS_12(F) F(12) F(13) F(14) F(15)
#define SLOTS_24(F) SLOTS_16(F) F(16) F(17) F(18) F(19) F(20) F(21) F(22) F(23)
#define SLOTS_32(F) SLOTS_24(F) F(24) F(25) F(26) F(27) F(28) F(29) F(30) F(31)
#define DECLARE_BUCKET(i) unsigned bucket##i : Width;
#define CLEAR_BUCKET(i) bucket##i =
#define PACKED_STATE(N, bits, cursorBits) \
    template<> struct IdealCacheState<N> { \
        enum { Width = bits }; \
        SLOTS_##N(DECLARE_BUCKET) \
        unsigned cursor : cursorBits; \
        void Clear(int) {} \
        void Reset() { SLOTS_##N(CLEAR_BUCKET) cursor = 0; } \
    }

PACKED_STATE(4, 2, 8);
PACKED_STATE(8, 3, 8);
PACKED_STATE(12, 4, 8);
PACKED_STATE(16, 4, 8);
PACKED_STATE(24, 5, 8);
PACKED_STATE(32, 5, 5);

template<int N> struct IdealObjectCache;
// In the larger packed dumps VC6 expands the first two lookups, leaving
// a call for the valid-object case. Keep the first switch independently
// inlineable; only the 32-slot version needs forced inlining.
template<int N> struct EmptyChain {
    static unsigned Get(IdealObjectCache<N>* cache, int i) { return cache->Bucket(i); }
};
template<> struct EmptyChain<24> {
    static unsigned Get(IdealObjectCache<24>*, int);
};
template<> struct EmptyChain<32> {
    static __forceinline unsigned Get(IdealObjectCache<32>*, int);
};

template<int N> struct IdealObjectCache : IdealObjectCacheBase {
    IdealCacheLink links[N];
    int identities[N];
    IdealCacheState<N> state;
    static CacheIndex hash[256];

    IdealObjectCache() {
        for (int i = 0; i < N; ++i) {
            links[i].head = links[i].prev = links[i].next = Empty;
            links[i].object = 0;
            identities[i] = 0;
            state.Clear(i);
        }
        state.Reset();
    }

    unsigned Bucket(int i) { return state.buckets[i]; }
    void SetBucket(int i, CacheIndex value) { state.buckets[i] = value; }

    virtual ~IdealObjectCache();
    virtual int Capacity() { return N; }
    virtual int ClassSize() { return sizeof(*this); }

    virtual IdealCacheObject* Get(int i) {
        if (i < 0 || i >= N)
            return 0;
        IdealCacheObject* object = context->world->objects[links[i].object];
        if (!object || object->id != identities[i])
            return 0;
        return object->deleted ? 0 : object;
    }

    static CacheIndex Hash(int key, CacheIndex type, CacheIndex mode) {
        CacheIndex* bytes = (CacheIndex*)&key;
        return bytes[0] + bytes[1] + bytes[2] + bytes[3] + type + mode;
    }

    virtual IdealCacheObject* Find(char* name, int key, CacheIndex type, CacheIndex mode) {
        unsigned bucket = hash[Hash(key, type, mode)];
        IdealCacheObject** objects = context->world->objects;
        unsigned next;
        for (unsigned i = links[bucket].head; i != Empty; i = next) {
            next = links[i].next;
            IdealCacheObject* object = objects[links[i].object];
            if (!object || object->id != identities[i] || object->deleted)
                Unlink(i, bucket);
            else if (object->mode == mode && (!key || object->key == key) &&
                     object->type == type && !_stricmp(object->name, name))
                return object;
        }
        return 0;
    }

    // Both insertion paths expand the chain update in the caller, even
    // when the packed state requires two switches over 24 possible slots.
#define INSERT_CACHE_ENTRY(i, object, bucket) \
    do { \
        Unlink(i, Bucket(i)); \
        unsigned next = links[bucket].head; \
        if (next != Empty) \
            links[next].prev = i; \
        links[bucket].head = i; \
        SetBucket(i, bucket); \
        links[i].prev = Empty; \
        links[i].next = next; \
        links[i].object = object->index; \
        identities[i] = object->id; \
    } while (0)

    virtual void Add(IdealCacheObject* object, CacheIndex mode) {
        if (!object)
            return;
        CacheIndex sum;
        if (object->options & 2)
            sum = object->type + mode;
        else
            sum = Hash(object->key, object->type, mode);
        unsigned bucket = hash[sum];
        int i = state.cursor;
        INSERT_CACHE_ENTRY(i, object, bucket);
        if (++state.cursor > N - 1)
            state.cursor = 0;
    }

    virtual void Set(int i, IdealCacheObject* object, CacheIndex includeKey) {
        if (i < 0 || i >= N || !object)
            return;
        CacheIndex sum;
        if (includeKey)
            sum = Hash(object->key, object->type, object->mode);
        else
            sum = object->type + object->mode;
        unsigned bucket = hash[sum];
        INSERT_CACHE_ENTRY(i, object, bucket);
    }
#undef INSERT_CACHE_ENTRY

    virtual void Dump(_iobuf* file) {
        int unused = 0, used = 0, invalid = 0;
        char text[256];
        fprintf(file, "_________Contents_of_the_cache:_(%2i_units)_________\n", N);
        fprintf(file, "##|Chain|start|next|prev| IdealObject\n");
        IdealCacheObject** objects = context->world->objects;
        for (int i = 0; i < N; ++i) {
            IdealCacheObject* object = objects[links[i].object];
            if (!object) {
                fprintf(file, "%2i|%4i |%4i |%4i|%4i|       NULL\n", i, EmptyChain<N>::Get(this, i),
                        links[i].head, links[i].next, links[i].prev);
                ++unused;
            } else {
                int stale = object->deleted || object->id != identities[i];
                if (stale) {
                    fprintf(file, "%2i|%4i |%4i |%4i|%4i|      INVALID\n", i, Bucket(i),
                            links[i].head, links[i].next, links[i].prev);
                    ++invalid;
                } else {
                    ++used;
                    object->FormatDebugDescription(text);
                    fprintf(file, "%2i|%4i |%4i |%4i|%4i| %s\n", i, Bucket(i),
                            links[i].head, links[i].next, links[i].prev, text);
                }
            }
        }
        fprintf(file, "%i unused units, ", unused);
        fprintf(file, "%i invalid units, ", invalid);
        fprintf(file, "%i used units\n", used);
        fprintf(file, "\n CacheHead = %i\n;", state.cursor);
        fprintf(file, "---------------------------------------------------\n");
    }
};

#define GET_BUCKET(i) case i: return state.bucket##i;
#define SET_BUCKET(i) case i: state.bucket##i = value; break;
#define PACKED_ACCESS(N) \
    template<> inline unsigned IdealObjectCache<N>::Bucket(int i) { \
        switch (i) { SLOTS_##N(GET_BUCKET) default: return state.bucket0; } \
    } \
    template<> inline void IdealObjectCache<N>::SetBucket(int i, CacheIndex value) { \
        switch ((CacheIndex)i) { SLOTS_##N(SET_BUCKET) } \
    }

PACKED_ACCESS(4)
PACKED_ACCESS(8)
PACKED_ACCESS(12)
PACKED_ACCESS(16)
PACKED_ACCESS(24)
PACKED_ACCESS(32)

#define GET_EMPTY_BUCKET(i) case i: return cache->state.bucket##i;
inline unsigned EmptyChain<24>::Get(IdealObjectCache<24>* cache, int i) {
    switch (i) { SLOTS_24(GET_EMPTY_BUCKET) default: return cache->state.bucket0; }
}
__forceinline unsigned EmptyChain<32>::Get(IdealObjectCache<32>* cache, int i) {
    switch (i) { SLOTS_32(GET_EMPTY_BUCKET) default: return cache->state.bucket0; }
}

#include "ideal_cache_tables.inc"

template<> IdealObjectCache<4>::~IdealObjectCache() {}
template<> IdealObjectCache<8>::~IdealObjectCache() {}
template<> IdealObjectCache<12>::~IdealObjectCache() {}
template<> IdealObjectCache<16>::~IdealObjectCache() {}
template<> IdealObjectCache<24>::~IdealObjectCache() {}
template<> IdealObjectCache<32>::~IdealObjectCache() {}
template<> IdealObjectCache<41>::~IdealObjectCache() {}
template<> IdealObjectCache<48>::~IdealObjectCache() {}
template<> IdealObjectCache<56>::~IdealObjectCache() {}

template struct IdealObjectCache<4>;
template struct IdealObjectCache<8>;
template struct IdealObjectCache<12>;
template struct IdealObjectCache<16>;
template struct IdealObjectCache<24>;
template struct IdealObjectCache<32>;
template struct IdealObjectCache<41>;
template struct IdealObjectCache<48>;
template struct IdealObjectCache<56>;

#ifndef SHINE_DECOMP_OGL_WORD_MAP_H
#define SHINE_DECOMP_OGL_WORD_MAP_H

#include "ogl_renderer.h"

struct OGLEffectorScriptIndexEntry {
    int name_id, file_index, text_offset, text_length;
    OGLEffectorScriptIndexEntry* next;
};

struct OGLWordHashEntry {
    int next;
    uint key;
    OGLEffectorScriptIndexEntry* value;

    OGLWordHashEntry(const uint& k, OGLEffectorScriptIndexEntry* const& v)
        : key(k), value(v) {}
};

struct OGLWordHashArray : OGLByteStorage {
    ~OGLWordHashArray();
    int Count() const;
    OGLWordHashEntry& GetArrayStride12OffsetChecked(int);
    void RemoveArrayStride12Range(int, int);
    int AppendArrayStride12Count(int);
};

struct OGLWordHashMap {
    OGLWordHashArray entries;
    int* buckets;
    int bucket_count;

    OGLWordHashMap();
    void RebuildWordKeyHashBuckets();
    OGLEffectorScriptIndexEntry* FindWordKeyHashMapValue(const uint&);
    OGLEffectorScriptIndexEntry*& InsertWordKeyHashMapEntry(const uint&, OGLEffectorScriptIndexEntry* const&);
    OGLEffectorScriptIndexEntry*& SetWordKeyHashMapValue(const uint&, OGLEffectorScriptIndexEntry* const&);
};
typedef char CheckWordHashEntry[sizeof(OGLWordHashEntry) == 12 ? 1 : -1];
typedef char CheckWordHashMap[sizeof(OGLWordHashMap) == 20 ? 1 : -1];

#endif

#include "ogl_word_map.h"
#include "ogl_array.h"

extern "C" __declspec(dllimport) void* __cdecl memmove(void*, const void*, uint);

static inline uint HashWord(uint key) { return key; }

#define MAP_ASSERT(test, line) \
    if (!(test)) g_pEngine_import->methods->fatal(g_pEngine_import, \
        "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", \
        #test, "..\\..\\Shared/TCommon.h", line)

int OGLByteStorage::AppendUninitializedArrayByStride(int Count, int stride) {
    try {
        int& ArrayNum = count;
        int& ArrayMax = capacity;
        MAP_ASSERT(Count>=0, 621);
        MAP_ASSERT(ArrayNum>=0, 622);
        MAP_ASSERT(ArrayMax>=ArrayNum, 623);
        int index = count;
        count += Count;
        if (count > capacity) {
            capacity = count + 3 * count / 8 + 32;
            data = (uchar*)ReallocateMemory(data, capacity * stride, "TArray");
        }
        return index;
    } OGL_CATCH("CBArray::Add")
}

int OGLWordHashArray::AppendArrayStride12Count(int n) {
    try {
        return AppendUninitializedArrayByStride(n, sizeof(OGLWordHashEntry));
    } OGL_CATCH("TUArray::Add")
}

OGLWordHashEntry& OGLWordHashArray::GetArrayStride12OffsetChecked(int i) {
    try {
        int& ArrayNum = count;
        int& ArrayMax = capacity;
        MAP_ASSERT(i>=0, 736);
        MAP_ASSERT(i<=ArrayNum, 737);
        MAP_ASSERT(ArrayMax>=ArrayNum, 738);
        return ((OGLWordHashEntry*)data)[i];
    } OGL_CATCH("TUArray::operator()")
}

void* __cdecl operator new(uint size, OGLWordHashArray& array) {
    try {
        return &array.GetArrayStride12OffsetChecked(array.AppendArrayStride12Count(1));
    } OGL_CATCH("TUArray::operator new")
}

void OGLWordHashArray::RemoveArrayStride12Range(int index, int n) {
    int end = index + n;
    if (n) {
        memmove(data + index * sizeof(OGLWordHashEntry), data + end * sizeof(OGLWordHashEntry),
                count * sizeof(OGLWordHashEntry) - end * sizeof(OGLWordHashEntry));
        count -= n;
    }
}

OGLWordHashArray::~OGLWordHashArray() {
    int& ArrayNum = count;
    int& ArrayMax = capacity;
    MAP_ASSERT(ArrayNum>=0, 729);
    MAP_ASSERT(ArrayMax>=ArrayNum, 730);
    RemoveArrayStride12Range(0, ArrayNum);
}

inline int OGLWordHashArray::Count() const {
    const int& ArrayNum = count;
    const int& ArrayMax = capacity;
    MAP_ASSERT(ArrayNum>=0, 595);
    MAP_ASSERT(ArrayMax>=ArrayNum, 596);
    return ArrayNum;
}

extern "C" void* __cdecl RendererAllocTaggedWithExceptionFrame(uint size, const char* tag) {
    try {
        if (!size) return 0;
        return g_ppMemory_allocator->allocate(size, tag);
    } OGL_CATCH("new")
}

OGLWordHashMap::OGLWordHashMap() : buckets(0), bucket_count(8) {
    try {
        RebuildWordKeyHashBuckets();
    } OGL_CATCH("TMap::TMap")
}

void OGLWordHashMap::RebuildWordKeyHashBuckets() {
    try {
        int& HashCount = bucket_count;
        MAP_ASSERT(!(HashCount&(HashCount-1)), 1163);
        MAP_ASSERT(HashCount>=8, 1164);
        int* table = (int*)RendererAllocTaggedWithExceptionFrame(bucket_count * sizeof(int), "HashMapHash");
        for (int i = 0; i < bucket_count; ++i) table[i] = -1;
        for (int j = 0; j < entries.Count(); ++j) {
            OGLWordHashEntry& entry = entries.GetArrayStride12OffsetChecked(j);
            uint slot = entry.key & (bucket_count - 1);
            entry.next = table[slot];
            table[slot] = j;
        }
        if (buckets) delete[] buckets;
        buckets = table;
    } OGL_CATCH("TMap::Rehash")
}
#undef MAP_ASSERT

OGLEffectorScriptIndexEntry* OGLWordHashMap::FindWordKeyHashMapValue(const uint& key) {
    try {
        for (int i = buckets[HashWord(key) & (bucket_count - 1)]; i != -1;
             i = entries.GetArrayStride12OffsetChecked(i).next) {
            if (entries.GetArrayStride12OffsetChecked(i).key == key)
                return entries.GetArrayStride12OffsetChecked(i).value;
        }
    } OGL_CATCH("TMap::FindRef")
    return 0;
}

OGLEffectorScriptIndexEntry*& OGLWordHashMap::SetWordKeyHashMapValue(
        const uint& key, OGLEffectorScriptIndexEntry* const& value) {
    try {
        for (int i = buckets[HashWord(key) & (bucket_count - 1)]; i != -1;
             i = entries.GetArrayStride12OffsetChecked(i).next) {
            if (entries.GetArrayStride12OffsetChecked(i).key == key) {
                entries.GetArrayStride12OffsetChecked(i).value = value;
                return entries.GetArrayStride12OffsetChecked(i).value;
            }
        }
        return InsertWordKeyHashMapEntry(key, value);
    } OGL_CATCH("TMap::Set")
}

OGLEffectorScriptIndexEntry*& OGLWordHashMap::InsertWordKeyHashMapEntry(
        const uint& key, OGLEffectorScriptIndexEntry* const& value) {
    try {
        OGLWordHashEntry* entry = new(entries) OGLWordHashEntry(key, value);
        int slot = HashWord(entry->key) & (bucket_count - 1);
        entry->next = buckets[slot];
        buckets[slot] = entries.Count() - 1;
        if (bucket_count * 2 + 8 < entries.Count()) {
            bucket_count *= 2;
            RebuildWordKeyHashBuckets();
        }
        return entry->value;
    } OGL_CATCH("TMap::Add")
}

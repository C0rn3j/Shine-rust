#ifndef SHINE_ENGINE_RESOURCE_FILE_H
#define SHINE_ENGINE_RESOURCE_FILE_H

struct CResourceFile {
    int slot, fileState, entryCount;
    char error[1024];

    CResourceFile(const char* name);
    void Release();
    static void ClearAll();
    int Clear();
    int ResourceFileOpenAndReadDirectory(unsigned);
    int Find(const char* name);
    int ReadToCache(int index);
    int ReadNamedToCache(const char* name);
    int ReadIntoBuffer(int index, void* dest);
    int ReadNamedIntoBuffer(const char* name, void* dest);
    void* GetBuffer(int index);
    void* GetNamedBuffer(const char* name);
};
typedef char CheckResourceFile[sizeof(CResourceFile) == 0x40c ? 1 : -1];

#endif

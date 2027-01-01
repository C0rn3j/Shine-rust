extern "C" {
extern void* malloc(unsigned);
extern void* realloc(void*, unsigned);
extern void free(void*);
extern void* memset(void*, int, unsigned);
extern char* strcpy(char*, const char*);
extern unsigned strlen(const char*);
#pragma intrinsic(memset, strcpy, strlen)
extern int sprintf(char*, const char*, ...);
extern void AbortCompiler(const char*, ...);
extern void PrintCompilerMessage(const char*, ...);

extern int g_nAllocatedBytes;
extern int g_nLastReportedBytes;
extern int g_bLogMemory;
extern int g_nLastTimerSecond;

static inline void LogMemoryUsage() {
    if (g_bLogMemory) {
        int diff = g_nAllocatedBytes - g_nLastReportedBytes;
        if (diff < 0) diff = -diff;
        if (diff > 0x20000) {
            g_nLastReportedBytes = g_nAllocatedBytes;
            g_nLastTimerSecond = -1;
            char buf[256];
            sprintf(buf, "Memory in use: %ik\n", g_nAllocatedBytes / 1000);
            PrintCompilerMessage(buf, 1);
        }
    }
}

void* AllocateCompilerMemory(unsigned size) {
    size += 4;
    char* p = (char*)malloc(size);
    if (!p) AbortCompiler("Insufficient memory.");
    memset(p, 0, size);
    g_nAllocatedBytes += size;
    *(int*)p = size;
    p += 4;
    LogMemoryUsage();
    return p;
}

void* ReallocateCompilerMemoryTracked(void* ptr, int size);

#pragma inline_depth(0)
void* ReallocateCompilerMemory(void* ptr, unsigned size) {
    return ReallocateCompilerMemoryTracked(ptr, (int)size);
}
#pragma inline_depth()

void* ReallocateCompilerMemoryTracked(void* ptr, int size) {
    if (ptr) {
        g_nAllocatedBytes -= *((int*)ptr - 1);
    }
    char* p = (char*)realloc(ptr ? (char*)ptr - 4 : 0, size + 4);
    if (!p) AbortCompiler("Insufficient memory. (%d bytes)", size);
    g_nAllocatedBytes += size;
    *(int*)p = size;
    p += 4;
    LogMemoryUsage();
    return p;
}

void FreeCompilerMemory(void* ptr) {
    g_nAllocatedBytes -= *((int*)ptr - 1);
    if (g_bLogMemory) {
        int diff = g_nAllocatedBytes - g_nLastReportedBytes;
        if (diff < 0) diff = -diff;
        if (diff > 0x20000) {
            g_nLastTimerSecond = -1;
            g_nLastReportedBytes = g_nAllocatedBytes;
            char buf[256];
            sprintf(buf, "Memory in use: %ik\n", g_nAllocatedBytes / 1000);
            PrintCompilerMessage(buf, 1);
        }
    }
    free((int*)ptr - 1);
}

char* DuplicateCompilerString(const char* text) {
    char* dst = (char*)AllocateCompilerMemory(strlen(text) + 1);
    strcpy(dst, text);
    return dst;
}
}

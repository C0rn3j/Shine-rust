#include "network_schedule.h"
#include "static_arrays.h"

struct _iobuf;

// Same console variable layout and registration entry as network_schedule.cpp.
struct NetworkCvar {
    char *name, *defaultValue;
    int flags;
    float numericValue;
    int integerValue;
    char* stringValue;
    NetworkCvar *next, *prev, *modifiedNext, *modifiedPrev;
    void ConsoleVariableRegister();
    void ConsoleVariableSetFloatValue(float);
};

extern "C" {
extern ShineEngineHost* g_pEngineHost;
void __cdecl SPI_jnmInit();
void* __cdecl memcpy(void*, const void*, unsigned int);
unsigned int __cdecl strlen(const char*);
char* __cdecl strcat(char*, const char*);
int __cdecl strcmp(const char*, const char*);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) unsigned int __cdecl fread(void*, unsigned int, unsigned int, _iobuf*);
__declspec(dllimport) int __cdecl fseek(_iobuf*, long, int);
__declspec(dllimport) long __cdecl ftell(_iobuf*);
#pragma intrinsic(memcpy, strlen, strcat, strcmp)

// argv[argc] is a single space, including after the six safe-mode options.
char* g_argSentinel = " ";
NetworkCvar g_cvar_registered = {"registered", "0"};
char* g_safeArgs[] = {"-stdvid", "-nolan", "-nosound", "-nocdaudio", "-nojoy", "-nomouse"};

float (__cdecl *g_pfnLittle_float)(float), (__cdecl *g_pfnBig_float)(float);
int (__cdecl *g_pfnLittle_long)(int), (__cdecl *g_pfnBig_long)(int);
short (__cdecl *g_pfnLittle_short)(short), (__cdecl *g_pfnBig_short)(short);
int g_bigEndian;
char* g_argStorage[50 + 6 + 1];
char** g_ppArgv;
int g_nArgc;
char g_szParsed_text_token[1024];

// 0x10124860
short __cdecl SwapInt16Endianness(short value) {
    unsigned char low = value & 255;
    unsigned char high = (value >> 8) & 255;
    return (low << 8) + high;
}

// 0x10124880
short __cdecl ReturnInt16Unchanged(short value) {
    return value;
}

// 0x10124890
int __cdecl SwapInt32Endianness(int value) {
    unsigned char a = value & 255;
    unsigned char b = (value >> 8) & 255;
    unsigned char c = (value >> 16) & 255;
    unsigned char d = (value >> 24) & 255;
    return (a << 24) + (b << 16) + (c << 8) + d;
}

// 0x101248d0
int __cdecl ReturnInt32Unchanged(int value) {
    return value;
}

// 0x101248e0
float __cdecl SwapFloatEndianness(float value) {
    union {
        float f;
        unsigned char bytes[4];
    } in, out;
    in.f = value;
    out.bytes[0] = in.bytes[3];
    out.bytes[1] = in.bytes[2];
    out.bytes[2] = in.bytes[1];
    out.bytes[3] = in.bytes[0];
    return out.f;
}

// 0x10124910
float __cdecl ReturnFloatUnchanged(float value) {
    return value;
}

// 0x10124920: callers must keep tokens within the shared buffer.
char* __cdecl ParseNextTextToken(char* cursor) {
    int c, len = 0;
    g_szParsed_text_token[0] = 0;
    if (!cursor)
        return 0;

skipSpace:
    while ((c = (unsigned char)*cursor) <= ' ') {
        if (!c)
            return 0;
        ++cursor;
    }
    if (c == '/' && cursor[1] == '/') {
        while (*cursor && *cursor != '\n')
            ++cursor;
        goto skipSpace;
    }
    if (c == '"') {
        ++cursor;
        while (1) {
            c = *cursor++;
            if (c == '"' || !c) {
                g_szParsed_text_token[len] = 0;
                return cursor;
            }
            g_szParsed_text_token[len++] = c;
        }
    }
    if (c == '{' || c == '}' || c == ')' || c == '(' || c == '\'' || c == ':') {
        g_szParsed_text_token[len++] = c;
        g_szParsed_text_token[len] = 0;
        return cursor + 1;
    }
    do {
        g_szParsed_text_token[len] = c;
        c = (unsigned char)*++cursor;
        ++len;
        if (c == '{' || c == '}' || c == ')' || c == '(' || c == '\'' || c == ':')
            break;
    } while (c > ' ');
    g_szParsed_text_token[len] = 0;
    return cursor;
}

// 0x10124a20
int __cdecl CommandLineFindArgument(char* name) {
    for (int i = 1; i < g_nArgc; ++i) {
        if (g_ppArgv[i] && !_stricmp(name, g_ppArgv[i]))
            return i;
    }
    return 0;
}

// 0x10124a70: both slash converters take the destination first.
void __cdecl PathCopyWithForwardSlashes(char* dst, const char* src) {
    while (*src) {
        if (*src == '\\')
            *dst = '/';
        else
            *dst = *src;
        ++dst;
        ++src;
    }
    *dst = 0;
}

// 0x10124aa0
void __cdecl PathCopyWithBackslashes(char* dst, const char* src) {
    while (*src) {
        if (*src == '/')
            *dst = '\\';
        else
            *dst = *src;
        ++dst;
        ++src;
    }
    *dst = 0;
}

static inline int StringsEqual(const char* a, const char* b) {
    while (1) {
        if (*a != *b)
            return 0;
        if (!*a)
            return 1;
        ++a;
        ++b;
    }
}

// 0x10124ad0
void __cdecl InitializeCommandLineArguments(int argc, char** argv) {
    int safe = 0;
    for (g_nArgc = 0; g_nArgc < 50 && g_nArgc < argc; ++g_nArgc) {
        g_argStorage[g_nArgc] = argv[g_nArgc];
        if (StringsEqual("-safe", argv[g_nArgc]))
            safe = 1;
    }
    if (safe) {
        for (int i = 0; i < 6; ++i)
            g_argStorage[g_nArgc++] = g_safeArgs[i];
    }
    g_argStorage[g_nArgc] = g_argSentinel;
    g_ppArgv = g_argStorage;
}

// 0x10124b80
void __cdecl InitializeCommandCallbacks_10124b80() {
    unsigned char order[2];
    order[0] = 1;
    order[1] = 0;
    if (*(short*)order == 1) {
        g_bigEndian = 0;
        g_pfnBig_short = SwapInt16Endianness;
        g_pfnLittle_short = ReturnInt16Unchanged;
        g_pfnBig_long = SwapInt32Endianness;
        g_pfnLittle_long = ReturnInt32Unchanged;
        g_pfnBig_float = SwapFloatEndianness;
        g_pfnLittle_float = ReturnFloatUnchanged;
    } else {
        g_bigEndian = 1;
        g_pfnBig_short = ReturnInt16Unchanged;
        g_pfnLittle_short = SwapInt16Endianness;
        g_pfnBig_long = ReturnInt32Unchanged;
        g_pfnLittle_long = SwapInt32Endianness;
        g_pfnBig_float = ReturnFloatUnchanged;
        g_pfnLittle_float = SwapFloatEndianness;
    }
    g_cvar_registered.ConsoleVariableRegister();
    // The path command points to the shared empty callback at 0x100041f0.
    reinterpret_cast<NetworkCommandView*>(&g_commandBuffer)->CommandRegister("path", SPI_jnmInit);
}

static inline void* AllocateBuffer(int size) {
    if (!size)
        return 0;
    return g_pMemoryAllocator->Allocate(size, (unsigned)"sizebuf");
}

// 0x10124c40
void __cdecl SizeBufferInitialize(ShineSizeBuffer* buffer, int size) {
    if (size < 256)
        size = 256;
    buffer->data = (unsigned char*)AllocateBuffer(size);
    buffer->capacity = size;
    buffer->used = 0;
    buffer->bit_offset = 0;
}

// 0x10124c90
void __cdecl SizeBufferClear(ShineSizeBuffer* buffer) {
    buffer->used = 0;
    buffer->bit_offset = 0;
}

// 0x10124ca0: reset the cursors and read error, preserving the write overflow flag.
void __cdecl SizeBufferResetExtended(ShineSizeBuffer* buffer) {
    buffer->used = 0;
    buffer->read_overflow = 0;
    buffer->read_byte_position = 0;
    buffer->bit_offset = 0;
}

// 0x10124cc0
void* __cdecl SizeBufferGetSpace(ShineSizeBuffer* buffer, int size) {
    if (buffer->used + size > buffer->capacity) {
        if (!buffer->allow_overflow)
            g_pEngineHost->ErrorFormatted("MSG_GetSpace: overflow without allowoverflow set\n");
        if (size > buffer->capacity)
            g_pEngineHost->ErrorFormatted("MSG_GetSpace: %i is > full buffer size\n", size);
        buffer->overflowed = 1;
        g_pEngineHost->PrintFormatted(3, "SZ_GetSpace: overflow\n");
        SizeBufferResetExtended(buffer);
    }
    unsigned char* space = buffer->data + buffer->used;
    buffer->used += size;
    return space;
}

// 0x10124d40
void __cdecl SizeBufferWrite(ShineSizeBuffer* buffer, const void* data, int size) {
    memcpy(SizeBufferGetSpace(buffer, size), data, size);
}

static inline void CopyStringBytes(void* dst, const void* src, int count) {
    if (!(((unsigned)dst | count | (unsigned)src) & 3)) {
        int words = count >> 2;
        for (int i = 0; i < words; ++i)
            ((int*)dst)[i] = ((const int*)src)[i];
    } else {
        for (int j = 0; j < count; ++j)
            ((char*)dst)[j] = ((const char*)src)[j];
    }
}

static inline int StringLength(const char* text) {
    int len = 0;
    while (text[len])
        ++len;
    return len;
}

// 0x10124d70
void __cdecl SizeBufferAppendCString(ShineSizeBuffer* buffer, const char* text) {
    int len = StringLength(text) + 1;
    // The original checks the preceding byte even when used is zero.
    if (buffer->data[buffer->used - 1])
        CopyStringBytes(SizeBufferGetSpace(buffer, len), text, len);
    else
        CopyStringBytes((char*)SizeBufferGetSpace(buffer, len - 1) - 1, text, len);
}

// 0x10124e30
unsigned char* __cdecl SizeBufferFindCString(ShineSizeBuffer* buffer, const char* needle) {
    if (!needle || !buffer)
        return 0;
    unsigned char first = *needle;
    for (int i = 0; i < buffer->used - 1; ++i) {
        if (buffer->data[i] && first == buffer->data[i] && !strcmp((char*)buffer->data + i, needle))
            return buffer->data + i;
    }
    return 0;
}

// 0x10124ec0
void __cdecl PathCopyWithoutExtensionUnbounded(const char* src, char* dst) {
    while (*src) {
        if (*src == '.' && src[1] != '.' && src[1] != '/' && src[1] != '\\')
            break;
        *dst++ = *src++;
    }
    *dst = 0;
}

// 0x10124f00: only a forward slash ends the backward scan.
void __cdecl PathAppendDefaultExtensionUnbounded(char* path, const char* extension) {
    char* cursor = path + strlen(path) - 1;
    while (*cursor != '/' && cursor != path) {
        if (*cursor == '.')
            return;
        --cursor;
    }
    strcat(path, extension);
}

// 0x10124f60
void __cdecl FileReadExactOrLog(_iobuf* file, void* buffer, unsigned int count) {
    if (fread(buffer, 1, count, file) != count)
        g_pEngineHost->PrintFormatted(5, "File read failure");
}

// 0x10124fa0
long __cdecl FileGetLengthPreservePosition(_iobuf* file) {
    long position = ftell(file);
    fseek(file, 0, 2);
    long length = ftell(file);
    fseek(file, position, 0);
    return length;
}

} // extern "C"

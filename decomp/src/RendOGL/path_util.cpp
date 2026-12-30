extern "C" {
struct _iobuf;
__declspec(dllimport) long __cdecl ftell(_iobuf*);
__declspec(dllimport) int __cdecl fseek(_iobuf*, long, int);
__declspec(dllimport) int __cdecl vsprintf(char*, const char*, char*);
unsigned int __cdecl strlen(const char*);
char* __cdecl strcat(char*, const char*);
extern char g_shared_string_buffer[];

// 0x20041cb0
const char* FindLastForwardSlashBasename(const char* path) {
    const char* name = path;
    for (; *path; ++path)
        if (*path == '/') name = path + 1;
    return name;
}

// 0x20041cd0
void CopyPathWithForwardSlashes(char* dst, const char* src) {
    for (; *src; ++dst, ++src) {
        if (*src == '\\') *dst = '/';
        else *dst = *src;
    }
    *dst = 0;
}

// 0x20041d00: on Win32 the first unnamed argument follows fmt on the stack.
char* FormatIntoSharedStringBuffer(const char* fmt, ...) {
    vsprintf(g_shared_string_buffer, fmt, (char*)(&fmt + 1));
    return g_shared_string_buffer;
}

// 0x20041d20
void CopyPathWithBackslashes(char* dst, const char* src) {
    for (; *src; ++dst, ++src) {
        if (*src == '/') *dst = '\\';
        else *dst = *src;
    }
    *dst = 0;
}

} // extern "C"

// 0x20041d50: unlike the slash conversion helpers, source comes first.
void CopyPathBeforeExtensionLikeDot(const char* src, char* dst) {
    for (; *src; ++dst, ++src) {
        if (*src == '.' && src[1] != '.' && src[1] != '/' && src[1] != '\\')
            break;
        *dst = *src;
    }
    *dst = 0;
}

// 0x20041d90
void AppendExtensionIfMissing(char* path, const char* suffix) {
    char* p = path + strlen(path) - 1;
    while (*p != '/' && *p != '\\' && p != path) {
        if (*p == '.') return;
        --p;
    }
    strcat(path, suffix);
}

// 0x20041df0
extern "C" long GetFileLengthPreservePosition(_iobuf* file) {
    long old = ftell(file);
    fseek(file, 0, 2);
    long length = ftell(file);
    fseek(file, old, 0);
    return length;
}

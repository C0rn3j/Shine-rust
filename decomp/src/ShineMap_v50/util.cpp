typedef char* va_list;
#define _INTSIZEOF(n) ((sizeof(n) + sizeof(int) - 1) & ~(sizeof(int) - 1))
#define va_start(ap,v) (ap = (va_list)&v + _INTSIZEOF(v))
#define va_end(ap) (ap = (va_list)0)

typedef struct _iobuf FILE;

extern "C" {
extern char* strcpy(char*, const char*);
extern char* strcat(char*, const char*);
extern unsigned strlen(const char*);
#pragma intrinsic(strcpy, strcat, strlen)
extern int sprintf(char*, const char*, ...);
extern int vsprintf(char*, const char*, va_list);
extern int printf(const char*, ...);
extern FILE* fopen(const char*, const char*);
extern int fclose(FILE*);
extern long ftell(FILE*);
extern int fseek(FILE*, long, int);
extern unsigned fread(void*, unsigned, unsigned, FILE*);
extern int fprintf(FILE*, const char*, ...);
extern int fflush(FILE*);
extern __declspec(noreturn) void exit(int);
extern int _mkdir(const char*);
extern int* _errno();
extern char* strerror(int);
extern int time(int*);

extern void* AllocateCompilerMemory(unsigned);
extern void RestoreConsoleState();
extern void PrintCompilerMessage(const char*, ...);
extern void PrintCompilerWarning(const char*, ...);
extern void WriteFormattedLogLine(FILE*, const char*, ...);

extern FILE* g_pLogFile;
extern char g_szGamePath[];
extern char g_szExpandBuffer[];
extern char g_szFileNameBuffer[];

void AbortCompiler(const char* format, ...) {
    char buf[1024];
    va_list args;
    va_start(args, format);
    vsprintf(buf, format, args);
    va_end(args);
    if (g_pLogFile) {
        WriteFormattedLogLine(g_pLogFile, "\n");
        WriteFormattedLogLine(g_pLogFile, "---- Error ----\n");
        WriteFormattedLogLine(g_pLogFile, "%s\n", buf);
        fprintf(g_pLogFile, "--------------------------------\n");
        fflush(g_pLogFile);
    }
    RestoreConsoleState();
    printf("**** Error ****\n");
    printf("Aborting ShineMap: ");
    printf("%s\n", buf);
    exit(1);
}

void AbortCompilerFormatted(const char* fmt, ...) {
    char buf[1024];
    va_list args;
    va_start(args, fmt);
    vsprintf(buf, fmt, args);
    va_end(args);
    AbortCompiler(buf);
}

void PrintCompilerDiagnostic(int level, const char* format, ...) {
    char buf[1024];
    va_list args;
    va_start(args, format);
    vsprintf(buf, format, args);
    va_end(args);
    if (level != 3) {
        PrintCompilerMessage(buf);
        return;
    }
    PrintCompilerWarning(buf);
}

void CreateDirectoryTree(const char* path) {
    char buf[1024];
    strcpy(buf, path);
    strlen(path);
    strcat(buf, "/");
    char* p = buf;
    if (buf[1] == ':') p = buf + 2;
    for (char* s = p + 1; *s; s++) {
        char c = *s;
        if (c == '/' || c == '\\') {
            *s = 0;
            if (_mkdir(p) == -1 && *_errno() != 17) {
                AbortCompiler("mkdir %s: %s", p, strerror(*_errno()));
            }
            *s = c;
        }
    }
}

double GetTimerSeconds() {
    int t;
    time(&t);
    return (double)t;
}

void ResolveCompilerDataPath(const char* subDir, const char* name, char* outPath) {
    if (name) {
        strcpy(outPath, name);
        int len = strlen(name);
        if (name[len - 1] != '/' && name[len - 1] != '\\') {
            strcat(outPath, "/");
        }
        strcat(outPath, subDir);
        return;
    }
    strcpy(outPath, subDir);
}

char* ExpandGameRelativePath(char* relPath) {
    if (!g_szGamePath) AbortCompiler("ExpandPath called without sdir set");
    if (relPath[0] == '/' || relPath[0] == '\\' || relPath[1] == ':') {
        return relPath;
    }
    sprintf(g_szExpandBuffer, "%s%s", g_szGamePath, relPath);
    return g_szExpandBuffer;
}

int CompareStringsPrefixNoCase(const char* left, const char* right, int count) {
    int c1, c2;
    while (1) {
        c1 = *left++;
        c2 = *right++;
        if (!count--) return 0;
        if (c1 != c2) {
            if (c1 >= 'a' && c1 <= 'z') c1 -= 32;
            if (c2 >= 'a' && c2 <= 'z') c2 -= 32;
            if (c1 != c2) return -1;
        }
        if (!c1) return 0;
    }
}

static inline unsigned FileLength(FILE* f) {
    long pos = ftell(f);
    fseek(f, 0, 2);
    unsigned end = ftell(f);
    fseek(f, pos, 0);
    return end;
}

unsigned LoadFileToBuffer(const char* path, void** outBuf, int allowMissing, int* outSize) {
    FILE* f = fopen(path, "rb");
    if (!f) {
        *outBuf = 0;
        return (unsigned)-1;
    }
    unsigned size = FileLength(f);
    void* buf = AllocateCompilerMemory(size + 1);
    ((char*)buf)[size] = 0;
    if (fread(buf, 1, size, f) != size) {
        AbortCompiler("File read failure");
    }
    fclose(f);
    *outBuf = buf;
    return size;
}

void StripExtensionInPlace(char* path) {
    int i = strlen(path) - 1;
    while (i > 0 && path[i] != '.') {
        i--;
        if (path[i] == '/') return;
    }
    if (i) path[i] = 0;
}

char* ExtractFileName(const char* path) {
    int i = 0;
    const char* p = path + strlen(path) - 1;
    while (p != path && p[-1] != '/' && p[-1] != '\\') p--;
    while (*p) {
        g_szFileNameBuffer[i++] = *p++;
    }
    g_szFileNameBuffer[i] = 0;
    return g_szFileNameBuffer;
}

void SetDefaultFileExtension(char* path, const char* ext) {
    const char* p = path + strlen(path) - 1;
    while (*p != '/' && p != path) {
        if (*p == '.') return;
        p--;
    }
    strcat(path, ext);
}

short LittleShortIdentity(short value) { return value; }
int LittleLongIdentity(int value) { return value; }
float LittleFloatIdentity(float value) { return value; }

void ConvertBackslashesToSlashes(char* dst, const char* src) {
    while (*src) {
        if (*src == '\\') *dst = '/';
        else *dst = *src;
        dst++;
        src++;
    }
    *dst = 0;
}

void ConvertSlashesToBackslashes(char* dst, const char* src) {
    while (*src) {
        if (*src == '/') *dst = '\\';
        else *dst = *src;
        dst++;
        src++;
    }
    *dst = 0;
}

const char* ExtractFileBaseName(const char* path) {
    const char* base = path;
    while (*path) {
        if (*path == '/') base = path + 1;
        path++;
    }
    return base;
}

void StripFileExtension(const char* src, char* dst) {
    while (*src) {
        if (*src == '.' && src[1] != '.' && src[1] != '/' && src[1] != '\\') break;
        *dst++ = *src++;
    }
    *dst = 0;
}
}

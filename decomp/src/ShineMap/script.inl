struct MapScript {
    char filename[1024];
    char* buffer;
    char* cursor;
    char* end;
    int line;
};

extern "C" {

extern char* strcpy(char* dst, const char* src);
extern int strcmp(const char* lhs, const char* rhs);
extern double atof(const char* text);
extern char* ExpandGameRelativePath(char* path);
extern int LoadFileToBuffer(const char* path, void** buffer);
extern void PrintCompilerMessage(const char* format, ...);
extern void AbortCompiler(const char* format, ...);
extern int ReadScriptToken(int crossLine);

extern MapScript g_aScripts[];
extern MapScript* g_pScript;
extern char g_szScriptToken[1024];
extern int g_bEndOfScript;
extern int g_bTokenReady;
extern int g_nScriptLine;

static inline void StartScript(int size) {
    g_pScript->line = 1;
    g_pScript->cursor = g_pScript->buffer;
    g_pScript->end = g_pScript->buffer + size;
    g_bEndOfScript = 0;
    g_bTokenReady = 0;
}

static inline int LoadMapScript(char* path) {
    g_pScript = &g_aScripts[1];
    strcpy(g_pScript->filename, ExpandGameRelativePath(path));
    return LoadFileToBuffer(g_pScript->filename, (void**)&g_pScript->buffer);
}

#ifdef SHINEMAP_V51
int OpenMapScript(char* path) {
    int size = LoadMapScript(path);
    if (size >= 0) {
        PrintCompilerMessage("entering %s\n", g_pScript->filename);
        StartScript(size);
        return 1;
    }
    return 0;
}
#else
void OpenMapScript(char* path) {
    int size = LoadMapScript(path);
    PrintCompilerMessage("entering %s\n", g_pScript->filename);
    StartScript(size);
}
#endif

void OpenMemoryScript(char* buffer, int size) {
    g_pScript = &g_aScripts[1];
    strcpy(g_pScript->filename, "memory buffer");
    g_pScript->buffer = buffer;
    StartScript(size);
}

void UnreadScriptToken() {
    g_bTokenReady = 1;
}

int HasTokenOnLine() {
    char* p = g_pScript->cursor;
    if (p >= g_pScript->end) return 0;
    while (*p <= ' ') {
        if (*p == '\n') return 0;
        if (++p == g_pScript->end) return 0;
    }
    if (*p == ';' || (*p == '/' && p[1] == '/')) return 0;
    return 1;
}

static inline void MatchToken(const char* expected) {
    ReadScriptToken(1);
    if (strcmp(g_szScriptToken, expected))
        AbortCompiler("MatchToken( \"%s\" ) failed at line %i", g_szScriptToken, g_nScriptLine);
}

void ParseFloatVector(int count, float* outVec) {
    MatchToken("(");
    for (int i = 0; i < count; ++i) {
        ReadScriptToken(0);
        outVec[i] = (float)atof(g_szScriptToken);
    }
    MatchToken(")");
}

} // extern "C"

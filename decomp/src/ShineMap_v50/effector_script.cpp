#include "../ShineMap/effector.h"

extern "C" {
char* __cdecl strchr(const char*, int);
char* __cdecl strncpy(char*, const char*, unsigned int);
int __cdecl _strnicmp(const char*, const char*, unsigned int);
int __cdecl _stricmp(const char*, const char*);
int __cdecl sscanf(const char*, const char*, ...);
int __cdecl isalpha(int);
char* __cdecl strcpy(char*, const char*);
unsigned int __cdecl strlen(const char*);
#pragma intrinsic(strcpy, strlen)

static char* g_szScriptDelimiters = " ";
static int g_nCommentNestDepth;
char* g_pEffectorScriptErrorContext;
int g_nScriptColorBgrSwap;

static inline void SkipScriptWhitespaceAndDelimiters(char** cursor, const char* delimiters) {
    char ch;
    while ((ch = **cursor) != 0) {
        if (ch >= ' ') {
            const char* p = delimiters;
            while (*p && ch != *p) ++p;
            if (!*p) break;
        }
        ++*cursor;
    }
}

static inline char* ExtractScriptDelimitedText(char** cursor, char open, char close) {
    if (!**cursor || **cursor != open) return 0;
    char* start = ++*cursor;
    int depth = 1;
    if (open == close) open = 0;
    while (**cursor) {
        if (**cursor == open) ++depth;
        else if (**cursor == close) {
            if (!--depth) {
                **cursor = 0;
                ++*cursor;
                break;
            }
        }
        ++*cursor;
    }
    return start;
}

static inline char* ExtractScriptAssignmentValue(char** cursor) {
    ++*cursor;
    SkipScriptWhitespaceAndDelimiters(cursor, g_szScriptDelimiters);
    char* start = *cursor;
    char ch;
    while ((ch = **cursor) != 0 && ch > ' ')
        ++*cursor;
    **cursor = 0;
    if (ch) ++*cursor;
    return start;
}

// @va name=SkipEffectorComments v50=0x00443ad0 v51=0x0044da10
void __cdecl SkipEffectorComments(char** cursor) {
    for (;;) {
        int kind;
        if (**cursor == ';') kind = 1;
        else if (**cursor == '/' && (*cursor)[1] == '/') kind = 2;
        else if (**cursor == '/' && (*cursor)[1] == '*') kind = 3;
        else return;
        switch (kind) {
        case 1:
            *cursor = strchr(*cursor, '\n');
            SkipScriptWhitespaceAndDelimiters(cursor, g_szScriptDelimiters);
            break;
        case 2:
            *cursor = strchr(*cursor, '\n');
            SkipScriptWhitespaceAndDelimiters(cursor, g_szScriptDelimiters);
            break;
        case 3:
            g_nCommentNestDepth = 0;
            while ((*cursor = strchr(*cursor, '*')) != 0) {
                if ((*cursor)[-1] == '/') {
                    ++*cursor;
                    ++g_nCommentNestDepth;
                } else if ((*cursor)[1] == '/') {
                    *cursor += 2;
                    --g_nCommentNestDepth;
                } else ++*cursor;
                if (!g_nCommentNestDepth) break;
            }
            SkipScriptWhitespaceAndDelimiters(cursor, g_szScriptDelimiters);
            break;
        }
    }
}

// @va name=ReadEffectorDirective v50=0x00443c80 v51=0x0044dbc0
int __cdecl ReadEffectorDirective(char** cursor, EffectorKeyword* key,
                                  char** quotedName, char** value) {
    SkipScriptWhitespaceAndDelimiters(cursor, g_szScriptDelimiters);
    SkipEffectorComments(cursor);
    if (!**cursor) return -2;
    EffectorKeyword* keywords = key;
    for (; key->id; ++key)
        if (!_strnicmp(key->text, *cursor, strlen(key->text))) break;
    if (!key->id) {
        char token[65];
        char* end = strchr(*cursor, '\n');
        strncpy(token, *cursor, end - *cursor);
        token[end - *cursor] = 0;
        *cursor = end;
        if (g_pEffectorScriptErrorContext)
            PrintCompilerDiagnostic(17, g_pEffectorScriptErrorContext);
        PrintCompilerDiagnostic(3,
            "Found token '%s' which was not one of the list (Skipping).\n", token);
        for (; keywords->id; ++keywords)
            PrintCompilerDiagnostic(16, "    %s\n", keywords->text);
        return 0;
    }
    *cursor += strlen(key->text);
    SkipScriptWhitespaceAndDelimiters(cursor, g_szScriptDelimiters);
    *quotedName = ExtractScriptDelimitedText(cursor, '\'', '\'');
    SkipScriptWhitespaceAndDelimiters(cursor, g_szScriptDelimiters);
    if (**cursor == '=') *value = ExtractScriptAssignmentValue(cursor);
    else {
        *value = ExtractScriptDelimitedText(cursor, '(', ')');
        if (!*value) *value = ExtractScriptDelimitedText(cursor, '{', '}');
    }
    return key->id;
}

// @va name=ParseEffectorFloat v50=0x00443fb0 v51=0x0044df90
float __cdecl ParseEffectorFloat(char* text) {
    float value;
    sscanf(text, "%f", &value);
    return value;
}

// @va name=ParseEffectorInteger v50=0x00443fd0 v51=0x0044dfb0
int __cdecl ParseEffectorInteger(char* text) {
    int value;
    sscanf(text, "%i", &value);
    return value;
}

// @va name=ParseEffectorVec3 v50=0x00443ff0 v51=0x0044dfd0
void __cdecl ParseEffectorVec3(char* text, float* outVec) {
    sscanf(text, "%f %f %f", outVec, outVec + 1, outVec + 2);
}

} // extern "C"

// @va sym=??4OGLColorRGBA@@QAE?AU0@ABU0@@Z name=Color4f::CopyRect4 v50=0x0042b6f0 v51=0x0042c2d0
OGLColorRGBA OGLColorRGBA::operator=(const OGLColorRGBA& rhs) {
    r = rhs.r;
    g = rhs.g;
    b = rhs.b;
    a = rhs.a;
    return *this;
}

OGLNamedColor g_aNamedColors[] = {
#include "../../include/ogl_named_colors.inc"
};

static inline float ClampColorChannel(float value, float lo, float hi) {
    return value < lo ? lo : (value < hi ? value : hi);
}

// @va name=ParseEffectorColorOrRgba v50=0x004453e0 v51=0x0044efc0
extern "C" void __cdecl ParseEffectorColorOrRgba(char* text, float* outColor) {
    if (!text) {
        outColor[0] = 0.988235f;
        outColor[1] = 0.988235f;
        outColor[2] = 0.988235f;
        outColor[3] = 1.0f;
        return;
    }
    if (isalpha(*text)) {
        char name[64], prefix[64];
        int i = 0;
        float scale = 1.0f;
        strcpy(name, text);
        if (strchr(text, '*')) {
            for (; text[i] != '*' && text[i] != ' '; ++i)
                prefix[i] = text[i];
            prefix[i] = 0;
            if (text[i] == ' ')
                while (text[i] != '*') ++i;
            ++i;
            while (text[i] == ' ') ++i;
            scale = ParseEffectorFloat(text + i);
            strcpy(name, prefix);
        }
        for (i = 0; g_aNamedColors[i].name; ++i) {
            if (!_stricmp(g_aNamedColors[i].name, name)) {
                *(OGLColorRGBA*)outColor = g_aNamedColors[i].color;
                if (scale != 1.0f) {
                    outColor[0] *= scale;
                    outColor[1] *= scale;
                    outColor[2] *= scale;
                }
                if (g_nScriptColorBgrSwap) {
                    float blue = outColor[2];
                    outColor[2] = outColor[0];
                    outColor[0] = blue;
                }
                return;
            }
        }
    }
    switch (sscanf(text, "%f %f %f %f", outColor, outColor + 1, outColor + 2, outColor + 3)) {
    case 0: outColor[0] = outColor[1] = outColor[2] = outColor[3] = 1.0f; break;
    case 1: outColor[1] = outColor[2] = outColor[3] = 1.0f; break;
    case 2: outColor[2] = outColor[3] = 1.0f; break;
    case 3: outColor[3] = 1.0f; break;
    }
    float r = ClampColorChannel(outColor[0], 0.0f, 1.0f);
    outColor[0] = r;
    float g = ClampColorChannel(outColor[1], 0.0f, 1.0f);
    outColor[1] = g;
    float b = ClampColorChannel(outColor[2], 0.0f, 1.0f);
    outColor[2] = b;
    float a = ClampColorChannel(outColor[3], 0.0f, 1.0f);
    outColor[3] = a;
    if (g_nScriptColorBgrSwap) {
        outColor[0] = b;
        outColor[2] = r;
    }
}

#ifdef SHINEMAP_V51
extern "C" int __cdecl strcmp(const char*, const char*);
#pragma intrinsic(strcmp)

// @va name=Sma_ParseBoneFlag v51=0x0044def0
extern "C" int __cdecl Sma_ParseBoneFlag(const char* text) {
    if (!_stricmp(text, "yes")) return 1;
    if (!_stricmp(text, "true")) return 1;
    if (!_stricmp(text, "on")) return 1;
    return !strcmp(text, "1");
}
#endif

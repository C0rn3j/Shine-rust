#include "ogl_script.h"
#include "ogl_runtime.h"

extern "C" {
__declspec(dllimport) char* __cdecl strchr(const char*, int);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, uint);
__declspec(dllimport) int __cdecl _strnicmp(const char*, const char*, uint);
uint __cdecl strlen(const char*);
#pragma intrinsic(strlen)

char* DAT_200ad578 = " ";
int DAT_20557b94;
char* g_pEffector_script_error_context;

void __cdecl SkipScriptComments(char** cursor) {
    for (;;) {
        int kind;
        if (**cursor == ';') kind = 1;
        else if (**cursor == '/' && (*cursor)[1] == '/') kind = 2;
        else if (**cursor == '/' && (*cursor)[1] == '*') kind = 3;
        else return;
        switch (kind) {
        case 1:
            *cursor = strchr(*cursor, '\n');
            SkipScriptWhitespaceAndDelimiters(cursor, DAT_200ad578);
            break;
        case 2:
            *cursor = strchr(*cursor, '\n');
            SkipScriptWhitespaceAndDelimiters(cursor, DAT_200ad578);
            break;
        case 3:
            DAT_20557b94 = 0;
            while ((*cursor = strchr(*cursor, '*')) != 0) {
                if ((*cursor)[-1] == '/') {
                    ++*cursor;
                    ++DAT_20557b94;
                } else if ((*cursor)[1] == '/') {
                    *cursor += 2;
                    --DAT_20557b94;
                } else ++*cursor;
                if (!DAT_20557b94) break;
            }
            SkipScriptWhitespaceAndDelimiters(cursor, DAT_200ad578);
            break;
        }
    }
}

int __cdecl ParseScriptNamedToken(char** cursor, OGLScriptKeyword* key,
                                  char** name, char** value) {
    SkipScriptWhitespaceAndDelimiters(cursor, DAT_200ad578);
    SkipScriptComments(cursor);
    if (!**cursor) return -2;
    OGLScriptKeyword* keywords = key;
    for (; key->id; ++key)
        if (!_strnicmp(key->text, *cursor, strlen(key->text))) break;
    if (!key->id) {
        // The original diagnostic copies through the next newline without a length cap.
        char token[65];
        char* end = strchr(*cursor, '\n');
        strncpy(token, *cursor, end - *cursor);
        token[end - *cursor] = 0;
        *cursor = end;
        if (g_pEffector_script_error_context)
            g_pEngine_import->methods->log(g_pEngine_import, 17, g_pEffector_script_error_context);
        g_pEngine_import->methods->log(g_pEngine_import, 3,
            "Found token '%s' which was not one of the list (Skipping).\n", token);
        for (; keywords->id; ++keywords)
            g_pEngine_import->methods->log(g_pEngine_import, 16, "    %s\n", keywords->text);
        return 0;
    }
    *cursor += strlen(key->text);
    SkipScriptWhitespaceAndDelimiters(cursor, DAT_200ad578);
    *name = ExtractScriptDelimitedText(cursor, '\'', '\'');
    SkipScriptWhitespaceAndDelimiters(cursor, DAT_200ad578);
    if (**cursor == '=') *value = ExtractScriptAssignmentValue(cursor);
    else {
        *value = ExtractScriptDelimitedText(cursor, '(', ')');
        if (!*value) *value = ExtractScriptDelimitedText(cursor, '{', '}');
    }
    return key->id;
}

void __cdecl SkipScriptWhitespaceAndDelimiters(char** cursor, const char* delimiters) {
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

char* __cdecl ExtractScriptDelimitedText(char** cursor, char open, char close) {
    if (!**cursor || **cursor != open) return 0;
    char* start = ++*cursor;
    int depth = 1;
    if (open == close) open = 0;
    while (**cursor) {
        if (**cursor == open) ++depth;
        if (**cursor == close && !--depth) {
            **cursor = 0;
            ++*cursor;
            break;
        }
        ++*cursor;
    }
    return start;
}

char* __cdecl ExtractScriptAssignmentValue(char** cursor) {
    ++*cursor;
    SkipScriptWhitespaceAndDelimiters(cursor, DAT_200ad578);
    bool quoted = false;
    if (**cursor == '"') {
        ++*cursor;
        quoted = true;
    }
    char* start = *cursor;
    char ch;
    while ((ch = **cursor) != 0) {
        if (quoted) {
            if (**cursor == '"' || **cursor == '\n' || !**cursor) break;
        } else if (ch <= ' ') break;
        ++*cursor;
    }
    **cursor = 0;
    if (ch) ++*cursor;
    return start;
}
}

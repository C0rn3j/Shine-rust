#include "shine_object.h"
#include "guard.h"

extern "C" {
extern char g_szParsed_text_token[1024];
char* __cdecl ParseNextTextToken(char*);
char* __cdecl strcpy(char*, const char*);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
}
#pragma intrinsic(strcpy)

CSObjectParser::CSObjectParser() {
    count = 0;
    className[0] = 0;
}
CSObjectParser::~CSObjectParser() {}

char* CSObjectParser::Parse(char* cursor) {
    count = 0;
    className[0] = 0;
    if (!cursor)
        return 0;
    cursor = ParseNextTextToken(cursor);
    if (!cursor)
        return 0;
    if (g_szParsed_text_token[0] != '{')
        g_pEngineHost->ErrorFormatted("CProgram::mfInitObjects: found %s when expecting {", g_szParsed_text_token);
    while (true) {
        cursor = ParseNextTextToken(cursor);
        if (g_szParsed_text_token[0] == '}')
            return cursor;
        if (!cursor)
            g_pEngineHost->ErrorFormatted("CSObject::mfParse: EOF without closing brace");
        strncpy(pairs[count].key, g_szParsed_text_token, 255);
        pairs[count].key[255] = 0;
        cursor = ParseNextTextToken(cursor);
        if (!cursor)
            g_pEngineHost->ErrorFormatted("CSObject::mfParse: EOF without closing brace");
        if (g_szParsed_text_token[0] == '}')
            g_pEngineHost->ErrorFormatted("CSObject::mfParse: closing brace without data");
        if (pairs[count].key[0] == '_')
            continue;
        strncpy(pairs[count].value, g_szParsed_text_token, 255);
        pairs[count].value[255] = 0;
        if (!_stricmp("classname", pairs[count].key))
            strcpy(className, pairs[count].value);
        ++count;
    }
}

void CSObjectParser::Reset() {
    count = 0;
    className[0] = 0;
}

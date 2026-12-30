#ifndef SHINE_DECOMP_OGL_SCRIPT_H
#define SHINE_DECOMP_OGL_SCRIPT_H

struct OGLScriptKeyword {
    int id;
    const char* text;
};

extern "C" {
extern char* g_pEffector_script_error_context;
extern char* DAT_200ad578;
void __cdecl SkipScriptWhitespaceAndDelimiters(char** cursor, const char* delimiters);
void __cdecl SkipScriptComments(char** cursor);
char* __cdecl ExtractScriptDelimitedText(char** cursor, char open, char close);
char* __cdecl ExtractScriptAssignmentValue(char** cursor);
int __cdecl ParseScriptNamedToken(char** cursor, OGLScriptKeyword* keywords,
                                  char** name, char** value);
}

#endif

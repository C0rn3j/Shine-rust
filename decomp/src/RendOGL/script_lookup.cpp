#include "ogl_effector.h"
#include "ogl_names.h"
#include "ogl_script.h"
#include "ogl_word_map.h"

extern "C" {
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
uint __cdecl strlen(const char*);
void* __cdecl memcpy(void*, const void*, uint);
#pragma intrinsic(strcpy, strcat, strlen, memcpy)
float __cdecl ParseScriptFloat(const char*);
extern OGLRenderer* g_pRenderer;
int g_nEffector_script_bank;
char* DAT_2049c7e4[256];
OGLScriptKeyword DAT_200a0bf0[] = {
    {1, ".StartScript"}, {2, ".EndScript"}, {3, ".Effector"}, {4, "Version"}, {0, 0}
};
}

char** OGLEffectorManager::ParseEffectorScriptNameList(char* text) {
    try {
        int started = 0, count = 0;
        int token;
        char *name, *value;
        while ((token = ParseScriptNamedToken(&text, DAT_200a0bf0, &name, &value)) >= 0) {
            if (!started && token != 1) continue;
            switch (token) {
            case 1: started = 1; break;
            case 2:
                DAT_2049c7e4[count] = 0;
                return DAT_2049c7e4;
            case 4: {
                float version = ParseScriptFloat(value);
                if (version != 1.0) {
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "Effector Script version (%f) must be %f\n", version, 1.0);
                    return 0;
                }
                break;
            }
            case 3: {
                char* copy = new char[strlen(name) + 1];
                strcpy(copy, name);
                if (DAT_2049c7e4[count]) delete[] DAT_2049c7e4[count];
                DAT_2049c7e4[count++] = copy;
                break;
            }
            }
        }
        DAT_2049c7e4[count] = 0;
        return DAT_2049c7e4;
    } OGL_CATCH("CEffector::mfListInScript")
}

char* OGLEffectorManager::EffectorFindScriptText(char* name) {
    if (!script_hash[g_nEffector_script_bank]) return 0;
    OGLInternedNameHandle handle(name, 0);
    if (handle.id >= handle.entries.Count())
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
            "mNameIndex < mNames.Num()", "..\\..\\Shared\\Basic\\Names.h", 68);
    if (!handle.entries[handle.id])
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
            "mNames[mNameIndex]", "..\\..\\Shared\\Basic\\Names.h", 69);
    if (!handle.id) return 0;
    uint key = NameBucket(name);
    OGLEffectorScriptIndexEntry* entry = script_hash[g_nEffector_script_bank]->FindWordKeyHashMapValue(key);
    for (; entry; entry = entry->next) {
        if (handle.id != entry->name_id) continue;
        char* copy = new char[entry->text_length + 1];
        memcpy(copy, scripts[g_nEffector_script_bank][entry->file_index] + entry->text_offset,
               entry->text_length);
        copy[entry->text_length] = 0;
        return copy;
    }
    return 0;
}

OGLEffector* OGLEffectorManager::EffectorLoadAndCompileByName(char* name, OGLEffector* effect) {
    g_pEffector_script_error_context = 0;
    int saved = g_nEffector_script_bank;
    g_nEffector_script_bank = 1;
    char* text = EffectorFindScriptText(name);
    if (!text) {
        g_nEffector_script_bank = 0;
        if ((g_pRenderer->feature_flags & 6) && _stricmp(name + strlen(name) - 5, "_bump")) {
            char variant[256];
            strcpy(variant, name);
            strcat(variant, "_bump");
            text = EffectorFindScriptText(variant);
        }
        if (!text) text = EffectorFindScriptText(name);
    }
    if (text) {
        char context[64];
        char* previous = g_pEffector_script_error_context;
        sprintf(context, "Effector '%s' script error!\n", name);
        g_pEffector_script_error_context = context;
        OGLEffector* result = EffectorCompileScript(effect, text);
        g_pEffector_script_error_context = previous;
        delete[] text;
        g_nEffector_script_bank = saved;
        return result;
    }
    g_nEffector_script_bank = saved;
    return 0;
}

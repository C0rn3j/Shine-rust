#include "ogl_effector.h"
#include "ogl_names.h"
#include "ogl_script.h"
#include "ogl_word_map.h"

extern "C" {
uint __cdecl strlen(const char*);
#pragma intrinsic(strlen)
float __cdecl ParseScriptFloat(const char*);
OGLScriptKeyword DAT_200a0bc8[] = {
    {1, ".StartScript"}, {2, ".EndScript"}, {3, ".Effector"}, {4, "Version"}, {0, 0}
};

void* __cdecl RendererAllocTaggedIfNonzero(uint size, const char* tag) {
    if (!size) return 0;
    return g_ppMemory_allocator->allocate(size, tag);
}
}

// VC6 reloads the stack word after each byte store. Only its low byte
// participates in the hash on little-endian x86.
static inline uint ScriptNameBucket(const char* name) {
    uint hash = 0;
    union { int word; uchar c; };
    word = 0;
    while ((c = *name++) != 0) {
        c = (uchar)toupper(c);
        hash = UpdateNameHash(hash, (uchar)(const uint&)word);
    }
    return hash & 8191;
}

void OGLEffectorManager::EffectorIndexScriptDeclarations(char* text, int file_index) {
    try {
        int started = 0, token;
        char* start = text;
        char *name, *value;
        while ((token = ParseScriptNamedToken(&text, DAT_200a0bc8, &name, &value)) >= 0) {
            if (!started && token != 1) continue;
            switch (token) {
            case 1: started = 1; break;
            case 4: {
                float version = ParseScriptFloat(value);
                if (version != 1.0) {
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "Effector Script version (%f) must be %f\n", version, 1.0);
                    return;
                }
                break;
            }
            case 2: return;
            case 3: {
                int duplicate = 0;
                OGLInternedNameHandle handle(name, 1);
                uint key = ScriptNameBucket(name);
                OGLEffectorScriptIndexEntry* entry =
                    script_hash[g_nEffector_script_bank]->FindWordKeyHashMapValue(key);
                OGLEffectorScriptIndexEntry* head = entry;
                if (entry) {
                    for (; entry; entry = entry->next) {
                        if (handle.id == entry->name_id) {
                            g_pEngine_import->methods->log(g_pEngine_import, 3,
                                "Effector '%s' is duplicated\n", name);
                            duplicate = 1;
                            break;
                        }
                    }
                }
                if (!duplicate) {
                    entry = new OGLEffectorScriptIndexEntry;
                    entry->name_id = handle.id;
                    entry->file_index = file_index;
                    entry->text_offset = value - start;
                    entry->text_length = strlen(value);
                    entry->next = 0;
                    if (!head) {
                        script_hash[g_nEffector_script_bank]->SetWordKeyHashMapValue(key, entry);
                    } else {
                        while (head->next) head = head->next;
                        head->next = entry;
                    }
                }
                break;
            }
            }
        }
    } OGL_CATCH("CEffector::mfScanScript")
}

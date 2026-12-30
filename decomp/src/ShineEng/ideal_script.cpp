#include "ideal_object.h"
#include "entity_client.h"
#include "guard.h"
#include "path_host.h"

extern "C" {
extern CWorldEventHeap g_Ideal_ai_event_heap;
extern _iobuf* g_pBotSessionLog;
extern NetworkCvar g_cvar_ai_write_bot_log;
extern char g_szScripts_resource_path[];
int __cdecl FileLoadAllocatedNullTerminated(char*, void**);
void __cdecl WriteIdealDebugLogFileFormatted(CIdealWorld*, const char*, ...);
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);
__declspec(dllimport) int __cdecl fflush(_iobuf*);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
__declspec(dllimport) char* __cdecl _strdate(char*);
__declspec(dllimport) char* __cdecl _strtime(char*);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl _strnicmp(const char*, const char*, unsigned);
void* __cdecl memset(void*, int, unsigned);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
}
#pragma intrinsic(memset, strcpy, strcat)

template<class T>
static inline T* ResizeStorage(T* data, int count) {
    return (T*)g_pMemoryAllocator->Reallocate(data, count * sizeof(T), (unsigned)"TArray");
}

#define RESET_ARRAY(data, count, capacity, size) do { \
    count = capacity = size; \
    data = ResizeStorage(data, capacity); \
    memset(data, 0, count * sizeof(*data)); \
} while (0)

void CIdealWorld::InitializeBotIdealWorldSession() {
    SHINE_GUARD("CIdeal_AI_World::mfInit") {
        operationTraceCount = 0;
        RESET_ARRAY(operationTraces, operationTraceSlots, operationTraceCapacity, 2);
        RESET_ARRAY(objects, objectSlotCount, objectSlotCapacity, 512);
        RESET_ARRAY(freeIndices, freeIndexCount, freeIndexCapacity, 512);
        RESET_ARRAY(freeTemplates, freeTemplateIndexCount, freeTemplateIndexCapacity, 512);
        RESET_ARRAY(secondary, templateSlotCount, templateSlotCapacity, 512);
        RESET_ARRAY(operations, operationSlotCount, operationSlotCapacity, 80);
        RESET_ARRAY(operationIndices, operationIndexCount, operationIndexCapacity, 80);
        ResetIdealWorldPools();
        eventChannel = g_Ideal_ai_event_heap.AllocateChannel();
        if (!owner) return;

        int digit = GetIndexedClampedDigitFromAIString(3);
        switch (digit) {
        case 2: case 3:
            lastThinkPass = 1;
            break;
        case 4: case 5: case 6: case 7: case 8: case 9:
            lastThinkPass = digit - 2;
            break;
        default:
            lastThinkPass = 0;
        }
        if (g_cvar_ai_write_bot_log.numericValue) {
            char path[256], date[256], time[256];
            GetBotLogPath(path);
            strcat(path, ".log");
            g_pBotSessionLog = fopen(path, "w");
            _strtime(time);
            _strdate(date);
            fprintf(g_pBotSessionLog, "   Log-\xf4\xe0\xe9\xeb \xe1\xee\xf2\xe0 %s. \xd1\xee\xe7\xe4\xe0\xed %s %s.\n",
                    owner->playerState->netName, time, date);
            fprintf(g_pBotSessionLog, "_________________________________________________________________\n");
            fprintf(g_pBotSessionLog, " frame |time |             message\n");
            fflush(g_pBotSessionLog);
            fclose(g_pBotSessionLog);
        }
    } SHINE_UNGUARD
}
#undef RESET_ARRAY

void CIdealWorld::LoadBotIdealScriptFile(char* filename) {
    SHINE_GUARD("CIdeal_AI_World::mfSpawnWorld") {
        char name[256], path[256];
        bool fallback = false;
        if (!filename) {
            if (!aiFile)
                g_pEngineHost->ErrorFormatted("CIdeal_AI_World: name of AI file not found!");
            strcpy(name, aiFile);
            strcat(name, ".map");
        } else {
            strcpy(name, filename);
            strcat(name, ".map");
        }
        void* text;
        do {
            g_pRealShineApp->BuildPath(name, g_szScripts_resource_path, path);
            text = 0;
            int size = FileLoadAllocatedNullTerminated(path, &text);
            if (!text || !size) {
                if (fallback) return;
                fallback = true;
                strcpy(name, "baster.map");
            } else break;
        } while (true);
        // Load templates first; only the surviving templates supply instance defaults.
        ParseIdealScriptBlock((char*)text, false);
        DeleteIdenticalTemplates();
        ParseIdealScriptBlock((char*)text, true);
        if (text) g_pMemoryAllocator->Free(text);
    } SHINE_UNGUARD
}

static inline unsigned char NameHash(char* name) {
    if (!name) return 0;
    unsigned char hash = 0;
    char c;
    while ((c = *name++) != 0)
        hash += c & ~0x20;
    return hash;
}

void CIdealWorld::ParseIdealScriptBlock(char* text, bool instancePass) {
    CSObjectParser* parser = new CSObjectParser;
    while (text) {
        parser->Reset();
        text = parser->Parse(text);
        bool isTemplate = false;
        char* skill = 0;
        bool hasTemplate = false;
        int i;
        for (i = 0; i < parser->count; ++i) {
            char* key = parser->pairs[i].key;
            if (!_stricmp(key, "origin")) {
                *key = 0;
                continue;
            }
            if (!_stricmp(key, "template")) {
                hasTemplate = true;
                *key = 0;
                if (!_strnicmp(parser->pairs[i].value, "1", 1)) {
                    isTemplate = true;
                    continue;
                }
            }
            if (!_stricmp(key, "skill"))
                skill = parser->pairs[i].value;
        }
        if (!hasTemplate && parser->className[0] && _stricmp(parser->className, "worldspawn"))
            WriteIdealDebugLogFileFormatted(this,
                "Error? \xd3 \xee\xe1\xfa\xe5\xea\xf2\xe0 %s \xed\xe5 \xed\xe0\xe9\xe4\xe5\xed \xef\xe0\xf0\xe0\xec\xe5\xf2\xf0 'template'\n",
                parser->className);
        if (!isTemplate) {
            for (i = 0; i < parser->count; ++i)
                if (!_stricmp(parser->pairs[i].key, "skill"))
                    parser->pairs[i].key[0] = 0;
        } else if (skill && !MatchesBotSkillRanges(skill))
            continue;
        // The first pass accepts templates; the second accepts instances.
        if (((!isTemplate) ^ instancePass) || !parser->className[0]) continue;

        int index;
        CIdealObject* object;
        if (isTemplate) {
            CIdealObject**& table = secondary;
            index = AcquireTemplateIndex();
            CIdealObject** slot = &table[index];
            *slot = FindOrCreateIdealObjectByTypeName(parser->className);
            if (!table[index]) {
                freeTemplates[--freeTemplateCount] = index;
                continue;
            }
            table[index]->isTemplate = 1;
            object = table[index];
            object->bucketLink.InsertAfter(&templates[object->type]);
        } else {
            index = AcquireObjectIndex();
            CIdealObject** slot = &objects[index];
            *slot = FindOrCreateIdealObjectByTypeName(parser->className);
            if (!objects[index]) {
                freeIndices[--freeCount] = index;
                continue;
            }
            object = objects[index];
        }
        object->index = index;
        object->world = this;
        object->ApplyNamedFloats(parser);
        object->mode = NameHash(object->name);
        if (!isTemplate) {
            InitializeIdealObjectFromTemplate(object);
            object->LinkToTypeBucket();
        }
    }
    delete parser;
}

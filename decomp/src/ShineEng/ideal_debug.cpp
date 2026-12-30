#include "ideal_classes.h"
#include "ideal_cache.h"
#include "console_variables.h"
#include "entity_client.h"
#include "path_host.h"
#include "class_metadata.h"
#include "entity_geometry.h"

extern "C" {
__declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);
__declspec(dllimport) int __cdecl vsprintf(char*, const char*, char*);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
char* __cdecl strcat(char*, const char*);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned);
unsigned __cdecl strlen(const char*);
void __cdecl WriteIdealDebugLogFormatted(CIdealWorld*, const char*, ...);
void __cdecl WriteFormattedAIDebugLog(CIdealWorld*, const char*, ...);
extern CEntity** g_ppServer_entities;
extern NetworkCvar g_cvar_ai_write_bot_log;
extern NetworkCvar g_cvar_ai_write_bot_errors, g_cvar_ai_write_bot_output;
extern float g_flServer_game_time;
__declspec(dllimport) int __cdecl fflush(_iobuf*);
__declspec(dllimport) char* __cdecl _strtime(char*);
}
#pragma intrinsic(strlen, strcat)
char* GetIdealObjectTypeName(int);
extern char g_idealLogDirectory[];

void CIdealObject::FormatEntityDescription(char* dest, CEntity* e) {
    char text[128];
    if (!dest) return;
    dest[0] = 0;
    if (!e) return;
    if (e->removedOrInvalid) strcat(dest, "FREE! ");
    if (e->className) strcat(dest, e->className);
    sprintf(text, "(%i)", e->entityType);
    strcat(dest, text);
    strcat(dest, "; ");
    if (e->playerState && e->playerState->netName) {
        strcat(dest, e->playerState->netName);
        strcat(dest, "; ");
    }
    sprintf(text, "ID=%3i; Num=%3i; ", e->uniqueId, e->number);
    strcat(dest, text);
}

void CIdealObject::Slot08(int output) {
    _iobuf* file = (_iobuf*)output;
    if (!file) return;
    if (!isTemplate)
        fprintf(file, "\n        ---===<<<ALIVE OBJECT>>>===---\n");
    else
        fprintf(file, "\n        ---===<<<  TEMPLATE  >>>===---\n");
    fprintf(file, "  ---  Ideal object - %s; ", GetIdealObjectTypeName(type));
    fprintf(file, "name = %s  ---\n", name);
    if (key) {
        CEntity* e = g_ppServer_entities[entityIndex];
        if (!e || e->uniqueId != attachedId || e->removedOrInvalid)
            key = 0;
    }
    if (key) {
        fprintf(file, "AttachedSObject = 0x%p; ", key);
        fprintf(file, "%s, ", ((CEntity*)key)->className);
        fprintf(file, "(global_id = %i, Num = %i)\n", attachedId, entityIndex);
    }
    fprintf(file, "ThinkTime = %i\n", thinkInterval);
    if (thinkProcedure || thinkName) {
        fprintf(file, "think_procedure              - ");
        if (thinkProcedure) fprintf(file, "0x%p; ", thinkProcedure);
        if (thinkName) fprintf(file, "%s", world->strings[thinkName]);
        fprintf(file, "\n");
    }
    if (initProcedure || initName) {
        fprintf(file, "init_procedure               - ");
        if (initProcedure) fprintf(file, "0x%p; ", initProcedure);
        if (initName) fprintf(file, "%s", world->strings[initName]);
        fprintf(file, "\n");
    }
    if (parent) {
        fprintf(file, "parent    = 0x%p; ", parent);
        fprintf(file, "%s (", parent->name);
        fprintf(file, "%s)\n", GetIdealObjectTypeName(parent->type));
    } else {
        fprintf(file, "parent    = NULL\n", parent);
    }
    fprintf(file, "priority  = %i\n", priority);
    fprintf(file, "global_id = %5i;      ", id);
    fprintf(file, "Num = %i\n", index);
    fprintf(file, "ObjectType= %i; ", objectType);
    fprintf(file, "ObjectSubType = %i\n", subtype);
    fprintf(file, "nextthink = %f\n", nextThink);
    if (cache) cache->Dump(file);
    fprintf(file, "skill_string = ");
    if (!skill) fprintf(file, "NULL (all skills)\n");
    else fprintf(file, "%s\n", world->strings[skill]);
    if (!prototype) {
        fprintf(file, "myTemplate == NULL!!!\n");
    } else {
        fprintf(file, "myTemplate= 0x%p", prototype);
        if (prototype == this) fprintf(file, " (this)");
        fprintf(file, "\n");
        if (prototype->floatCount > 0) {
            fprintf(file, "________ AI Vars: NOfVars = %2i ________\n", prototype->floatCount);
            for (int i = 0; i < prototype->floatCount; ++i) {
                IdealNamedFloatEntry* entry = FindFloatByIndex(i);
                fprintf(file, "%3i | %11.5f | ", i, prototype->indexed[i]);
                if (entry) fprintf(file, "%s\n", entry->name);
                else fprintf(file, "   -----\n");
            }
            fprintf(file, "---------------------------------------\n");
        }
    }
    if (storage) {
        fprintf(file, "____________mData____________\n");
        fprintf(file, "Unit|ind|   int    |  float  |  pointer |short0|short1|\n");
        for (int block = 0; block < blockCount; ++block) {
            for (int slot = 0; slot < 4; ++slot) {
                int n = block * 4 + slot;
                fprintf(file, "%4i|%3i|%-10i|", block, n, GetStorageDword(n));
                fprintf(file, "%9.3f|0x%08X|", GetStorageFloat(n), GetStorageDword(n));
                fprintf(file, "%6i|%6i|\n", (short)GetStorageWord(n, 0), (short)GetStorageWord(n, 1));
            }
        }
    }
    if (isTemplate) fprintf(file, "IOUsingCounter = %i\n", useCount);
    if (extended) {
        fprintf(file, "_______Extended Data_______\n");
        extended->Slot08(output);
        fprintf(file, "____End of Extended Data___\n");
    }
}

// The file output can include either a resolved object or its script name.
#define DUMP_PROCEDURE(title, proc, scriptName) \
    if (proc || scriptName) { \
        fprintf(file, title); \
        if (proc) { \
            proc->FormatDebugDescription(text); \
            fprintf(file, "0x%p;\n      %s", proc, text); \
        } else if (scriptName) fprintf(file, "%s", scriptName); \
        fprintf(file, "\n"); \
    }

void CIdealCircumstance::Slot08(int output) {
    char text[256];
    _iobuf* file = (_iobuf*)output;
    CIdealObject::Slot08(output);
    if (!file) return;
    fprintf(file, "_____________________________________________________________________________\n");
    fprintf(file, "NOfPoints = %i\n", pointCount);
    fprintf(file, "LastPoint = %i\n", lastPoint);
    fprintf(file, "___________________________CIRUMSTANCE_POINTS___________________________\n");
    for (int i = 0; i < 8; i += 2) {
        for (int j = 0; j < 2; ++j) {
            float* v = points[i+j];
            fprintf(file, "mPoints[%2i]=%7.1f,%7.1f,%7.1f  ", i + j, v[0], v[1], v[2]);
        }
        fprintf(file, "\n");
    }
    fprintf(file, "________________________________________________________________________\n");
    DUMP_PROCEDURE("calc_procedure - ", calc, calcName)
    fprintf(file, "recalc_flags    = %u\n", (unsigned short)recalcFlags);
    fprintf(file, "min_dist        = %7.2f\n", minDistance);
    fprintf(file, "last_self_pos   = (%7.1f,%7.1f,%7.1f)\n", lastPosition[0], lastPosition[1], lastPosition[2]);
    fprintf(file, "last_value        = %7.2f\n", lastValue);
    fprintf(file, "last_time         = %7.2f\n", lastTime);
    fprintf(file, "min_pause         = %7.2f\n", minPause);
    fprintf(file, "size - %i bytes (%i); mfGetUnUsedSize - %i\n", sizeof(*this), GetClassSize(), SerializedSize());
}

void CIdealInstructionObject::Slot08(int output) {
    char text[256];
    _iobuf* file = (_iobuf*)output;
    CIdealObject::Slot08(output);
    fprintf(file, "NOfProcessing_Events - %i\n", eventCount);
    fprintf(file, "     Events types:\n");
    fprintf(file, "_________________________________________________\n");
    fprintf(file, "Event| Event SubTypes:\n");
    fprintf(file, "-----+-------------------------------------------\n");
    for (int i = 0; i < eventCount && i < 6; ++i) {
        fprintf(file, " %3i | ", types[i]);
        for (int j = 0; j < 16 && subtypes[i][j] != 255; ++j) {
            GetIdealEventTypeName(text, types[i], subtypes[i][j]);
            fprintf(file, "%i (%s), ", subtypes[i][j], text);
        }
        fprintf(file, "\n");
    }
    fprintf(file, "-------------------------------------------------\n");
    fprintf(file, "size - %i bytes (%i); mfGetUnUsedSize - %i\n", sizeof(*this), GetClassSize(), SerializedSize());
}

void CIdealObjective::Slot08(int output) {
    char text[256];
    _iobuf* file = (_iobuf*)output;
    CIdealObject::Slot08(output);
    fprintf(file, "ObjectiveHistory =");
    fprintf(file, "\n");
#define INDEXED_PROC(title, proc, idx) \
    if (proc || idx) { \
        fprintf(file, title); \
        if (proc) { \
            proc->FormatDebugDescription(text); \
            fprintf(file, "0x%p;\n      %s", proc, text); \
        } else if (idx) fprintf(file, "%s", world->strings[idx]); \
        fprintf(file, "\n"); \
    }
    INDEXED_PROC("event_entry_procedure         - ", eventEntry, eventName)
    INDEXED_PROC("processing_of_child_procedure - ", child, childName)
    INDEXED_PROC("gettargetsfild_procedure      - ", getTargets, getTargetsName)
    INDEXED_PROC("autorun_procedure             - ", autorun, autorunName)
#undef INDEXED_PROC
    DUMP_PROCEDURE("check_procedure               - ", check, checkName)
    fprintf(file, "   ...TargetsFild...\n");
    fprintf(file, "TargetsFild.targ_value = %f\n", value);
    fprintf(file, "TargetsFild.targ_time  = %f\n", time);
#define TARGET(label, obj) \
    if (obj) { \
        FormatEntityDescription(text, (CEntity*)obj); \
        fprintf(file, "TargetsFild." label " = 0x%p; %s\n", obj, text); \
    }
    TARGET("TargItem  ", item)
    TARGET("Carrying  ", carrying)
    TARGET("Enemy     ", enemy)
    TARGET("Defended  ", defended)
#undef TARGET
    fprintf(file, "TargetsFild.move_to    = %i (MOVE_TO_", moveTo);
    switch (moveTo) {
    case 0: fprintf(file, "NONE"); break;
    case 1: fprintf(file, "TARG_POI"); break;
    case 2: fprintf(file, "RPOINT"); break;
    case 3: fprintf(file, "CARRYING"); break;
    case 4: fprintf(file, "ENEMY"); break;
    case 5: fprintf(file, "DEFENDED"); break;
    case 6: fprintf(file, "TARGITEM"); break;
    }
    fprintf(file, ")\n");
    if (parentGoal) fprintf(file, "parent_objective    = 0x%p; %s\n", parentGoal, parentGoal->name);
    fprintf(file, "prev_objective      = 0x%p\n", prevGoal);
    fprintf(file, "prev_main_objective = 0x%p\n", prevMainGoal);
    int i, k;
    fprintf(file, "NOfInstructions = %i\n", instructionCount);
#define SHOW_TYPES(entry, idx, count) \
    if (entry && idx) { \
        fprintf(file, "%2i) 0x%p; %-18s (", i, entry, world->strings[idx]); \
        for (int j = 0; j < (entry)->count && j < 6; ++j) { \
            fprintf(file, " %i (", (entry)->types[j]); \
            for (k = 0; k < 16 && (entry)->subtypes[j][k] != 255; ++k) { \
                fprintf(file, "%i", (entry)->subtypes[j][k]); \
                if ((entry)->subtypes[j][k+1] != 255) fprintf(file, ", "); \
            } \
            fprintf(file, ")"); \
            if (j < (entry)->count - 1) fprintf(file, ","); \
        } \
        fprintf(file, ")\n"); \
    }
    for (i = 0; i < instructionCount; ++i)
        SHOW_TYPES((CIdealInstructionObject*)instructions[i], instructionNames[i], eventCount)
    fprintf(file, "NOfRules = %i\n", ruleCount);
    for (i = 0; i < 4; ++i)
        SHOW_TYPES((CIdealRule*)rules[i], ruleNames[i], sentenceCount)
#undef SHOW_TYPES
    fprintf(file, "NOfCircumstances = %i\n", circumstanceCount);
    for (i = 0; i < 4; ++i)
        if (circumstances[i] && circumstanceNames[i])
            fprintf(file, "%2i) 0x%p; %s\n", i, circumstances[i], world->strings[circumstanceNames[i]]);
    fprintf(file, "size - %i bytes (%i); mfGetUnUsedSize - %i\n", sizeof(*this), GetClassSize(), SerializedSize());
}
void CIdealRule::Slot08(int output) {
    char text[256];
    _iobuf* file = (_iobuf*)output;
    CIdealObject::Slot08(output);
    DUMP_PROCEDURE("evaluation_procedure - ", evaluation, evaluationName)
    fprintf(file, "NOfProcessing_Sentences = %i\n", sentenceCount);
    fprintf(file, "     Sentences types:\n");
    fprintf(file, "____________________________________________________\n");
    fprintf(file, "Sentence| Sentences SubTypes:\n");
    fprintf(file, "--------+-------------------------------------------\n");
    for (int i = 0; i < sentenceCount && i < 6; ++i) {
        fprintf(file, "   %3i  | ", types[i]);
        for (int j = 0; j < 16 && subtypes[i][j] != 255; ++j)
            fprintf(file, "%i, ", subtypes[i][j]);
        fprintf(file, "\n");
    }
    fprintf(file, "----------------------------------------------------\n");
    fprintf(file, "size - %i bytes (%i)\n", sizeof(*this), GetClassSize());
}

void CIdealSentence::Slot08(int output) {
    char text[256];
    _iobuf* file = (_iobuf*)output;
    CIdealObject::Slot08(output);
    fprintf(file, "SentFlags = %i\n", flags);
    DUMP_PROCEDURE("SentenceProcedure - ", procedure, procedureName)
    fprintf(file, "size - %i bytes (%i)\n", sizeof(*this), GetClassSize());
}
#undef DUMP_PROCEDURE

static char separators[] = " \t\n-=+\\/";

static inline int WrapLine(char* line, char* message, int start, int length) {
    bool found = false;
    int n;
    for (n = 55; n < 80 && start + n < length; ++n) {
        for (char* p = separators; *p; ++p) {
            if (message[start+n] == *p) {
                found = true;
                break;
            }
        }
        if (found) break;
    }
    if (!found) n = 60;
    bool repeat = false;
    if (found && (message[start+n] == '\\' || message[start+n] == '/' ||
                  message[start+n] == '-' || message[start+n] == '+')) {
        repeat = true;
        ++n;
    }
    strncpy(line, message + start, n);
    line[n] = 0;
    if (repeat) --n;
    return n;
}

void __cdecl CIdealObject::DebugMessage(const char* fmt, ...) {
    char message[2048], line[100];
    if (!world || !g_cvar_ai_write_bot_log.integerValue) return;
    vsprintf(message, fmt, (char*)(&fmt + 1));
    if (strlen(message) < 70) {
        WriteIdealDebugLogFormatted(world, "%s", message);
        return;
    }
    int length = strlen(message);
    int start = WrapLine(line, message, 0, length);
    WriteIdealDebugLogFormatted(world, "%s\n", line);
    while (start < length) {
        start += WrapLine(line, message, start, length);
        WriteFormattedAIDebugLog(world, "%s\n", line);
    }
}
void CIdealWorld::GetBotLogPath(char* dest) {
    if (!dest) return;
    char name[256], path[256];
    char empty = g_szEmptyString[0];
    int number = owner->uniqueId;
    if (number < 0) number = -number;
    number %= 1000;
    char* player = owner->playerState->netName;
    sprintf(name, "%s%i", player ? player : "Anonymous", number);
    g_pRealShineApp->BuildPath(&empty, g_idealLogDirectory, path);
    g_pRealShineApp->BuildPath(name, path, dest);
}

void __cdecl WriteIdealDebugLogFormatted(CIdealWorld* world, const char* fmt, ...) {
    char message[2048], time[256];
    if (!g_cvar_ai_write_bot_log.integerValue) return;
    vsprintf(message, fmt, (char*)(&fmt + 1));
    world->OpenBotIdealDebugLogFile();
    _strtime(time);
    if (world->log) {
        fprintf(world->log, "%05i.%1i|%s| %s", world->debugFrame, world->debugSubindex, time + 3, message);
        fflush(world->log);
    }
}

extern char g_idealLogContinuation[];

void __cdecl WriteFormattedAIDebugLog(CIdealWorld* world, const char* fmt, ...) {
    char message[2048];
    if (!g_cvar_ai_write_bot_log.integerValue) return;
    vsprintf(message, fmt, (char*)(&fmt + 1));
    world->OpenBotIdealDebugLogFile();
    if (world->log) {
        fprintf(world->log, "%s%s", g_idealLogContinuation, message);
        fflush(world->log);
    }
}

extern "C" void __cdecl WriteIdealDebugLogFileFormatted(CIdealWorld* world, const char* fmt, ...) {
    char message[2048];
    if (!g_cvar_ai_write_bot_errors.integerValue) return;
    vsprintf(message, fmt, (char*)(&fmt + 1));
    world->EnsureIdealDebugLogFileOpen();
    if (world->log2) {
        fprintf(world->log2, "%s", message);
        fflush(world->log2);
    }
}

extern "C" void __cdecl WriteIdealTraceLogFileFormatted(CIdealWorld* world, const char* fmt, ...) {
    char message[2048];
    if (!g_cvar_ai_write_bot_output.integerValue) return;
    vsprintf(message, fmt, (char*)(&fmt + 1));
    int lines = 0;
    const char* p = fmt;
    char ch;
    while (ch = *p++)
        if (ch == '\n') ++lines;
    world->traceLines += lines;
    world->EnsureIdealTraceLogFileOpen();
    if (world->outputFile) {
        fprintf(world->outputFile, "%s", message);
        if (world->traceLines > 25) {
            world->WriteIdealTraceLogTimestamp(world->outputFile);
            world->traceLines = 0;
        }
        fflush(world->outputFile);
    }
}

void CIdealWorld::WriteIdealTraceLogTimestamp(_iobuf* file) {
    char time[256];
    if (!file || !g_cvar_ai_write_bot_output.integerValue) return;
    fprintf(file, "\n________________________________________________\n");
    fprintf(file, "                      %i\n\n\n", tracePage);
    _strtime(time);
    fprintf(file, "   time-%s; hosttime=%7.2f; bot-%s; AI_Frame=%i\n",
            time, g_flServer_game_time, owner->playerState->netName, debugFrame);
    fprintf(file, "________________________________________________\n");
    ++tracePage;
}

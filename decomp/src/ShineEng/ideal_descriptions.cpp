#include "ideal_classes.h"
#include "entity_client.h"
#include "guard.h"

extern "C" {
__declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) int __cdecl fflush(_iobuf*);
__declspec(dllimport) char* __cdecl _strtime(char*);
char* __cdecl strcat(char*, const char*);
extern CEntity** g_ppServer_entities;
extern NetworkCvar g_cvar_ai_write_bot_log;
extern float g_flServer_game_time;
}
#pragma intrinsic(strcat)
char* GetIdealObjectTypeName(int);

// Also used by WriteFormattedAIDebugLog for lines without a timestamp.
char g_idealLogContinuation[] = "       |     |  ";

void CIdealWorld::WriteBotIdealDebugLogHeader() {
    SHINE_GUARD("CIdeal_AI_World::mfWriteLogPageSeparator") {
        if (!g_cvar_ai_write_bot_log.integerValue) return;
        OpenBotIdealDebugLogFile();
        if (!log) return;
        char time[256];
        fprintf(log, "\n________________________________________________\n");
        _strtime(time);
        fprintf(log, "time - %s; hosttime = %7.2f\n", time, g_flServer_game_time);
        fprintf(log, "BTrace.bDirectPath = %i; ", path.direct);
        fprintf(log, "BTrace.is_valid    = %i\n", path.stuck);
        fprintf(log, "BTrace.CurTracePos = %i; ", path.cursor);
        fprintf(log, "BTrace.TraceLength = %i\n", path.count);
        fprintf(log, "main_objective = 0x%p; ", mainObjective);
        if (mainObjective) {
            fprintf(log, "%s\n", mainObjective->name);
            fprintf(log, "main_objective->BuildTraceCounter        = %i\n", mainObjective->buildCounter);
            fprintf(log, "main_objective->InaccessibleTraceCounter = %i\n", mainObjective->inaccessibleCounter);
        } else
            fprintf(log, "NULL!!!\n");
        fprintf(log, "n_used_pointers  - %i\n", freeCount);
        fprintf(log, "NOfObjects       - %i\n", objectCount);
        fprintf(log, "n_used_templates - %i\n", freeTemplateCount);
        fprintf(log, "NOfTemplates     - %i\n", secondaryCount);

        // The physical state labels in the original logs use Windows-1251.
        fprintf(log, "___ \xd1\xee\xf1\xf2\xee\xff\xed\xe8\xe5 \xf4\xe8\xe7\xe8\xf7\xe5\xf1\xea\xee\xe3\xee \xf2\xe5\xeb\xe0 ___\n");
        fprintf(log, "\xea\xee\xee\xf0\xe4\xe8\xed\xe0\xf2\xfb:  (%8.2f %8.2f %8.2f)\n",
                owner->origin[0], owner->origin[1], owner->origin[2]);
        fprintf(log, "\xf1\xea\xee\xf0\xee\xf1\xf2\xfc:    (%8.2f %8.2f %8.2f)\n",
                owner->velocity[0], owner->velocity[1], owner->velocity[2]);
        fprintf(log, "\xf3\xf0\xee\xe2\xe5\xed\xfc \xe6\xe8\xe7\xed\xe8: %6.2f\n", owner->health);
        fprintf(log, "\xee\xf0\xf3\xe6\xe8\xe5:        0x%03X (", owner->playerState->stats[7]);
        for (int i = 0; i < 8; ++i) {
            if (owner->playerState->stats[7] & (1 << i))
                fprintf(log, " %1d ", i + 1);
            else
                fprintf(log, " - ", i);
        }
        fprintf(log, ")\n----------------------------------\n");
        fprintf(log, "_______Objectives:________________________\n");
        ShineIntrusiveLink* objectives = &buckets[IdealKind::Objective];
        ShineIntrusiveLink* link = objectives->next;
        while (link != objectives) {
            CIdealObjective* objective = (CIdealObjective*)((char*)link - 0x20);
            char* name = objective->name;
            link = link->next;
            fprintf(log, " || %s ", name);
            if (objective == mainObjective)
                fprintf(log, "(main_objective)", objective->name);
            else if (mainObjective && objective == mainObjective->parentGoal)
                fprintf(log, "(parent for main_objective)", objective->name);
            fprintf(log, "\n");
        }
        fprintf(log, "__________________________________________\n");
        fprintf(log, "_______Circumstances:_____________________\n");
        ShineIntrusiveLink* circumstances = &buckets[IdealKind::Circumstance];
        link = circumstances->next;
        while (link != circumstances) {
            CIdealCircumstance* item = (CIdealCircumstance*)((char*)link - 0x20);
            char* name = item->name;
            link = link->next;
            fprintf(log, " || %s ", name);
            if (item->key) {
                CEntity* e = g_ppServer_entities[item->entityIndex];
                if (!e || e->uniqueId != item->attachedId || e->removedOrInvalid)
                    item->key = 0;
            }
            if (item->key) {
                fprintf(log, "AO=%20s", ((CEntity*)item->key)->className);
                if (((CEntity*)item->key)->playerState)
                    fprintf(log, "(%7s)", ((CEntity*)item->key)->playerState->netName);
            }
            fprintf(log, " LastTime=%7.2f; LastValue=%7.2f", item->lastTime, item->lastValue);
            fprintf(log, "\n");
        }
        fprintf(log, "__________________________________________\n");
        fprintf(log, "      ******** MailBox ********\n");
        CWorldEventHeap* heap = &eventHeap;
        heap->Slot08((int)log);
        fprintf(log, "    ******** END MailBox ********\n");
        fprintf(log, "n_used_pointers - %i; ", freeCount);
        fprintf(log, "NOfObjects      - %i\n", objectCount);
        fprintf(log, "_________________________________________________________________\n");
        fprintf(log, " frame |time |             message\n");
        fflush(log);
        framesSinceHeader = 0;
    } SHINE_UNGUARD
}

void FormatIdealObjectLogHeader(char* dest, IdealEventRecord* event, const char* extra) {
    char text[2048];
    const char* indent = g_idealLogContinuation;
    if (extra) indent = extra;
    if (!dest || !event) return;
    *dest = 0;
    event->FormatName(text);
    strcat(dest, text);
    strcat(dest, "; ");
    sprintf(text, "R+=%.0f; R-=%.0f; ", event->rangeA, event->rangeB);
    strcat(dest, text);
    sprintf(text, "P=%.0f; ", event->weight);
    strcat(dest, text);
    sprintf(text, "Ty=%i; ST=%i; IC=%i; ", event->type, event->subtype, event->param);
    strcat(dest, text);
    sprintf(text, "Ti=%.2f; LT=%.2f; ", event->createdAt, event->paramA);
    strcat(dest, text);
    sprintf(text, "Br=%.1f; Pos=(%.0f, %.0f %.0f);\n", event->paramB,
            event->center[0], event->center[1], event->center[2]);
    strcat(dest, text);
    if (event->target && event->targetNumber >= 0 && event->targetNumber < 1024) {
        CEntity* e = g_ppServer_entities[event->targetNumber];
        if (e == event->target && !e->removedOrInvalid && e->entityType == event->targetType &&
            event->target->className) {
            strcat(dest, indent);
            sprintf(text, "Act=%s", event->target->className);
            strcat(dest, text);
            if (event->target->playerState && event->target->playerState->netName)
                sprintf(text, "(%s)%i; ", event->target->playerState->netName, event->targetNumber);
            else
                sprintf(text, "(%i); ", event->targetNumber);
            strcat(dest, text);
        }
    }
    // The source path in the DLL assumes a valid index when the pointer is set.
    if (event->source) {
        CEntity* e = g_ppServer_entities[event->sourceNumber];
        if (e == event->source && !e->removedOrInvalid && e->entityType == event->sourceType &&
            event->source->className) {
            sprintf(text, "ActOwnr=%s", event->source->className);
            strcat(dest, text);
            if (event->source->playerState && event->source->playerState->netName)
                sprintf(text, "(%s); ", event->source->playerState->netName);
            else
                sprintf(text, "(%i); ", event->sourceNumber);
            strcat(dest, text);
        }
    }
}

// The three argument words hold a float, an integer and a string pointer.
void FormatIdealXDataDebugLine(char* dest, CIdealOperationEntry* op) {
    char text[2048];
    if (!dest || !op) return;
    *dest = 0;
    sprintf(text, "fP=%4.1f; iP=%i; ", *(float*)&op->args[0], op->args[1]);
    strcat(dest, text);
    if (op->args[2]) {
        sprintf(text, "sP=\"%s\"; ", (char*)op->args[2]);
        strcat(dest, text);
    }
    if (op->target && op->target->className) {
        sprintf(text, "Subj=%-22s", op->target->className);
        strcat(dest, text);
        if (op->target->playerState)
            sprintf(text, "(%s); ", op->target->playerState->netName);
        else
            sprintf(text, "; ");
        strcat(dest, text);
    }
    sprintf(text, "ExRu=%i; ", op->type);
    strcat(dest, text);
    sprintf(text, "plus=%5.1f; ", op->score);
    strcat(dest, text);
    if (op->source) {
        strcat(dest, "\n");
        strcat(dest, g_idealLogContinuation);
        sprintf(text, "Parent=%s; ParentClass=%s; ", op->source->name, GetIdealObjectTypeName(op->source->type));
        strcat(dest, text);
    }
    if (op->event) {
        strcat(dest, "\n");
        strcat(dest, g_idealLogContinuation);
        strcat(dest, "Event: ");
        FormatIdealObjectLogHeader(text, (IdealEventRecord*)op->event, 0);
        strcat(dest, text);
    }
}

void CIdealWorld::FormatIdealXDataShortDebugLine(char* dest, CIdealOperationEntry* op) {
    char text[2048];
    if (!dest || !op) return;
    *dest = 0;
    sprintf(text, "fP=%4.1f; iP=%i; ", *(float*)&op->args[0], op->args[1]);
    strcat(dest, text);
    if (op->args[2]) {
        sprintf(text, "sP=\"%s\"; ", (char*)op->args[2]);
        strcat(dest, text);
    }
    if (op->target) {
        if (op->target->className) {
            sprintf(text, "Subj=%-22s", op->target->className);
            strcat(dest, text);
            if (op->target->playerState)
                sprintf(text, "(%s); ", op->target->playerState->netName);
            else
                sprintf(text, "; ");
            strcat(dest, text);
        }
        sprintf(text, "(%i);", op->target->number);
        strcat(dest, text);
    }
    sprintf(text, "ExRu=%i; ", op->type);
    strcat(dest, text);
    sprintf(text, "plus=%5.1f; ", op->score);
    strcat(dest, text);
}

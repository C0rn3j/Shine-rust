#include "ideal_classes.h"
#include "bot_path.h"
#include "startup.h"
#include "entity_client.h"
#include "path_host.h"
#include "console_variables.h"
#include "ideal_cache.h"
#include "client_snapshot.h" // Preserve VC6's scheduling of the subscription iterators.

extern "C" {
extern char g_szEmptyString[];
extern float g_flServer_game_time;
extern _iobuf* g_pIdealDumpFile;
int __cdecl GetEntityActiveWeaponIndex(CEntity*);
__declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fflush(_iobuf*);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
__declspec(dllimport) char* __cdecl _strdate(char*);
__declspec(dllimport) char* __cdecl _strtime(char*);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned);
char* __cdecl strcat(char*, const char*);
unsigned __cdecl strlen(const char*);
}
char* GetIdealObjectTypeName(int);

// The dump uses CP1251 text. Keep the original spelling, dates and format strings.
void CIdealWorld::DumpIdealWorldStateToLogFile(char* path, int flags) {
    if (!path || !aiFile || !owner) return;
    int bucket;
    char filename[1024], fullPath[1024], date[256];
    sprintf(filename, "%s%i.aidump", owner->playerState->netName, owner->uniqueId);
    g_pRealShineApp->BuildPath(filename, path, fullPath);
    g_pIdealDumpFile = fopen(fullPath, "w");
    if (!g_pIdealDumpFile) return;
    // The second 32-bit argument is passed to fprintf as an optional heading.
    if (flags) fprintf(g_pIdealDumpFile, "%s\n", (const char*)flags);
    _strdate(date);
    fprintf(g_pIdealDumpFile, "%s.\nIdeal_AI_World time - %s %s.\nSineEng.dll time - %s\n", date, "16:12:18", "Nov 16 2001", "Fri Nov 16 12:39:30 2001");
    fprintf(g_pIdealDumpFile, "  State of internal wold of bot / \361\356\361\362\356\377\355\350\345 \342\355\363\362\360\345\355\355\345\343\356 \354\350\360\340 \341\356\362\340\n");
    fprintf(g_pIdealDumpFile, "-----------------------------------\n");
    _strtime(date);
    fprintf(g_pIdealDumpFile, "time - %s; hosttime = %7.2f\n", date, g_flServer_game_time);
    fprintf(g_pIdealDumpFile, "NOfOperationsTraces     = %i\n", operationTraceCount);
    fprintf(g_pIdealDumpFile, "bot_seek_flag           = 0x%08X\n", eventChannel);
    fprintf(g_pIdealDumpFile, " ____State of phisycal body/\361\356\361\362\356\377\355\350\345 \364\350\347\350\367\345\361\352\356\343\356 \362\345\353\340____\n");
    fprintf(g_pIdealDumpFile, "          \350\354\377: %s\n", owner->playerState->netName);
    fprintf(g_pIdealDumpFile, " coordinates / \352\356\356\360\344\350\355\340\362\373: (%8.2f %8.2f %8.2f)\n", owner->origin[0], owner->origin[1], owner->origin[2]);
    fprintf(g_pIdealDumpFile, " velocity / \361\352\356\360\356\361\362\374: (%8.2f %8.2f %8.2f)\n", owner->velocity[0], owner->velocity[1], owner->velocity[2]);
    fprintf(g_pIdealDumpFile, "   viewheight: %i\n", owner->playerState->viewHeight);
    fprintf(g_pIdealDumpFile, "health level/\363\360\356\342\345\355\374 \346\350\347\355\350: %6.2f\n", owner->health);
    fprintf(g_pIdealDumpFile, "       armor / \341\360\356\355\377: %4i\n", owner->playerState->stats[4]);
    fprintf(g_pIdealDumpFile, "    weapons / \356\360\363\346\350\345: 0x%03X (", owner->playerState->stats[7]);
    int i;
    for (i = 0; i < 8; ++i) {
        if (owner->playerState->stats[7] & (1 << i)) fprintf(g_pIdealDumpFile, " %1d ", i + 1);
        else fprintf(g_pIdealDumpFile, " - ", i);
    }
    fprintf(g_pIdealDumpFile, ")\n");
    int weapon = GetEntityActiveWeaponIndex(owner);
    fprintf(g_pIdealDumpFile, "weapons in hands / \356\360\363\346\350\345 \342 \360\363\352\340\365: %i (", weapon);
    switch (weapon) {
    case 0: fprintf(g_pIdealDumpFile, "PISTOL"); break;
    case 1: fprintf(g_pIdealDumpFile, "MACHINEGUN"); break;
    case 2: fprintf(g_pIdealDumpFile, "SHOTGUN"); break;
    case 3: fprintf(g_pIdealDumpFile, "GLAUNCHER"); break;
    case 4: fprintf(g_pIdealDumpFile, "RIFLE"); break;
    case 5: fprintf(g_pIdealDumpFile, "RLAUNCHER"); break;
    case 6: fprintf(g_pIdealDumpFile, "HYPERBLASTER"); break;
    case 8: fprintf(g_pIdealDumpFile, "SUPERSONIC"); break;
    case 7: fprintf(g_pIdealDumpFile, "ELEKTRA"); break;
    default: fprintf(g_pIdealDumpFile, "NONE"); break;
    }
    fprintf(g_pIdealDumpFile, ")\n");
    fprintf(g_pIdealDumpFile, "  ammo / \357\340\362\360\356\355\373: (");
    for (i = 0; i < 16; ++i) fprintf(g_pIdealDumpFile, " %i", owner->playerState->ammo[i]);
    fprintf(g_pIdealDumpFile, ")\n");
    fprintf(g_pIdealDumpFile, "     Bot->flags: 0x%08X; ", owner->flags);
    unsigned entityFlags = owner->flags;
    if (entityFlags & 0x1) fprintf(g_pIdealDumpFile, "FL_FLY | ");
    if (entityFlags & 0x2) fprintf(g_pIdealDumpFile, "FL_SWIM | ");
    if (entityFlags & 0x4) fprintf(g_pIdealDumpFile, "FL_GLIMPSE | ");
    if (entityFlags & 0x8) fprintf(g_pIdealDumpFile, "FL_CLIENT | ");
    if (entityFlags & 0x10) fprintf(g_pIdealDumpFile, "FL_INWATER | ");
    if (entityFlags & 0x20) fprintf(g_pIdealDumpFile, "FL_MONSTER | ");
    if (entityFlags & 0x40) fprintf(g_pIdealDumpFile, "FL_GODMODE | ");
    if (entityFlags & 0x80) fprintf(g_pIdealDumpFile, "FL_NOTARGET | ");
    if (entityFlags & 0x100) fprintf(g_pIdealDumpFile, "FL_ITEM | ");
    if (entityFlags & 0x200) fprintf(g_pIdealDumpFile, "FL_ONGROUND | ");
    if (entityFlags & 0x400) fprintf(g_pIdealDumpFile, "FL_PARTIALGROUND | ");
    if (entityFlags & 0x800) fprintf(g_pIdealDumpFile, "FL_WATERJUMP | ");
    // The DLL tests the same bit for FL_JUMPRELEASED and FL_ONLADDER.
    if (entityFlags & 0x100000) fprintf(g_pIdealDumpFile, "FL_JUMPRELEASED | ");
    if (entityFlags & 0x1000) fprintf(g_pIdealDumpFile, "FL_TEAMSLAVE | ");
    if (entityFlags & 0x2000) fprintf(g_pIdealDumpFile, "FL_RESPAWN | ");
    if (entityFlags & 0x4000) fprintf(g_pIdealDumpFile, "FL_BONE | ");
    if (entityFlags & 0x100000) fprintf(g_pIdealDumpFile, "FL_ONLADDER | ");
    if (entityFlags & 0x400000) fprintf(g_pIdealDumpFile, "FL_OBSERVER | ");
    if (entityFlags & 0x2000000) fprintf(g_pIdealDumpFile, "FL_EXTERIOR_GAIN");

    fprintf(g_pIdealDumpFile, "\n");
    fprintf(g_pIdealDumpFile, "   team / \352\356\354\340\355\344\340: %i  ", owner->playerState->persistent[1]);
    if (owner->playerState->persistent[1] == 2) fprintf(g_pIdealDumpFile, "(RED)\n");
    else if (owner->playerState->persistent[1] == 1) fprintf(g_pIdealDumpFile, "(BLUE)\n");
    else fprintf(g_pIdealDumpFile, "\n");
    fprintf(g_pIdealDumpFile, "Bot->ps->ModelName = %s\n", owner->playerState->modelName);
    fprintf(g_pIdealDumpFile, "Bot->CurPoint = ");
    if (!owner->currentWaypoint) fprintf(g_pIdealDumpFile, "NULL\n");
    else {
        fprintf(g_pIdealDumpFile, "0x%p\n", owner->currentWaypoint);
        owner->currentWaypoint->WriteWaypointNodeDebugToFile(g_pIdealDumpFile, 0);
    }
    fprintf(g_pIdealDumpFile, "       ______ knock_info ______\n");
    fprintf(g_pIdealDumpFile, "DirForLook   :(%8.2f, %8.2f, %8.2f)\n", aimTarget[0], aimTarget[1], aimTarget[2]);
    fprintf(g_pIdealDumpFile, "DirForMove   :(%8.2f, %8.2f, %8.2f)\n", evasionTarget[0], evasionTarget[1], evasionTarget[2]);
    fprintf(g_pIdealDumpFile, "HedRotAngles :(%8.2f, %8.2f, %8.2f)\n", headRotation[0], headRotation[1], headRotation[2]);
    fprintf(g_pIdealDumpFile, "CurHeadAngle :(%8.2f, %8.2f, %8.2f)\n", headAngles[0], headAngles[1], headAngles[2]);
    fprintf(g_pIdealDumpFile, "ChangeHeadAnglePause    = %f\n", headAnglePause);
    fprintf(g_pIdealDumpFile, "NextChangeHeadAngleTime = %f\n", nextHeadAngleTime);
    fprintf(g_pIdealDumpFile, "AllowingToHeadRotating  = %i\n", controlFlags & 1);
    fprintf(g_pIdealDumpFile, "AllowingToHeadRotating  = %i\n", controlFlags & 1);
    fprintf(g_pIdealDumpFile, "Direct_latched_buttons    = 0x%08X\n", actionButtons);
    fprintf(g_pIdealDumpFile, "Direct_prohibited_buttons = 0x%08X\n", allowedButtons);
    fprintf(g_pIdealDumpFile, "bMOveToTarget      = %i\n", (controlFlags >> 6) & 1);
    fprintf(g_pIdealDumpFile, "bMOveToEnemy       = %i\n", (controlFlags >> 7) & 1);
    fprintf(g_pIdealDumpFile, "bMOveToDir         = %i\n", (controlFlags >> 8) & 1);
    fprintf(g_pIdealDumpFile, "bMOveToTrace       = %i\n", (controlFlags >> 9) & 1);
    fprintf(g_pIdealDumpFile, "bLookBack     = %i\n", (controlFlags >> 10) & 1);
    fprintf(g_pIdealDumpFile, "bLookAtLadder = %i\n", (controlFlags >> 11) & 1);
    fprintf(g_pIdealDumpFile, "bLookAtGoal   = %i\n", (controlFlags >> 12) & 1);
    fprintf(g_pIdealDumpFile, "bLookAtTarget = %i\n", (controlFlags >> 13) & 1);
    fprintf(g_pIdealDumpFile, "bLookAtEnemy  = %i\n", (controlFlags >> 14) & 1);
    fprintf(g_pIdealDumpFile, "bLookAtDir    = %i\n", (controlFlags >> 15) & 1);
    fprintf(g_pIdealDumpFile, "bLookAtTrace  = %i\n", (controlFlags >> 16) & 1);
    fprintf(g_pIdealDumpFile, "bRocketJump = %i\n", (controlFlags >> 20) & 1);

    if (mainObjective) {
        fprintf(g_pIdealDumpFile, "   ...main_objective (%s) TargetsFild...\n", mainObjective->name);
        fprintf(g_pIdealDumpFile, "TargetsFild.targ_value = %f\n", mainObjective->value);
        fprintf(g_pIdealDumpFile, "TargetsFild.targ_time  = %f\n", mainObjective->time);
        fprintf(g_pIdealDumpFile, "TargetsFild.TargItem   = 0x%p;", mainObjective->item);
        if (mainObjective->item) fprintf(g_pIdealDumpFile, "%s; ", ((CEntity*)mainObjective->item)->className);
        fprintf(g_pIdealDumpFile, "\n");
        if (mainObjective->carrying) fprintf(g_pIdealDumpFile, "TargetsFild.Carrying   = 0x%p\n", mainObjective->carrying);
        if (mainObjective->enemy) {
            char text[1024];
            ((CIdealObject*)this)->FormatEntityDescription(text, (CEntity*)mainObjective->enemy);
            fprintf(g_pIdealDumpFile, "TargetsFild.Enemy      = 0x%p; %s\n", mainObjective->enemy, text);
        }
        if (mainObjective->defended) fprintf(g_pIdealDumpFile, "TargetsFild.Defended   = 0x%p\n", mainObjective->defended);
        fprintf(g_pIdealDumpFile, "TargetsFild.move_to    = %i (MOVE_TO_", mainObjective->moveTo);
        switch (mainObjective->moveTo) {
        case 0: fprintf(g_pIdealDumpFile, "NONE"); break;
        case 1: fprintf(g_pIdealDumpFile, "TARG_POI"); break;
        case 2: fprintf(g_pIdealDumpFile, "RPOINT"); break;
        case 3: fprintf(g_pIdealDumpFile, "CARRYING"); break;
        case 4: fprintf(g_pIdealDumpFile, "ENEMY"); break;
        case 5: fprintf(g_pIdealDumpFile, "DEFENDED"); break;
        case 6: fprintf(g_pIdealDumpFile, "TARGITEM"); break;
        }
        fprintf(g_pIdealDumpFile, ")\n");
    }
    this->path.DumpTargetDescriptorListDebug(g_pIdealDumpFile);
    fprintf(g_pIdealDumpFile, "main_objective = 0x%p; ", mainObjective);
    if (mainObjective) fprintf(g_pIdealDumpFile, "%s\n", mainObjective->name);
    else fprintf(g_pIdealDumpFile, "\n");
    fprintf(g_pIdealDumpFile, "  Objectives:\n");
    fprintf(g_pIdealDumpFile, "---------------\n");
    ShineIntrusiveLink* link = buckets[3].next;
    while (link != &buckets[3]) {
        CIdealObject* obj = (CIdealObject*)((char*)link - 0x20);
        link = link->next;
        fprintf(g_pIdealDumpFile, "%s ", obj->name);
        if (obj == mainObjective) fprintf(g_pIdealDumpFile, "(main_objective)", obj->name);
        else if (mainObjective && obj == mainObjective->parentGoal) fprintf(g_pIdealDumpFile, "(parent for main_objective)", obj->name);
        fprintf(g_pIdealDumpFile, "\n");
    }
    fprintf(g_pIdealDumpFile, "\n");
    fprintf(g_pIdealDumpFile, "  EventSpammer:\n");
    fprintf(g_pIdealDumpFile, "_______________________________________________________________________________\n");
    fprintf(g_pIdealDumpFile, "Event|NLinks|Total|              Instructions\n");
    fprintf(g_pIdealDumpFile, "-----+------+-----+------------------------------------------------------------\n");
    // In both subscription lists, i tracks the last line break in the names buffer.
    for (bucket = 0; bucket < 41; ++bucket) {
        int links = 0, total = 0;
        char names[1024] = {g_szEmptyString[0]};
        ShineIntrusiveLink* head = &events.buckets[bucket];
        ShineIntrusiveLink* p = head->next;
        i = 0;
        for (; p != head; p = p->next) {
            IdealBucketEntry* entry = (IdealBucketEntry*)p;
            CIdealObject* first = entry->subscription->owner;
            if (first) {
                char key[32];
                strcat(names, first->name);
                sprintf(key, "(%i)", entry->key);
                strcat(names, key);
                strcat(names, "; ");
                int length = strlen(names);
                if (length - i > 55) {
                    strcat(names, "\n     |      |     | ");
                    i = length + 20;
                }
            }
            ++total;
            ShineIntrusiveLink* q = entry->equal.next;
            while (q != &entry->equal) {
                IdealBucketEntry* other = (IdealBucketEntry*)((char*)q - 8);
                q = q->next;
                CIdealObject* child = other->subscription->owner;
                if (child) {
                    char key[32];
                    strcat(names, child->name);
                    sprintf(key, "(%i)", other->key);
                    strcat(names, key);
                    strcat(names, "; ");
                    int length = strlen(names);
                    if (length - i > 55) {
                        strcat(names, "\n     |      |     | ");
                        i = length + 20;
                    }
                }

                ++total;
            }
            ++links;
        }
        fprintf(g_pIdealDumpFile, " %3i | %3i  | %3i | %s", bucket, links, total, names);
        if (!total) fprintf(g_pIdealDumpFile, "       -\n");
        else fprintf(g_pIdealDumpFile, "\n");
    }
    fprintf(g_pIdealDumpFile, "-------------------------------------------------------------------------------\n\n");
    fprintf(g_pIdealDumpFile, "  SentenceSpammer:\n");
    fprintf(g_pIdealDumpFile, "_______________________________________________________________________________\n");
    fprintf(g_pIdealDumpFile, "Types|NLinks|Total|                   Rules\n");
    fprintf(g_pIdealDumpFile, "-----+------+-----+------------------------------------------------------------\n");
    for (bucket = 0; bucket < 13; ++bucket) {
        int links = 0, total = 0;
        char names[1024] = {g_szEmptyString[0]};
        ShineIntrusiveLink* head = &sentences.buckets[bucket];
        ShineIntrusiveLink* p = head->next;
        i = 0;
        for (; p != head; p = p->next) {
            IdealBucketEntry* entry = (IdealBucketEntry*)p;
            CIdealObject* first = entry->subscription->owner;
            if (first) {
                char key[32];
                strcat(names, first->name);
                sprintf(key, "(%i)", entry->key);
                strcat(names, key);
                strcat(names, "; ");
                int length = strlen(names);
                if (length - i > 55) {
                    strcat(names, "\n     |      |     | ");
                    i = length + 20;
                }
            }
            ++total;
            ShineIntrusiveLink* q = entry->equal.next;
            while (q != &entry->equal) {
                IdealBucketEntry* other = (IdealBucketEntry*)((char*)q - 8);

                CIdealObject* child = other->subscription->owner;
                if (child) {
                    char key[32];
                    strcat(names, child->name);
                    sprintf(key, "(%i)", other->key);
                    strcat(names, key);
                    strcat(names, "; ");
                    int length = strlen(names);
                    if (length - i > 55) {
                        strcat(names, "\n     |      |     | ");
                        i = length + 20;
                    }
                }
                q = q->next;
                ++total;
            }
            ++links;
        }
        fprintf(g_pIdealDumpFile, " %3i | %3i  | %3i | %s", bucket, links, total, names);
        if (!total) fprintf(g_pIdealDumpFile, "       -\n");
        else fprintf(g_pIdealDumpFile, "\n");
    }
    fprintf(g_pIdealDumpFile, "-------------------------------------------------------------------------------\n");

    fprintf(g_pIdealDumpFile, "      ******** MailBox ********\n");
    eventHeap.Slot08((int)g_pIdealDumpFile);
    fprintf(g_pIdealDumpFile, "    ******** END MailBox ********\n");
    fprintf(g_pIdealDumpFile, "FOVextension = %f\n", fovExtension);
    fprintf(g_pIdealDumpFile, "TypeOfWaitedEvent = %i\n", awaitedEvent);
    fprintf(g_pIdealDumpFile, "IChannel_Capacity = %f\n", channelCapacity);
    fprintf(g_pIdealDumpFile, "         AI_file - \"%s\"\n", aiFile);
    fprintf(g_pIdealDumpFile, "       bot skill - \"%s\"\n", ((CSVPIdealBotObject*)owner)->skillDigits);
    fprintf(g_pIdealDumpFile, "n_used_pointers  - %i\n", freeCount);
    fprintf(g_pIdealDumpFile, "NOfObjects       - %i\n", objectCount);
    fprintf(g_pIdealDumpFile, "n_used_templates - %i\n", freeTemplateCount);
    fprintf(g_pIdealDumpFile, "NOfTemplates     - %i\n", secondaryCount);

    // Track fixed object sizes separately from the virtual size reports.
    int arrays = eventHeap.GetClassSize() + 0x3078;
    int size = 0, actual = 0, templateActual = 0;
    int goals = 0, instructions = 0, sentencesUsed = 0, rules = 0, procedures = 0, circumstances = 0;
    int tGoals = 0, tInstructions = 0, tSentencesUsed = 0, tRules = 0, tProcedures = 0, tCircumstances = 0;
    for (i = 0; i < objectCount; ++i) {
        if (objects[i] && !objects[i]->deleted) {
            actual += objects[i]->GetClassSize();
            switch (objects[i]->type) {
            case 1: size += sizeof(CIdealInstructionObject); ++instructions; break;
            case 2: size += sizeof(CIdealSentence); ++sentencesUsed; break;
            case 3: size += sizeof(CIdealObjective); ++goals; break;
            case 4: size += sizeof(CIdealRule); ++rules; break;
            case 5: size += sizeof(CIdealCircumstance); ++circumstances; break;
            case 8: size += sizeof(CIdealProcedure); ++procedures; break;
            }
        }
    }
    int objectBytes = size;
    size = 0;
    for (i = 0; i < secondaryCount; ++i) {
        if (secondary[i] && !secondary[i]->deleted) {
            templateActual += secondary[i]->GetClassSize();
            switch (secondary[i]->type) {
            case 1: size += sizeof(CIdealInstructionObject); ++tInstructions; break;
            case 2: size += sizeof(CIdealSentence); ++tSentencesUsed; break;
            case 3: size += sizeof(CIdealObjective); ++tGoals; break;
            case 4: size += sizeof(CIdealRule); ++tRules; break;
            case 5: size += sizeof(CIdealCircumstance); ++tCircumstances; break;
            case 8: size += sizeof(CIdealProcedure); ++tProcedures; break;
            }
        }
    }

    int templateBytes = size;
    size += objectBytes + arrays + sizeof(*this);
    fprintf(g_pIdealDumpFile, " AI_World size     - %i bytes\n", sizeof(*this));
    fprintf(g_pIdealDumpFile, " AI_Arrays size    - %i bytes\n", arrays);
    fprintf(g_pIdealDumpFile, " AI_Objects size   - %i bytes (%i)\n", objectBytes, actual);
    int unused = 0;
    for (i = 0; i < objectCount; ++i)
        if (objects[i] && !objects[i]->deleted) unused += objects[i]->SerializedSize();
    fprintf(g_pIdealDumpFile, "      Unused in AI_Objects - %i bytes\n", unused);
    actual += templateActual + arrays + sizeof(*this);
    for (i = 0; i < 64; ++i)
        if (pages[i]) actual += sizeof(IdealStringPage);
    fprintf(g_pIdealDumpFile, "     Instructions  - %3i (%5i bytes)\n", instructions, instructions * sizeof(CIdealInstructionObject));
    fprintf(g_pIdealDumpFile, "     Sentences     - %3i (%5i bytes)\n", sentencesUsed, sentencesUsed * sizeof(CIdealSentence));
    fprintf(g_pIdealDumpFile, "     Objectives    - %3i (%5i bytes)\n", goals, goals * sizeof(CIdealObjective));
    fprintf(g_pIdealDumpFile, "     Rules         - %3i (%5i bytes)\n", rules, rules * sizeof(CIdealRule));
    fprintf(g_pIdealDumpFile, "     Circumstances - %3i (%5i bytes)\n", circumstances, circumstances * sizeof(CIdealCircumstance));
    fprintf(g_pIdealDumpFile, "     Procedures    - %3i (%5i bytes)\n", procedures, procedures * sizeof(CIdealProcedure));
    fprintf(g_pIdealDumpFile, " AI_Templates size - %i bytes (%i)\n", templateBytes, templateActual);
    unused = 0;
    for (i = 0; i < secondaryCount; ++i)
        if (secondary[i] && !secondary[i]->deleted) unused += secondary[i]->SerializedSize();
    fprintf(g_pIdealDumpFile, "      Unused in AI_Templates - %i bytes\n", unused);
    fprintf(g_pIdealDumpFile, "     Instructions  - %3i (%5i bytes)\n", tInstructions, tInstructions * sizeof(CIdealInstructionObject));
    fprintf(g_pIdealDumpFile, "     Sentences     - %3i (%5i bytes)\n", tSentencesUsed, tSentencesUsed * sizeof(CIdealSentence));
    fprintf(g_pIdealDumpFile, "     Objectives    - %3i (%5i bytes)\n", tGoals, tGoals * sizeof(CIdealObjective));
    fprintf(g_pIdealDumpFile, "     Rules         - %3i (%5i bytes)\n", tRules, tRules * sizeof(CIdealRule));
    fprintf(g_pIdealDumpFile, "     Circumstances - %3i (%5i bytes)\n", tCircumstances, tCircumstances * sizeof(CIdealCircumstance));
    fprintf(g_pIdealDumpFile, "     Procedures    - %3i (%5i bytes)\n", tProcedures, tProcedures * sizeof(CIdealProcedure));
    fprintf(g_pIdealDumpFile, "             total - %i bytes (%i)\n", size, actual);
    fprintf(g_pIdealDumpFile, "       mfGetSize() = %i\n", GetClassSize());
    // Keep the dump's numeric sizes for types without matching declarations here.
    fprintf(g_pIdealDumpFile, " CIdealObject size - %i bytes\n", sizeof(CIdealObject));
    fprintf(g_pIdealDumpFile, "    CBotInput size - %i bytes\n", sizeof(CBotInputController));
    fprintf(g_pIdealDumpFile, "   CBot_Trace size - %i bytes\n", sizeof(CNavPathState));
    fprintf(g_pIdealDumpFile, "SInfoForKnock size - %i bytes\n", 0x50);
    fprintf(g_pIdealDumpFile, "   bot object size - %i bytes (w/o AI_World - %i bytes)\n", sizeof(CSVPIdealBotObject),
            0x528);
    fprintf(g_pIdealDumpFile, "  base object size - %i bytes\n", sizeof(CEntity));
    fprintf(g_pIdealDumpFile, " SObjectState size - %i bytes\n", 0xb0);
    fprintf(g_pIdealDumpFile, "       CAIVar size - %i bytes\n", 0x10);
    fprintf(g_pIdealDumpFile, "         CVar size - %i bytes\n", sizeof(NetworkCvar));
    fprintf(g_pIdealDumpFile, "   SModelInfo size - %i bytes\n", 0x1b4);
    fprintf(g_pIdealDumpFile, "    SMoveInfo size - %i bytes\n", 0x80);
    fprintf(g_pIdealDumpFile, " SMonsterInfo size - %i bytes\n", 0x78);
    fprintf(g_pIdealDumpFile, "  PlayerState size - %i bytes\n", sizeof(CPlayerState));
    fprintf(g_pIdealDumpFile, "        CLink size - %i bytes\n", sizeof(ShineIntrusiveLink));
    fprintf(g_pIdealDumpFile, " CWorld_Event size - %i bytes\n", sizeof(IdealEventRecord));
    fprintf(g_pIdealDumpFile, "     FlySlice size - %i bytes\n", 0x50);
    fprintf(g_pIdealDumpFile, "      CServer size - %i bytes\n", sizeof(CServer));
    fprintf(g_pIdealDumpFile, "         CEvent_ss - %i bytes\n", 0x14);
    fprintf(g_pIdealDumpFile, "            CMBone - %i bytes\n", 0x270);
    fprintf(g_pIdealDumpFile, "      CModelMotion - %i bytes\n", 0x134);
    fprintf(g_pIdealDumpFile, "           SSocket - %i bytes\n", 0x2a1a0);
    fprintf(g_pIdealDumpFile, "            STrace - %i bytes\n", sizeof(ServerTraceResult));
    fprintf(g_pIdealDumpFile, "(int)&(((CReferenceMapPoint*)0)->MapOperationCounter) = %i\n", 0xe4);
    fprintf(g_pIdealDumpFile, "  SEvent_SS_Vertical_Link size - %i bytes\n", sizeof(IdealBucketEntry));
    fprintf(g_pIdealDumpFile, "       SPossibleOperation size - %i bytes\n", 0x44);
    fprintf(g_pIdealDumpFile, "       CReferenceMapPoint size - %i bytes\n", sizeof(CWaypointNode));
    fprintf(g_pIdealDumpFile, "CReferenceMapPointCluster size - %i bytes\n", sizeof(CWaypointCluster));
    fprintf(g_pIdealDumpFile, "            CReferenceMap size - %i bytes\n", sizeof(CReferenceMap));
    fprintf(g_pIdealDumpFile, "          EObj_Last_Num_Object = %i\n", 0x5e);
    fprintf(g_pIdealDumpFile, "     CS_VolumeBuhh_Object size - %i bytes\n", 0xfb8);
    fprintf(g_pIdealDumpFile, "           SIdealDataAtom size - %i\n", 0x4);
    fprintf(g_pIdealDumpFile, "           SIdealDataUnit size - %i\n", 0x10);
    fprintf(g_pIdealDumpFile, "       CIdealObjectCache4 size - %i\n", 0x48);
    fprintf(g_pIdealDumpFile, "       CIdealObjectCache8 size - %i\n", 0x84);
    fprintf(g_pIdealDumpFile, "      CIdealObjectCache12 size - %i\n", 0xc0);
    fprintf(g_pIdealDumpFile, "      CIdealObjectCache16 size - %i\n", 0xfc);
    fprintf(g_pIdealDumpFile, "      CIdealObjectCache24 size - %i\n", 0x174);
    fprintf(g_pIdealDumpFile, "      CIdealObjectCache32 size - %i\n", 0x1ec);
    fprintf(g_pIdealDumpFile, "  CIdealObjectCache4Knuth size - %i\n", 0x2c);
    fprintf(g_pIdealDumpFile, "  CIdealObjectCache8Knuth size - %i\n", 0x4c);
    fprintf(g_pIdealDumpFile, " CIdealObjectCache12Knuth size - %i\n", 0x70);
    fprintf(g_pIdealDumpFile, " CIdealObjectCache16Knuth size - %i\n", 0x94);
    fprintf(g_pIdealDumpFile, " CIdealObjectCache24Knuth size - %i\n", 0xdc);
    fprintf(g_pIdealDumpFile, " CIdealObjectCache32Knuth size - %i\n", 0x120);
    fprintf(g_pIdealDumpFile, " CIdealObjectCache41Knuth size - %i\n", 0x17c);
    fprintf(g_pIdealDumpFile, " CIdealObjectCache48Knuth size - %i\n", 0x1bc);
    fprintf(g_pIdealDumpFile, " CIdealObjectCache56Knuth size - %i\n", 0x204);

    // Count occupied cache slots, then report full caches and individual objects.
    {
        char text[1024];
        int capacity = 0, used = 0, cached = 0, full = 0;
        int c4 = 0, c8 = 0, c12 = 0, c16 = 0, c24 = 0, c32 = 0, c48 = 0, c64 = 0;
        for (i = 0; i < objectCount; ++i) {
            CIdealObject* obj = objects[i];
            if (obj && !obj->deleted && obj->cache) {
                int slots = obj->cache->Capacity();
                capacity += slots;
                switch (obj->cacheSize) {
                case 1: ++c8; break;
                case 2: ++c12; break;
                case 3: ++c16; break;
                case 4: ++c24; break;
                case 5: ++c32; break;
                case 6: ++c48; break;
                case 7: ++c64; break;
                default: ++c4; break;
                }
                int occupied = 0;
                ++cached;
                for (int j = 0; j < slots; ++j) if (obj->cache->Get(j)) ++occupied;
                used += occupied;
                if (occupied == slots) ++full;
            }
        }
        fprintf(g_pIdealDumpFile, "\n total objects cache size - %i cells\n", capacity);
        fprintf(g_pIdealDumpFile, "                     used - %i cells (%5.2f%%)\n\n", used, used * 100.0 / capacity);
        fprintf(g_pIdealDumpFile, "In total of objects using the cache       - %i\n", cached);
        fprintf(g_pIdealDumpFile, "In total of objects with the filled cache - %i\n", full);
        if (full > 0) {
            for (i = 0; i < objectCount; ++i) {
                CIdealObject* obj = objects[i];
                if (obj && !obj->deleted && obj->cache) {
                    int slots = obj->cache->Capacity();
                    int occupied = 0;
                    for (int j = 0; j < slots; ++j) if (obj->cache->Get(j)) ++occupied;
                    if (occupied == slots) {
                        obj->FormatDebugDescription(text);
                        fprintf(g_pIdealDumpFile, "  %s\n", text);
                    }
                }
            }
            fprintf(g_pIdealDumpFile, "----------------------------------------------\n\n");
        }
        fprintf(g_pIdealDumpFile, "  with cache size = 4  - %i\n", c4);
        fprintf(g_pIdealDumpFile, "  with cache size = 8  - %i\n", c8);
        fprintf(g_pIdealDumpFile, "  with cache size = 12 - %i\n", c12);
        fprintf(g_pIdealDumpFile, "  with cache size = 16 - %i\n", c16);
        fprintf(g_pIdealDumpFile, "  with cache size = 24 - %i\n", c24);
        fprintf(g_pIdealDumpFile, "  with cache size = 32 - %i\n", c32);
        fprintf(g_pIdealDumpFile, "  with cache size = 48 - %i\n", c48);
        fprintf(g_pIdealDumpFile, "  with cache size = 64 - %i\n", c64);
        if (cached > 0) {
            fprintf(g_pIdealDumpFile, "_____Type______|_________name__________|cache_size|used_cells\n");
            for (i = 0; i < objectCount; ++i) {
                CIdealObject* obj = objects[i];
                if (!obj || obj->deleted || !obj->cache) continue;
                int slots = obj->cache->Capacity();
                int occupied = 0;
                for (int j = 0; j < slots; ++j) if (obj->cache->Get(j)) ++occupied;
                fprintf(g_pIdealDumpFile, "%15s|%23s|    %2i    |  %2i\n", GetIdealObjectTypeName(obj->type), obj->name, slots, occupied);
            }
            fprintf(g_pIdealDumpFile, "----------------------------------------------------------\n\n");
        }
    }
    // Bucket 5 holds circumstances with 24 data slots each.
    link = buckets[5].next;
    ShineIntrusiveLink* sentinel = &buckets[5];
    int zero = 0, nonzero = 0;
    for (; link != sentinel; link = link->next) {
        CIdealObject* obj = (CIdealObject*)((char*)link - 0x20);
        for (int j = 0; j < 24; ++j) {
            if (obj->ReadDword(j)) ++nonzero;
            else ++zero;
        }
    }
    fprintf(g_pIdealDumpFile, "   In total circumstances data: %i\n", zero + nonzero);
    fprintf(g_pIdealDumpFile, "zero in the circumstances data: %i\n", zero);
    fprintf(g_pIdealDumpFile, "   non-zero circumstances data: %i\n", nonzero);
    fprintf(g_pIdealDumpFile, "\n   ============= HashNums =============\n");
    // Validate the object hash in four columns per row.
    for (i = 0; i < 256; i += 4) {
        fprintf(g_pIdealDumpFile, "%3i)", i);
        for (int j = 0; j < 4; ++j) {
            CIdealObject* obj = objects[(short)hashSlots[i + j]];
            if (!obj) {
                fprintf(g_pIdealDumpFile, "%17s;", "NULL    ");
            } else {
                int key = obj->key;
                // VC6 combines the two low-byte reads. Operand order affects scheduling.
                unsigned char hash = ((const unsigned char*)&key)[2] + ((const unsigned char*)&key)[1] +
                                     ((const unsigned char*)&key)[0] + ((const unsigned char*)&key)[3] +
                                     obj->type + obj->mode;
                if (hash != i + j) fprintf(g_pIdealDumpFile, "%12s(%3i);", "INCORRECT ", hash);
                else if (strlen(obj->name) <= 12) fprintf(g_pIdealDumpFile, "%12s(%3i);", obj->name, obj->type);
                else {
                    char shortName[64];
                    strncpy(shortName, obj->name, 11);
                    shortName[11] = '~';
                    shortName[12] = 0;
                    fprintf(g_pIdealDumpFile, "%12s(%3i);", shortName, obj->type);
                }
            }
        }
        fprintf(g_pIdealDumpFile, "\n");
    }
    fprintf(g_pIdealDumpFile, "\n   ============= ThinkLink =============\n");
    // Pending operations, live objects, templates and the interned strings.
    {
        char text[1024];
        for (link = pending.next; link != &pending; link = link->next) {
            CIdealObject* obj = (CIdealObject*)((char*)link - 0x58);
            if (obj->FormatDebugDescription(text)) fprintf(g_pIdealDumpFile, " %8.3f (%2i), %s\n", obj->nextThink, obj->thinkInterval, text);
        }
        fprintf(g_pIdealDumpFile, "\n   ============= \310\304\305\300\313\334\315\333\305 \316\301\332\305\312\322\333 - %i \330\322\323\312=============\n\n", freeCount);
        for (i = 0; i < 11; ++i) {
            link = buckets[i].next;
            fprintf(g_pIdealDumpFile, "%2i)_______%s_______\n", i, GetIdealObjectTypeName(i));
            for (; link != &buckets[i]; link = link->next) {
                // Both branches print the same marker in the DLL.
                if (link->next == &buckets[i]) fprintf(g_pIdealDumpFile, "  |_");
                else fprintf(g_pIdealDumpFile, "  |_");
                CIdealObject* obj = (CIdealObject*)((char*)link - 0x20);
                if (obj->FormatDebugDescription(text)) fprintf(g_pIdealDumpFile, "%s\n", text);
            }
            fprintf(g_pIdealDumpFile, "\n");
        }
        fprintf(g_pIdealDumpFile, "\n   ============= \310\304\305\300\313\334\315\333\305 \316\301\332\305\312\322\333 - %i \330\322\323\312=============\n\n", freeCount);
        for (i = 0; i < objectCount; ++i)
            if (objects[i] && !objects[i]->deleted) objects[i]->Slot08((int)g_pIdealDumpFile);
        fprintf(g_pIdealDumpFile, "\n\n\n   ============= \310\304\305\300\313\334\315\333\305 \330\300\301\313\316\315\333 - %i \330\322\323\312 =============\n\n", freeTemplateCount);
        for (i = 0; i < 11; ++i) {
            link = templates[i].next;
            fprintf(g_pIdealDumpFile, "%2i)_______%s_______\n", i, GetIdealObjectTypeName(i));
            for (; link != &templates[i]; link = link->next) {
                // Both branches print the same marker in the DLL.
                if (link->next == &templates[i]) fprintf(g_pIdealDumpFile, "  |_");
                else fprintf(g_pIdealDumpFile, "  |_");
                CIdealObject* obj = (CIdealObject*)((char*)link - 0x20);
                if (obj->FormatDebugDescription(text)) fprintf(g_pIdealDumpFile, "%s\n", text);
            }
            fprintf(g_pIdealDumpFile, "\n");
        }
        fprintf(g_pIdealDumpFile, "\n\n\n   ============= \310\304\305\300\313\334\315\333\305 \330\300\301\313\316\315\333 - %i \330\322\323\312 =============\n\n", freeTemplateCount);
        for (i = 0; i < secondaryCount; ++i)
            if (secondary[i] && !secondary[i]->deleted) secondary[i]->Slot08((int)g_pIdealDumpFile);

        fprintf(g_pIdealDumpFile, "\n       =============\n");
        fprintf(g_pIdealDumpFile, "n_used_templates - %i\n", freeTemplateCount);
        fprintf(g_pIdealDumpFile, "NOfTemplates - %i\n", secondaryCount);
        fprintf(g_pIdealDumpFile, "global_id_counter - %i\n", nextObjectId);
        fprintf(g_pIdealDumpFile, "\n       =============\n");
        for (i = 0; i < 64; ++i) {
            int columns = 0;
            if (!pages[i]) continue;
            fprintf(g_pIdealDumpFile, "StringBufs[%i]: head = %i\n", i, pages[i]->used);
            int j = 0;
            while (j < pages[i]->used) {
                int length = strlen(pages[i]->text + j);
                if (columns && columns + length + 3 > 75) {
                    fprintf(g_pIdealDumpFile, "\n");
                    columns = length + 3;
                } else columns += length + 3;
                fprintf(g_pIdealDumpFile, "%s   ", pages[i]->text + j);
                while (pages[i]->text[j] && j < pages[i]->used) ++j;
                while (!pages[i]->text[j] && j < pages[i]->used) ++j;
            }
            fprintf(g_pIdealDumpFile, "\n\n");
        }
        fprintf(g_pIdealDumpFile, "\n       =============\n");
        fprintf(g_pIdealDumpFile, "NOfStrings = %i\n", stringCount);
        for (i = 0; i < stringCount; ++i)
            if (strings[i]) fprintf(g_pIdealDumpFile, "strings_ptrs[%3i] = %s\n", i, strings[i]);
    }
    fflush(g_pIdealDumpFile);
    fclose(g_pIdealDumpFile);
}

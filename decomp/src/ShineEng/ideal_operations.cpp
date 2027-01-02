#include "ideal_object.h"
#include "entity_client.h"
#include "class_metadata.h"

extern "C" {
extern CEntity** g_ppServer_entities;
extern NetworkCvar g_cvar_ai_write_bot_log, g_cvar_ai_write_bot_errors;
extern float g_flServer_game_time;
extern unsigned g_aFastSqrtMantissaTable[];
void __cdecl WriteIdealDebugLogFormatted(CIdealWorld*, const char*, ...);
void __cdecl WriteIdealDebugLogFileFormatted(CIdealWorld*, const char*, ...);
unsigned __cdecl strlen(const char*);
void* __cdecl memset(void*, int, unsigned);
}
#pragma intrinsic(strlen, memset)
void FormatIdealXDataDebugLine(char*, CIdealOperationEntry*);

void CIdealWorld::ResetIdealWorldPools() {
    int i;
    for (i = 0; i < 512; ++i) {
        freeIndices[i] = i;
        objects[i] = 0;
        freeTemplates[i] = i;
        secondary[i] = 0;
    }
    for (i = 0; i < 80; ++i) {
        memset(&operations[i], 0, sizeof(operations[i]));
        operations[i].slotIndex = i;
        operationIndices[i] = i;
    }
    usedOperations = 0;
    freeCount = 0;
    freeTemplateCount = 0;
    objectCount = 0;
}

void CIdealWorld::RebuildIdealEventPriorityBuckets() {
    for (int i = 0; i < 6; ++i) priorities[i].Reset();
    for (ShineIntrusiveLink* link = pending.next; link != &pending; link = link->next) {
        CIdealObject* obj = (CIdealObject*)((char*)link - 0x58);
        if (obj->nextThink > g_flServer_game_time) break;
        int group = obj->thinkInterval;
        if (group < 0) group = 0;
        else if (group > 5) group = 5;
        obj->thinkList.InsertAfter(&priorities[group]);
    }
}

static inline float ApproximateLength(float* v) {
    float square = v[0]*v[0] + v[1]*v[1] + v[2]*v[2];
    unsigned bits = *(unsigned*)&square;
    float length;
    if (!bits) goto zero;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    length = *(float*)&bits;
    if (length == 0) {
    zero:
        return 0;
    }
    return length;
}

float CIdealWorld::EvaluateIdealPerceptionScore(IdealEventRecord* event) {
    if (!event) return 0;
    float score = event->paramB;
    if (event->option == 1)
        score = (1.0 - (g_flServer_game_time - event->createdAt) / event->paramA) * event->paramB;
    int attenuate = event->brightnessFlags & 0x18;
    float delta[3];
    delta[0] = event->center[0] - owner->origin[0];
    delta[1] = event->center[1] - owner->origin[1];
    delta[2] = event->center[2] - owner->origin[2];
    float distance = ApproximateLength(delta);
    if (attenuate && distance > event->size)
        score *= (event->size * event->size) / (distance * distance);
    return score;
}

int CIdealWorld::AcquireObjectIndex() {
    if (freeCount >= 511)
        InitializeIdealDebugLogDirectory((int)"\xce\xf8\xe8\xe1\xea\xe0! \xd1\xeb\xe8\xf8\xea\xee\xec \xec\xed\xee\xe3\xee \xee\xe1\xfa\xe5\xea\xf2\xee\xe2!");
    int i = (short)freeIndices.data[freeCount++];
    if (i >= objectCount) objectCount = i + 1;
    return i;
}

int CIdealWorld::AcquireTemplateIndex() {
    if (freeTemplateCount >= 511)
        InitializeIdealDebugLogDirectory((int)"\xce\xf8\xe8\xe1\xea\xe0! \xd1\xeb\xe8\xf8\xea\xee\xec \xec\xed\xee\xe3\xee \xf8\xe0\xe1\xeb\xee\xed\xee\xe2!");
    int i = (short)freeTemplates.data[freeTemplateCount++];
    if (i >= secondaryCount) secondaryCount = i + 1;
    return i;
}

int CIdealWorld::PopOperationIndex() {
    int i = operationIndices.data[usedOperations++];
    if (usedOperations >= 80) return -1;
    return i;
}

CIdealOperationEntry* CIdealWorld::AllocateIdealOperationSlot() {
    int i = PopOperationIndex();
    if (i == -1) {
        InitializeIdealDebugLogDirectory((int)"\xce\xf8\xe8\xe1\xea\xe0! \xcd\xe5\xf2 \xf1\xe2\xee\xe1\xee\xe4\xed\xfb\xf5 \xee\xef\xe5\xf0\xe0\xf6\xe8\xe9!");
        return 0;
    }
    operations[i].target = 0;
    operations[i].unused = 0;
    operations[i].source = 0;
    operations[i].inactive = 0;
    operations[i].args[1] = 0;
    operations[i].args[0] = 0;
    operations[i].args[2] = 0;
    operations[i].score = 0;
    operations[i].event = 0;
    operations[i].source = 0;
    operations[i].prototype = 0;
    operations[i].history = 0;
    if (i >= operationCount) operationCount = i + 1;
    return &operations[i];
}

void CIdealWorld::ResetIdealOperationPool() {
    for (int i = 0; i < 80; ++i) {
        operationIndices[i] = i;
        operations[i].unused = 1;
    }
    operationCount = 0;
    usedOperations = 0;
    traceCount = 0;
    pendingOps.Reset();
}

CIdealOperationEntry* CIdealWorld::CreateIdealOperationEntry(void* event, CIdealObject* sentence,
        CIdealObject* source, IdealOp::Selection type, CEntity* target, int a, int b, int c, int) {
    CIdealOperationEntry* op = AllocateIdealOperationSlot();
    if (!op) return 0;
    op->event = event;
    op->type = type;
    op->args[0] = a;
    op->args[1] = b;
    op->source = source;
    op->sourceIndex = 0;
    op->sourceId = 0;
    if (source) {
        op->sourceIndex = source->index;
        op->sourceId = source->id;
    }
    op->prototype = sentence;
    op->templateIndex = 0;
    op->templateId = 0;
    if (sentence) {
        op->templateIndex = sentence->index;
        op->templateId = sentence->id;
    }
    op->args[2] = c;
    op->target = target;
    if (target) op->entityIndex = target->number;
    else op->entityIndex = 0;
    op->score = 0;
    op->child.Reset();
    op->world.Reset();
    return op;
}

void CIdealWorld::ValidateOperations() {
    for (int i = 0; i < operationCount; ++i) {
        if (!operations[i].unused && operations[i].prototype && !operations[i].inactive)
            ValidateOperation(&operations[i]);
    }
}

bool CIdealWorld::ValidateOperation(CIdealOperationEntry* op) {
    bool valid = true, badParent = false, badSubject = false, badSentence = false;
    if (!op) return false;
    if (op->source) {
        CIdealObject* parent = objects[op->sourceIndex];
        if (parent != op->source || parent->deleted || parent->id != op->sourceId) {
            badParent = true;
            op->source = 0;
            valid = false;
        }
    }
    if (op->target) {
        CEntity* e = g_ppServer_entities[op->entityIndex];
        if (e != op->target || e->removedOrInvalid) {
            badSubject = true;
            op->target = 0;
            valid = false;
        }
    }
    if (op->prototype) {
        CIdealObject* sentence = objects[op->templateIndex];
        if (sentence != op->prototype || sentence->deleted || sentence->id != op->templateId) {
            badSentence = true;
            op->prototype = 0;
            valid = false;
        }
    }
    if (!valid && (g_cvar_ai_write_bot_errors.integerValue || g_cvar_ai_write_bot_log.integerValue)) {
        char text[16000] = { g_szEmptyString[0] };
        FormatIdealXDataDebugLine(text, op);
#define BAD_REFERENCE(flag, label) \
        if (flag) { \
            WriteIdealDebugLogFormatted(this, "Bad " label " in operation: %s\n", text); \
            WriteIdealDebugLogFileFormatted(this, "Bad " label " in operation: %s\n", text); \
        }
        BAD_REFERENCE(badParent, "Parent")
        BAD_REFERENCE(badSubject, "subject")
        BAD_REFERENCE(badSentence, "Sentence")
#undef BAD_REFERENCE
    }
    return valid;
}

int CIdealWorld::GetIndexedClampedDigitFromAIString(int index) {
    if (!owner) return 0;
    if (index < 0) return 0;
    char* digits = ((CSVPIdealBotObject*)owner)->skillDigits;
    if (digits) {
        int length = strlen(digits);
        if (length <= index) {
            if (length > 0) {
                int digit = digits[length - 1] - '0';
                if (digit < 0) return 0;
                if (digit > 9) digit = 9;
                return digit;
            }
        } else {
            int digit = digits[index] - '0';
            if (digit < 0) return 0;
            if (digit > 9) digit = 9;
            return digit;
        }
    }
    return 9;
}

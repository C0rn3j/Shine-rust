#include "ideal_classes.h"
#include "ideal_cache.h"
#include "guard.h"

CIdealInstructionObject::CIdealInstructionObject() {
    eventCount = 0;
    for (int i = 0; i < 6; ++i) {
        types[i] = 255;
        subscriptions[i].owner = this;
    }
    for (i = 0; i < 96; ++i)
        ((unsigned char*)subtypes)[i] = 255;
    for (i = 0; i < 4; ++i) {
        sentenceNames[i] = 0;
        sentences[i] = 0;
    }
}
CIdealInstructionObject::~CIdealInstructionObject() {}

CIdealRule::CIdealRule() {
    cacheSize = 5;
    operation = 0;
    evaluation = 0;
    evaluationName = 0;
    sentenceCount = 0;
    for (int i = 0; i < 6; ++i) {
        types[i] = 255;
        subscriptions[i].owner = this;
    }
    for (i = 0; i < 96; ++i)
        ((unsigned char*)subtypes)[i] = 255;
}
CIdealRule::~CIdealRule() {}

void CIdealInstructionObject::CopyTo(CIdealObject* object) {
    CIdealInstructionObject* dst = (CIdealInstructionObject*)object;
    if (dst && dst->type == type) {
        dst->eventCount = eventCount;
        for (int i = 0; i < 6; ++i) {
            dst->types[i] = types[i];
            for (int j = 0; j < 16; ++j)
                dst->subtypes[i][j] = subtypes[i][j];
        }
        for (i = 0; i < 4; ++i)
            dst->sentenceNames[i] = sentenceNames[i];
    }
}

void CIdealRule::CopyTo(CIdealObject* object) {
    CIdealRule* dst = (CIdealRule*)object;
    if (dst && dst->type == type) {
        dst->evaluationName = evaluationName;
        dst->sentenceCount = sentenceCount;
        for (int i = 0; i < 6; ++i) {
            dst->types[i] = types[i];
            for (int j = 0; j < 16; ++j)
                dst->subtypes[i][j] = subtypes[i][j];
        }
    }
}

void CIdealInstructionObject::ClearReferences(CIdealObject* other) {
    if (other) {
        switch (other->type) {
        case 2:
            for (int i = 0; i < 4; ++i)
                if (other == sentences[i]) sentences[i] = 0;
            break;
        }
        CIdealObject::ClearReferences(other);
    }
}

void CIdealRule::ClearReferences(CIdealObject* other) {
    if (other) {
        if (other->type == IdealKind::Procedure && other == evaluation)
            evaluation = 0;
        CIdealObject::ClearReferences(other);
    }
}

int CIdealInstructionObject::SerializedSize() {
    int bytes = CIdealObject::SerializedSize();
    for (int i = 0; i < 6; ++i)
        if (types[i] == 255) bytes += 21;
    for (i = 0; i < 6; ++i)
        for (int j = 0; j < 16; ++j)
            if (subtypes[i][j] == 255) ++bytes;
    for (i = 0; i < 4; ++i)
        if (!sentenceNames[i]) bytes += 6;
    return bytes;
}

int CIdealInstructionObject::GetClassSize() {
    int bytes = StorageBytes() + CacheBytes() + sizeof(*this);
    for (int i = 0; i < 6; ++i)
        bytes += subscriptions[i].entries.count * sizeof(IdealBucketEntry);
    return bytes + TemplateBytes();
}

int CIdealRule::GetClassSize() {
    int bytes = StorageBytes() + CacheBytes() + sizeof(*this);
    for (int i = 0; i < 6; ++i)
        bytes += subscriptions[i].entries.count * sizeof(IdealBucketEntry);
    return bytes + TemplateBytes();
}

void CIdealInstructionObject::PrepareSubscriptions() {
    eventCount = 0;
    for (int i = 0; i < 6; ++i) {
        int n = 0;
        if (types[i] != 255) {
            eventCount = i + 1;
            subscriptions[i].type = types[i];
            // Instruction scripts require a sentinel even for a full row.
            while (subtypes[i][n] != 255) ++n;
            subscriptions[i].Resize(n, subtypes[i]);
        }
    }
}

void CIdealRule::PrepareSubscriptions() {
    for (int i = 0; i < 6; ++i) {
        int n = 0;
        if (types[i] != 255) {
            subscriptions[i].type = types[i];
            while (subtypes[i][n] != 255) {
                if (++n >= 16) break;
            }
            subscriptions[i].Resize(n, subtypes[i]);
            sentenceCount = i + 1;
        }
    }
}

void CIdealRule::UnlinkAndDestroy() {
    SHINE_GUARD("CIdeal_Rule_Object::mfFree()") {
        deleted = 1;
        if (!calls) {
            if (!isTemplate)
                for (int i = 0; i < 6; ++i) subscriptions[i].Relink();
            DetachAndDestroy(&evaluation);
            evaluationName = 0;
            CIdealObject::UnlinkAndDestroy();
        }
    } SHINE_UNGUARD
}

int g_instructionFreeLine;
void CIdealInstructionObject::UnlinkAndDestroy() {
    SHINE_GUARD("CIdeal_Instruction_Object::mfFree()") {
        deleted = 1;
        if (!calls) {
            g_instructionFreeLine = 128;
            if (!isTemplate) {
                for (int i = 0; i < 6; ++i) {
                    g_instructionFreeLine = 132;
                    subscriptions[i].Relink();
                }
                g_instructionFreeLine = 134;
                for (i = 0; i < 4; ++i) {
                    g_instructionFreeLine = 136;
                    if (sentences[i]) {
                        g_instructionFreeLine = 138;
                        sentences[i]->UnlinkAndDestroy();
                        if (sentences[i] && sentences[i]->parent == this)
                            sentences[i]->parent = 0;
                        g_instructionFreeLine = 141;
                        sentences[i] = 0;
                    }
                }
            }
            CIdealObject::UnlinkAndDestroy();
        }
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_instructionFreeLine);
        throw;
    }
}

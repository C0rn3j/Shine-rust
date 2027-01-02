#include "ideal_cache.h"
#include "ideal_classes.h"
#include "guard.h"

IdealNamedFloatEntry::IdealNamedFloatEntry() {
    flags = 0;
    value = 0;
    name = 0;
    index = 0;
    next = 0;
}

char* GetIdealObjectTypeName(int type) {
    if (type > 0 && type < IdealKind::Count) {
        switch (type) {
        case IdealKind::Instruction: return "Instruction";
        case IdealKind::Sentence: return "Sentence";
        case IdealKind::Objective: return "Objective";
        case IdealKind::Rule: return "Rule";
        case IdealKind::Circumstance: return "Circumstance";
        case IdealKind::Trick: return "Trick";
        case IdealKind::Schedule: return "Schedule";
        case IdealKind::Procedure: return "Procedure";
        case IdealKind::WorldSpawn: return "WorldSpawn";
        case IdealKind::Interrupt: return "Interrupt";
        }
    }
    return "Unknown";
}

CIdealObject::CIdealObject() {
    extended = 0;
    storage = 0;
    options = 0;
    cacheSize = 1;
    initName = 0;
    initProcedure = 0;
    indexed = 0;
    floatCount = 0;
    named = 0;
    prototype = this;
    bucketLink.Reset();
    attachedId = 0;
    entityIndex = 0;
    skill = 0;
    thinkInterval = 0;
    queue.Reset();
    thinkList.Reset();
    thinkName = 0;
    key = 0;
    deleted = isTemplate = useCount = 0;
    index = 1023;
    thinkProcedure = 0;
    parent = 0;
    world = 0;
    name = 0;
    id = -1;
    nextThink = 0;
    chain = 0;
    calls = priority = 0;
    subtype = objectType = -1;
    cache = 0;
}

CIdealObject::~CIdealObject() {
    SHINE_GUARD("CIdealObject::~CIdealObject") {
        if (extended)
            delete extended;
        extended = 0;
        for (IdealNamedFloatEntry* entry = named; entry; ) {
            IdealNamedFloatEntry* current = entry;
            entry = entry->next;
            delete current;
        }
        if (indexed)
            delete[] indexed;
        if (cache)
            delete cache;
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngineHost->ReportContext("%s", functionName);
        g_pEngineHost->ReportContext("%s", name);
        throw;
    }
}

void CIdealObject::LinkToTypeBucket() {
    if (type < IdealKind::Count)
        bucketLink.InsertAfter(&world->buckets[type]);
}

bool CIdealWorld::IsIdealObjectActiveInBucket(CIdealObject* object, int type) {
    if (object && type > 0 && type < IdealKind::Count) {
        ShineIntrusiveLink* head = &buckets[type];
        for (ShineIntrusiveLink* link = head->next; link != head; link = link->next) {
            CIdealObject* candidate = (CIdealObject*)((char*)link - 0x20);
            if (candidate == object) {
                if (candidate->deleted)
                    return false;
                return true;
            }
        }
    }
    return false;
}

void CIdealWorld::InsertIdealObjectThinkNodeSorted(CIdealObject* object) {
    ShineIntrusiveLink* head = &pending;
    ShineIntrusiveLink* it = pending.next;
    while (it != head && *(float*)(it + 1) < object->nextThink)
        it = it->next;
    ShineIntrusiveLink* node = &object->queue;
    node->next = it;
    node->prev = it->prev;
    node->prev->next = node;
    node->next->prev = node;
}

void CIdealObject::ClearReferences(CIdealObject* other) {
    if (!other)
        return;
    if (other->type == IdealKind::Procedure) {
        if (other == initProcedure)
            initProcedure = 0;
        if (other == thinkProcedure)
            thinkProcedure = 0;
    }
    if (other->parent == this)
        other->parent = 0;
}

bool CIdealObject::DetachAndDestroy(CIdealProcedure** slot) {
    CIdealProcedure* object = *slot;
    if (!object)
        return true;
    bool owned;
    if (object->parent == this) {
        object->parent = 0;
        owned = true;
    } else {
        owned = false;
    }
    object->UnlinkAndDestroy();
    *slot = 0;
    return owned;
}

int CIdealObject::GetClassSize() {
    int extra = TemplateBytes();
    int bytes = 0;
    if (storage)
        bytes = blockCount * sizeof(IdealStorageBlock);
    if (extended)
        bytes += extended->GetClassSize();
    int cacheBytes = 0;
    if (cache)
        cacheBytes = cache->ClassSize();
    return extra + cacheBytes + sizeof(*this) + bytes;
}

unsigned short CIdealObject::GetStorageWord0(int i) { return GetStorageWord(i, 0); }
unsigned short CIdealObject::GetStorageWord1(int i) { return GetStorageWord(i, 1); }
bool CIdealObject::SetStorageWord0(int i, int value) {
    SetStorageWord(i, 0, (unsigned short)value);
    return true;
}
bool CIdealObject::SetStorageWord1(int i, int value) {
    SetStorageWord(i, 1, (unsigned short)value);
    return true;
}

int g_idealFreeLine;

void CIdealObject::UnlinkAndDestroy() {
    SHINE_GUARD("CIdealObject::mfFree()") {
        deleted = 1;
        if (!calls) {
            if (parent) {
                g_idealFreeLine = 156;
                parent->ClearReferences(this);
            }
            nextThink = -1;
            if (world) {
                int slot = index;
                if (isTemplate) {
                    --world->freeTemplateCount;
                    world->freeTemplates[world->freeTemplateCount] = slot;
                    world->secondary[slot] = 0;
                } else {
                    --world->freeCount;
                    world->freeIndices[world->freeCount] = slot;
                    world->objects[slot] = 0;
                }
            }
            g_idealFreeLine = 180;
            DetachAndDestroy(&thinkProcedure);
            thinkProcedure = 0;
            thinkName = 0;
            g_idealFreeLine = 183;
            DetachAndDestroy(&initProcedure);
            initProcedure = 0;
            initName = 0;
            g_idealFreeLine = 187;
            bucketLink.Unlink();
            g_idealFreeLine = 188;
            queue.Unlink();
            queue.Reset();
            g_idealFreeLine = 190;
            thinkList.Unlink();
            g_idealFreeLine = 191;
            thinkList.Reset();
            delete this;
        }
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_idealFreeLine);
        throw;
    }
}

int CIdealObject::SerializedSize() {
    int size = 0;
    if (!cache) size += 5;
    if (!indexed && !named) size += 9;
    if (!options) ++size;
    if (!attachedId && !key) size += 9;
    if (!thinkProcedure && thinkName) size += 24;
    if (!skill) ++size;
    if (!initProcedure && !initName) size += 5;
    if (!extended) size += 4;
    return size;
}

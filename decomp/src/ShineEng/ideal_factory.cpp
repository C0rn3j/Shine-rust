#include "ideal_classes.h"
#include "guard.h"

extern "C" {
void __cdecl WriteIdealDebugLogFileFormatted(CIdealWorld*, const char*, ...);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
}

CIdealObject* CIdealWorld::AllocateIdealObjectByType(unsigned type) {
    CIdealObject* object;
    switch (type) {
    case IdealKind::Instruction: object = new CIdealInstructionObject; break;
    case IdealKind::Sentence: object = new CIdealSentence; break;
    case IdealKind::Objective: object = new CIdealObjective; break;
    case IdealKind::Rule: object = new CIdealRule; break;
    case IdealKind::Circumstance: object = new CIdealCircumstance; break;
    case IdealKind::Procedure: object = new CIdealProcedure; break;
    case IdealKind::WorldSpawn: object = new CIdealWorldSpawn; break;
    default: object = 0; break;
    }
    if (object) {
        object->world = this;
        object->type = type;
        object->id = ++nextObjectId;
    }
    return object;
}

CIdealObject* CIdealWorld::AllocateIdealObjectIndexedSlot(unsigned type) {
    int i = AcquireObjectIndex();
    CIdealObject** slot = &objects[i];
    *slot = AllocateIdealObjectByType(type);
    CIdealObject* obj = objects[i];
    if (!obj) {
        freeIndices[--freeCount] = i;
        return 0;
    }
    obj->index = i;
    return obj;
}

int g_idealFillLine;

bool CIdealWorld::InitializeIdealObjectFromTemplate(CIdealObject* object) {
    SHINE_GUARD("CIdeal_AI_World::mfFillObjectFromTemplate") {
        if (!object || !object->name) return false;
        g_idealFillLine = 1121;
        CIdealObject* source = FindIdealObjectTemplateByName(object->type, object->name);
        if (!source) {
            if (object->type != IdealKind::Procedure)
                WriteIdealDebugLogFileFormatted(this, "Not found template for ideal object: %s\n", object->name);
            return false;
        }
        g_idealFillLine = 1135;
        source->CopyTo(object);
        object->mode = source->mode;
        object->initName = source->initName;
        object->thinkInterval = source->thinkInterval;
        object->thinkName = source->thinkName;
        object->name = source->name;
        object->deleted = 0;
        object->type = source->type;
        object->priority = source->priority;
        object->subtype = source->subtype;
        object->objectType = source->objectType;
        object->cacheSize = source->cacheSize;
        object->options = source->options;
        object->blockCount = source->blockCount;
        object->nextThink = 0;
        g_idealFillLine = 1136;
        object->prototype = source;
        if (source->useCount < 15) ++source->useCount;
        return true;
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_idealFillLine);
        throw;
    }
}

static inline unsigned char ObjectHash(int key, unsigned char type, unsigned char mode) {
    unsigned char* bytes = (unsigned char*)&key;
    return bytes[0] + bytes[1] + bytes[2] + bytes[3] + type + mode;
}

static inline void NextObject(ShineIntrusiveLink*& link, CIdealObject*& object) {
    object = (CIdealObject*)((char*)link - 0x20);
    link = link->next;
}

CIdealObject* CIdealWorld::FindIdealObjectInHashBucket(char* name, int key, unsigned char type,
                                                      unsigned char mode) {
    unsigned char hash = ObjectHash(key, type, mode);
    unsigned short* slot = &hashSlots[hash];
    CIdealObject* obj = objects[(short)*slot];
    if (obj && !obj->deleted) {
        if ((!key || key == obj->key) && mode == obj->mode && type == obj->type &&
            name && !_stricmp(obj->name, name)) return obj;
        if (ObjectHash(obj->key, obj->type, obj->mode) != hash) *slot = 511;
    } else {
        *slot = 511;
    }
    if (type > 0 && type < IdealKind::Count) {
        ShineIntrusiveLink* head = &buckets[type];
        ShineIntrusiveLink* link = head->next;
        if (key) {
            if (name) {
                while (link != head) {
                    NextObject(link, obj);
                    if (key == obj->key && mode == obj->mode && !_stricmp(obj->name, name) &&
                        !obj->deleted) goto cache;
                }
            } else {
                while (link != head) {
                    NextObject(link, obj);
                    if (key == obj->key && !obj->deleted) {
                        if (!obj->name) goto cache;
                        return obj;
                    }
                }
            }
        } else if (name) {
            while (link != head) {
                NextObject(link, obj);
                if (mode == obj->mode && !_stricmp(obj->name, name) && !obj->deleted) {
                    if (!obj->key) goto cache;
                    return obj;
                }
            }
        } else {
            while (link != head) {
                NextObject(link, obj);
                if (!obj->deleted) return obj;
            }
        }
    } else {
        for (int i = 0; i < objectCount; ++i)
            if (objects[i] && !objects[i]->deleted && objects[i]->type == type &&
                (!key || key == objects[i]->key) &&
                (!name || (mode == objects[i]->mode && !_stricmp(objects[i]->name, name))))
                return objects[i];
    }
    return 0;
cache:
    if ((type == IdealKind::Circumstance || type == IdealKind::Objective || type == IdealKind::Procedure) &&
        !(obj->options & 1))
        *slot = obj->index;
    return obj;
}

struct IdealTypeName {
    char* name;
    unsigned type;
};

static IdealTypeName idealTypes[] = {
    {"AI_Ideal_Instruction", 1}, {"Instruction", 1},
    {"AI_Ideal_Sentence", 2}, {"Sentence", 2},
    {"AI_Ideal_Objective", 3}, {"Objective", 3},
    {"AI_Ideal_Rule", 4}, {"Rule", 4},
    {"AI_Ideal_Circumstance", 5}, {"Circumstance", 5},
    {"AI_Ideal_Procedure", 8}, {"Procedure", 8},
    {"trick", 6}, {"shedule", 7}, {"worldspawn", 9},
    {"E_IO_Last_Object_Type", 11}
};

CIdealObject* CIdealWorld::FindOrCreateIdealObjectByTypeName(char* name) {
    if (name) {
        for (IdealTypeName* t = idealTypes; t->name && _stricmp(t->name, "E_IO_Last_Object_Type"); ++t)
            if (!_stricmp(t->name, name)) return AllocateIdealObjectByType(t->type);
    }
    return 0;
}

#include "world_events.h"
#include "factories/entity.h"
#include "guard.h"
#include "path_host.h"

extern "C" {
extern CEntity** g_ppServer_entities;
extern float g_flServer_game_time;
void* __cdecl memset(void*, int, unsigned);
__declspec(dllimport) void __cdecl free(void*);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl atoi(const char*);
__declspec(dllimport) double __cdecl atof(const char*);
__declspec(dllimport) int __cdecl sscanf(const char*, const char*, ...);
char* __cdecl strcpy(char*, const char*);
double __cdecl fabs(double);
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);
__declspec(dllimport) int __cdecl fscanf(_iobuf*, const char*, ...);
__declspec(dllimport) int __cdecl fflush(_iobuf*);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
int __cdecl FileLoadAllocatedNullTerminated(char*, void**);
}
#pragma intrinsic(memset, strcpy, fabs)
void FormatIdealObjectLogHeader(char*, IdealEventRecord*, const char*);
int IdealCountLeadingScriptWhitespace(char*);
int IdealSkipScriptTokenAndWhitespace(char*);
extern float g_vectorOrigin[3];
struct IdealStringPool {
    char* InternStringAndDecodeNewlines(char*);
};
extern IdealStringPool g_idealFallbackPool;

ShineTypedFieldDescriptor IdealEventRecord::fields[] = {
    {"max_radius", 4, 2}, {"min_radius", 8, 2}, {"power", 12, 2},
    {"Num", 16, 18}, {"event_free", 18, 1}, {"channel", 19, 20},
    {"event_type", 28, 20}, {"event_type", 28, 20}, {"event_sub_type", 29, 20},
    {"Brightness_flags", 30, 20}, {"law_type", 31, 20}, {"Event_time", 32, 2},
    {"Life_time", 36, 2}, {"Brightness", 40, 2}, {"position", 44, 5},
    {"size", 56, 2}, {"actor_type", 64, 18}, {"actor_num", 66, 18},
    {"actor_owner_type", 72, 18}, {"actor_owner_num", 74, 18},
    {"i_command", 76, 0}, {0, 0, 41}
};

IdealEventRecord::IdealEventRecord() {
    type = 255;
    subtype = 255;
    targetNumber = -1;
    sourceNumber = -1;
    createdAt = 0;
    paramA = 0;
    paramB = 0;
    flags = 0;
    center[0] = center[1] = center[2] = 0;
    target = 0;
    targetType = 0;
    source = 0;
    sourceType = 0;
    option = 0;
    param = 0;
    extraData = 0;
    extra54 = 0;
    extra58 = 0;
    state = 1;
}

IdealEventRecord::~IdealEventRecord() {
    if (extraData) free(extraData);
}

void IdealEventRecord::Reset() {
    state = 1;
    type = 255;
    subtype = 255;
    createdAt = 0;
    paramA = 0;
    paramB = 0;
    flags = 0;
    center[0] = center[1] = center[2] = 0;
    target = 0;
    targetType = 0;
    targetNumber = 0;
    source = 0;
    sourceType = 0;
    sourceNumber = 0;
    option = 0;
    param = 0;
    extraData = 0;
    extra54 = 0;
    extra58 = 0;
}

void IdealEventRecord::ValidateEntities() {
    if (!target && !source) return;
    if (target) {
        CEntity* entity = g_ppServer_entities[targetNumber];
        if (target != entity || !entity || entity->removedOrInvalid || entity->entityType != targetType)
            target = 0;
    }
    if (source) {
        CEntity* entity = g_ppServer_entities[sourceNumber];
        if (source != entity || !entity || entity->removedOrInvalid || entity->entityType != sourceType)
            source = 0;
    }
}

void IdealEventRecord::FormatName(char* dest) {
    if (dest) {
        *dest = 0;
        GetIdealEventTypeName(dest, type, subtype);
    }
}

void IdealEventRecord::SetTarget(CEntity* entity) {
    if (!entity) {
        target = 0;
        targetType = 0;
        targetNumber = 0;
        return;
    }
    target = entity;
    targetType = entity->entityType;
    targetNumber = entity->number;
}

void IdealEventRecord::SetSource(CEntity* entity) {
    if (!entity) {
        source = 0;
        sourceType = 0;
        sourceNumber = 0;
        return;
    }
    source = entity;
    sourceType = entity->entityType;
    sourceNumber = entity->number;
}

#define FIELD(T) ((T*)((unsigned)this + field->offset))

void IdealEventRecord::WriteMap(_iobuf* file) {
    for (ShineTypedFieldDescriptor* field = fields; field->name; ++field) {
        if (field->base) continue;
        int value, i, last;
        short small;
        char ch;
        unsigned char byte;
        float scalar, vec[3];
        char* text;
        CEntity* entity;
        switch (field->type) {
        case 0:
            value = *FIELD(int);
            if (value) fprintf(file, " \"%s\" \"%i\"\n", field->name, value);
            break;
        case 1:
        case 19:
            ch = *FIELD(char);
            if (ch) fprintf(file, " \"%s\" \"%i\"\n", field->name, ch);
            break;
        case 2:
            scalar = *FIELD(float);
            if (scalar) fprintf(file, " \"%s\" \"%.3f\"\n", field->name, scalar);
            break;
        case 18:
            small = *FIELD(short);
            if (small) fprintf(file, " \"%s\" \"%i\"\n", field->name, small);
            break;
        case 3:
            text = *FIELD(char*);
            if (text) fprintf(file, " \"%s\" \"%s\"\n", field->name, text);
            break;
        case 5:
            vec[0] = FIELD(float)[0];
            vec[1] = FIELD(float)[1];
            vec[2] = FIELD(float)[2];
            if (fabs(vec[0] - g_vectorOrigin[0]) > 0.031 ||
                fabs(vec[1] - g_vectorOrigin[1]) > 0.031 ||
                fabs(vec[2] - g_vectorOrigin[2]) > 0.031)
                fprintf(file, " \"%s\" \"%.3f %.3f %.3f\"\n", field->name, vec[0], vec[1], vec[2]);
            break;
        case 20:
            byte = *FIELD(unsigned char);
            if (byte) fprintf(file, " \"%s\" \"%i\"\n", field->name, byte);
            break;
        case 32:
        case 34:
            entity = *FIELD(CEntity*);
            if (entity) fprintf(file, " \"%s\" \"%i\"\n", field->name, entity->uniqueId);
            break;
        case 40:
            text = FIELD(char);
            if (text) fprintf(file, " \"%s\" \"%s\"\n", field->name, text);
            break;
        // Even the float list uses the integer format in this writer.
#define WRITE_LIST(T) \
            if (field->count > 0) { \
                last = -1; \
                for (i = 0; i < field->count; ++i) \
                    if (FIELD(T)[i]) last = i; \
                if (last >= 0) { \
                    fprintf(file, " \"%s\" \"", field->name); \
                    for (i = 0; i <= last; ++i) \
                        fprintf(file, "%i ", FIELD(T)[i]); \
                    fprintf(file, "\"\n"); \
                } \
            } \
            break
        case 12: WRITE_LIST(int);
        case 13: WRITE_LIST(float);
        case 16: WRITE_LIST(unsigned char);
        case 17: WRITE_LIST(short);
#undef WRITE_LIST
        }
    }
}

// The original falls through on a miss, leaving ParseField's -1 in EAX.
#pragma warning(push)
#pragma warning(disable: 4715)
int IdealEventRecord::ParseKeyValue(char* key, char* value) {
    if (!ParseField(key, value, fields))
        return 0;
}
#pragma warning(pop)

int IdealEventRecord::ParseField(char* key, char* value, ShineTypedFieldDescriptor* table) {
    for (ShineTypedFieldDescriptor* field = table; field->name; ++field)
        if (!_stricmp(field->name, key) && !field->base) goto found;
    return -1;
found:
    char text[256];
    float vector[3];
    int number, i, pos;
    float scalar = 0;
    switch (field->type) {
    case 3:
        *FIELD(char*) = g_idealFallbackPool.InternStringAndDecodeNewlines(value);
        break;
    case 5:
        sscanf(value, "%f %f %f", &vector[0], &vector[1], &vector[2]);
        FIELD(float)[0] = vector[0];
        FIELD(float)[1] = vector[1];
        FIELD(float)[2] = vector[2];
        break;
    case 0:
        *FIELD(int) = atoi(value);
        break;
    case 1:
    case 19:
    case 20:
        *FIELD(char) = (char)atoi(value);
        break;
    case 18:
        *FIELD(short) = (short)atoi(value);
        break;
    case 2:
        *FIELD(float) = (float)atof(value);
        break;
    case 8: {
        float angle = (float)atof(value);
        FIELD(float)[0] = 0;
        FIELD(float)[1] = angle;
        FIELD(float)[2] = 0;
        break;
    }
    case 34:
        *FIELD(int) = atoi(value);
        break;
    case 12:
        number = 0;
        i = 0;
        pos = IdealCountLeadingScriptWhitespace(value);
        while (sscanf(value + pos, "%i", &number) != -1) {
            FIELD(int)[i++] = number;
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
        }
        break;
    case 40:
        strcpy(FIELD(char), value);
        break;
    case 13:
        scalar = 0;
        i = 0;
        pos = IdealCountLeadingScriptWhitespace(value);
        while (sscanf(value + pos, "%f", &scalar) != -1) {
            FIELD(float)[i++] = scalar;
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
        }
        break;
    case 14:
        text[0] = 0;
        i = 0;
        pos = IdealCountLeadingScriptWhitespace(value);
        while (sscanf(value + pos, "%s", text) != -1) {
            FIELD(char*)[i++] = g_idealFallbackPool.InternStringAndDecodeNewlines(text);
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
        }
        break;
    case 16:
        number = 0;
        i = 0;
        pos = IdealCountLeadingScriptWhitespace(value);
        while (sscanf(value + pos, "%i", &number) != -1) {
            FIELD(unsigned char)[i++] = (unsigned char)number;
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
        }
        break;
    case 17:
        number = 0;
        i = 0;
        pos = IdealCountLeadingScriptWhitespace(value);
        while (sscanf(value + pos, "%i", &number) != -1) {
            FIELD(short)[i++] = (short)number;
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
        }
        break;
    }
    return 0;
}
#undef FIELD

void IdealEventRecord::ApplyPairs(CSObjectParser* parser) {
    if (parser)
        for (int i = 0; i < parser->count; ++i)
            ParseKeyValue(parser->pairs[i].key, parser->pairs[i].value);
}

CWorldEventHeap::CWorldEventHeap() {
    eventCounter = 0;
    channels = 0;
    capacity = 0;
    active.Reset();
    used = 0;
}
CWorldEventHeap::~CWorldEventHeap() {}

int CWorldEventHeap::PruneExpired() {
    SHINE_GUARD("CWorld_Event_Heap::mfCleanHeap") {
        int count = 0;
        for (ShineIntrusiveLink* link = active.next; link != &active; ) {
            IdealEventRecord* event = (IdealEventRecord*)((char*)link - 0x14);
            link = link->next;
            if (event->createdAt + event->paramA < g_flServer_game_time || event->state == 1) {
                Release(event);
                ++count;
            }
        }
        return count;
    } SHINE_UNGUARD
}

void CWorldEventHeap::Release(IdealEventRecord* event) {
    event->link.Unlink();
    Index(--used) = event->poolIndex;
    event->Reset();
}

int CWorldEventHeap::AllocateIndex() {
    if (used >= capacity) return -1;
    int slot = Index(used);
    ++used;
    if (highWater <= slot) highWater = slot + 1;
    return slot;
}

void CWorldEventHeap::Reset() {
    for (int i = 0; i < capacity; ++i) {
        Index(i) = i;
        At(i)->Reset();
    }
    for (i = 0; i < capacity; ++i) At(i)->poolIndex = i;
    used = 0;
    highWater = 0;
    active.Reset();
}

void CWorldEventHeap::LinkEventHeapNodeToFreeList(int i) {
    if (i >= 0 && i < capacity)
        At(i)->link.InsertAfter(&active);
}

IdealEventRecord* CWorldEventHeap::AllocateEventHeapRecord() {
    int slot = AllocateIndex();
    if (slot < 0 || slot >= capacity) return 0;
    At(slot)->Reset();
    ++eventCounter;
    return At(slot);
}

static inline void* ResizeStorage(void* data, unsigned size) {
    return g_pMemoryAllocator->Reallocate(data, size, (unsigned)"TArray");
}

static inline void ResizeArray(ShineArray& array, int n, int stride) {
    array.count = array.capacity = n;
    array.data = ResizeStorage(array.data, array.capacity * stride);
    memset(array.data, 0, array.count * stride);
}
void CWorldEventHeap::Initialize(int n) {
    channels = 0;
    ResizeArray(records, n, sizeof(IdealEventRecord));
    ResizeArray(indices, n, sizeof(int));
    capacity = n;
    Reset();
}

unsigned CWorldEventHeap::AllocateChannel() {
    unsigned bit = 1;
    for (int i = 0; i < 31; ++i) {
        if (!(channels & bit)) {
            channels |= bit;
            return bit;
        }
        bit <<= 1;
    }
    return 0;
}

void CWorldEventHeap::ReleaseChannel(unsigned bit) { channels &= ~bit; }

void CWorldEventHeap::Slot08(int output) {
    char buffer[2048];
    _iobuf* file = (_iobuf*)output;
    if (!file) return;
    ShineIntrusiveLink* link = active.next;
    fprintf(file, "NOfEvents    = %i\n", highWater);
    fprintf(file, "max_events   = %i\n", capacity);
    fprintf(file, "n_used_Events= %i\n", used);
    fprintf(file, "EventCounter = %i\n", eventCounter);
    fprintf(file, "time         = %f\n", g_flServer_game_time);
    fprintf(file, "_______________Events:_______________\n");
    while (link != &active) {
        IdealEventRecord* event = (IdealEventRecord*)((char*)link - 0x14);
        link = link->next;
        FormatIdealObjectLogHeader(buffer, event, "\n  ");
        fprintf(file, "%s\n", buffer);
    }
    fprintf(file, "_____________________________________\n");
}

int CWorldEventHeap::GetClassSize() {
    return sizeof(*this) + records.count * sizeof(IdealEventRecord) + indices.count * sizeof(int);
}

void CWorldEventHeap::Save(char* directory) {
    if (!directory) return;
    char path[1024];
    g_pRealShineApp->BuildPath("EventHeap.sve", directory, path);
    static _iobuf* file;
    file = fopen(path, "w");
    if (file) {
        fprintf(file, "%i\n", eventCounter);
        fprintf(file, "%i\n", highWater);
        fprintf(file, "%i\n", capacity);
        fprintf(file, "%i\n", used);
        fflush(file);
        fclose(file);
        SaveMap(directory);
    }
}

void CWorldEventHeap::Load(char* directory) {
    if (!directory) return;
    char path[1024];
    g_pRealShineApp->BuildPath("EventHeap.sve", directory, path);
    static _iobuf* file;
    file = fopen(path, "r");
    if (file) {
        fscanf(file, "%i\n", &eventCounter);
        fscanf(file, "%i\n", &highWater);
        fscanf(file, "%i\n", &capacity);
        fscanf(file, "%i\n", &used);
        fclose(file);
        Reset();
        g_pRealShineApp->BuildPath("Events.map", directory, path);
        void* text = 0;
        int size = FileLoadAllocatedNullTerminated(path, &text);
        if (text) {
            if (size) ParseMap((char*)text);
            if (text) g_pMemoryAllocator->Free(text);
        }
    }
}

void CWorldEventHeap::SaveMap(char* directory) {
    if (!directory) return;
    char path[1024];
    g_pRealShineApp->BuildPath("Events.map", directory, path);
    static _iobuf* file;
    file = fopen(path, "w");
    if (file) {
        for (int i = 0; i < highWater; ++i) {
            if (!At(i)->state) {
                fprintf(file, "{\n");
                At(i)->WriteMap(file);
                fprintf(file, "}\n");
            }
        }
        fflush(file);
        fclose(file);
    }
}

void CWorldEventHeap::ParseMap(char* text) {
    CSObjectParser* parser = new CSObjectParser;
    while (text) {
        parser->Reset();
        text = parser->Parse(text);
        for (int i = 0; i < parser->count; ++i) {
            if (!_stricmp(parser->pairs[i].key, "Num")) {
                IdealEventRecord* event = At(atoi(parser->pairs[i].value));
                if (event) {
                    event->Reset();
                    event->ApplyPairs(parser);
                }
                break;
            }
        }
    }
    delete parser;
    RebuildCounts();
}

void CWorldEventHeap::RebuildCounts() {
    used = 0;
    for (int i = 0; i < capacity; ++i)
        if (At(i)->state) ++used;
    int j = used;
    for (i = 0; i < capacity; ++i)
        if (At(i)->state) Index(j++) = i;
}

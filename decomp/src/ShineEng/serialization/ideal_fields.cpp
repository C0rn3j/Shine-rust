#include "../ideal_object.h"
#include "../factories/entity.h"
#include "../server_movement.h"

extern "C" {
__declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);
__declspec(dllimport) int __cdecl sscanf(const char*, const char*, ...);
__declspec(dllimport) int __cdecl atoi(const char*);
}

int IdealCountLeadingScriptWhitespace(char*);
int IdealSkipScriptTokenAndWhitespace(char*);

enum IdealFieldType {
    DTYPE_LSTRING = 3,
    DTYPE_LSTRING_LIST = 14,
    DTYPE_STRING_IND = 32,
    DTYPE_STRING_IND_LIST = 33,
    DTYPE_OTHER_GLOBAL_ID = 34,
    DTYPE_OTHER_IO_GLOBAL_ID = 35,
    DTYPE_OTHER_IO_GLOBAL_ID_LIST = 36,
    DTYPE_REFERENCE_POINT_NUM = 37
};

static inline char* InternFieldString(CIdealWorld* world, char* text) {
    char* result;
    if (!world || !(result = world->InternIdealStringWithEscapes(text)))
        result = g_idealFallbackPool.InternStringAndDecodeNewlines(text);
    return result;
}

#define FIELD(type) ((type*)((char*)base + field->offset))

void CIdealObject::ReadTypedFieldFromString(void* base, ShineTypedFieldDescriptor* field, char* value) {
    if (!base || !field || !value)
        return;
    char text[128];
    int number = 0;
    int i, pos;
    switch (field->type) {
    case DTYPE_LSTRING:
        *FIELD(char*) = InternFieldString(world, value);
        break;
    // As in the base reader, lists stop at EOF, independent of the descriptor count.
    case DTYPE_LSTRING_LIST:
        text[0] = 0;
        i = 0;
        pos = IdealCountLeadingScriptWhitespace(value);
        while (sscanf(value + pos, "%s", text) != -1) {
            FIELD(char*)[i++] = InternFieldString(world, text);
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
        }
        break;
    // ResolveReferences replaces the saved IDs with pointers after loading.
    case DTYPE_OTHER_GLOBAL_ID:
        *FIELD(int) = atoi(value);
        break;
    case DTYPE_OTHER_IO_GLOBAL_ID:
        *FIELD(int) = atoi(value);
        break;
    case DTYPE_OTHER_IO_GLOBAL_ID_LIST:
        number = 0;
        i = 0;
        pos = IdealCountLeadingScriptWhitespace(value);
        while (sscanf(value + pos, "%i", &number) != -1) {
            FIELD(int)[i++] = number;
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
        }
        break;
    case DTYPE_REFERENCE_POINT_NUM:
        *FIELD(int) = atoi(value);
        break;
    case DTYPE_STRING_IND:
        if (world)
            *FIELD(short) = (short)world->InternIdealString(value);
        break;
    case DTYPE_STRING_IND_LIST:
        if (world) {
            text[0] = 0;
            i = 0;
            pos = IdealCountLeadingScriptWhitespace(value);
            while (sscanf(value + pos, "%s", text) != -1) {
                FIELD(short)[i++] = (short)world->InternIdealString(text);
                pos += IdealSkipScriptTokenAndWhitespace(value + pos);
            }
        }
        break;
    default:
        CShineObject::ReadTypedFieldFromString(base, field, value);
    }
}

void CIdealObject::WriteNonDefaultFields(_iobuf* file, void* base, ShineTypedFieldDescriptor* field) {
    if (!base || !field || !file)
        return;
    short index;
    int i, last;
    CEntity* entity;
    CIdealObject* object;
    CWaypointNode* point;
    switch (field->type) {
    case DTYPE_STRING_IND:
        if (world) {
            index = *FIELD(short);
            if (index)
                fprintf(file, " \"%s\" \"%s\"\n", field->name, world->strings[index]);
        }
        break;
    case DTYPE_OTHER_GLOBAL_ID:
        entity = *FIELD(CEntity*);
        if (entity)
            fprintf(file, " \"%s\" \"%i\"\n", field->name, entity->uniqueId);
        break;
    case DTYPE_OTHER_IO_GLOBAL_ID:
        object = *FIELD(CIdealObject*);
        if (object)
            fprintf(file, " \"%s\" \"%i\"\n", field->name, object->id);
        break;
    case DTYPE_OTHER_IO_GLOBAL_ID_LIST:
        if (field->count > 0) {
            last = -1;
            for (i = 0; i < field->count; ++i)
                if (FIELD(CIdealObject*)[i])
                    last = i;
            if (last >= 0) {
                fprintf(file, " \"%s\" \"", field->name);
                for (i = 0; i <= last; ++i) {
                    object = FIELD(CIdealObject*)[i];
                    if (object)
                        fprintf(file, " %i", object->id);
                    else
                        fprintf(file, " -1");
                }
                fprintf(file, "\"\n");
            }
        }
        break;
    case DTYPE_REFERENCE_POINT_NUM:
        point = *FIELD(CWaypointNode*);
        if (point)
            fprintf(file, " \"%s\" \"%i\"\n", field->name, *(unsigned short*)((char*)point + 0xdc));
        break;
    case DTYPE_STRING_IND_LIST:
        if (world && field->count > 0) {
            last = -1;
            for (i = 0; i < field->count; ++i)
                if (FIELD(short)[i])
                    last = i;
            if (last >= 0) {
                fprintf(file, " \"%s\" \"", field->name);
                for (i = 0; i <= last; ++i) {
                    index = FIELD(short)[i];
                    if (index)
                        fprintf(file, " %s", world->strings[index]);
                    else
                        fprintf(file, " NULL");
                }
                fprintf(file, "\"\n");
            }
        }
        break;
    default:
        CShineObject::WriteNonDefaultFields(file, base, field);
    }
}

#undef FIELD

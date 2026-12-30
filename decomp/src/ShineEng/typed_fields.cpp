#include "shine_object.h"
#include "eng_types.h"

extern "C" {
extern ShineEngineHost* g_pEngineHost;
__declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);
__declspec(dllimport) int __cdecl sscanf(const char*, const char*, ...);
__declspec(dllimport) int __cdecl atoi(const char*);
__declspec(dllimport) double __cdecl atof(const char*);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned);
char* __cdecl strcpy(char*, const char*);
double __cdecl fabs(double);
#pragma intrinsic(strcpy, fabs)
}

extern float g_vectorOrigin[3];
int IdealCountLeadingScriptWhitespace(char*);
int IdealSkipScriptTokenAndWhitespace(char*);

struct IdealStringPool {
    char* InternStringAndDecodeNewlines(char*);
};
extern IdealStringPool g_idealFallbackPool;

enum ShineFieldType {
    DTYPE_INT, DTYPE_BYTE, DTYPE_FLOAT, DTYPE_LSTRING, DTYPE_GSTRING,
    DTYPE_VECTOR, DTYPE_BVECTOR, DTYPE_BFLOAT, DTYPE_ANGLEHACK,
    DTYPE_EDICT, DTYPE_ITEM, DTYPE_CLIENT, DTYPE_INT_LIST, DTYPE_FLOAT_LIST,
    DTYPE_LSTRING_LIST, DTYPE_VECTOR_LIST, DTYPE_UCHAR_LIST, DTYPE_SHORT_LIST,
    DTYPE_SHORT_INT, DTYPE_CHAR, DTYPE_UCHAR,
    DTYPE_VAR_IN_TARRAY0, DTYPE_VAR_IN_TARRAY1, DTYPE_VAR_IN_TARRAY2,
    DTYPE_VAR_IN_TARRAY3, DTYPE_VAR_IN_TARRAY4, DTYPE_VAR_IN_TARRAY5,
    DTYPE_VAR_IN_TARRAY6, DTYPE_VAR_IN_TARRAY7, DTYPE_VAR_IN_TARRAY8,
    DTYPE_VAR_IN_TARRAY9, DTYPE_VAR_IN_TARRAY10,
    DTYPE_STRING_IND, DTYPE_STRING_IND_LIST, DTYPE_OTHER_GLOBAL_ID,
    DTYPE_OTHER_IO_GLOBAL_ID, DTYPE_OTHER_IO_GLOBAL_ID_LIST,
    DTYPE_REFERENCE_POINT_NUM, DTYPE_FUNCTION, DTYPE_CLIENT_NUM,
    DTYPE_OSTRING, DTYPE_IGNORE
};

extern "C" char* __cdecl DataTypeCodeToString(int type) {
    switch (type) {
    case DTYPE_INT: return "INT";
    case DTYPE_BYTE: return "BYTE";
    case DTYPE_FLOAT: return "FLOAT";
    case DTYPE_LSTRING: return "LSTRING";
    case DTYPE_GSTRING: return "GSTRING";
    case DTYPE_VECTOR: return "VECTOR";
    case DTYPE_BVECTOR: return "BVECTOR";
    case DTYPE_BFLOAT: return "BFLOAT";
    case DTYPE_ANGLEHACK: return "ANGLEHACK";
    case DTYPE_EDICT: return "EDICT";
    case DTYPE_ITEM: return "ITEM";
    case DTYPE_CLIENT: return "CLIENT";
    case DTYPE_INT_LIST: return "INT_LIST";
    case DTYPE_FLOAT_LIST: return "FLOAT_LIST";
    case DTYPE_LSTRING_LIST: return "LSTRING_LIST";
    case DTYPE_VECTOR_LIST: return "VECTOR_LIST";
    case DTYPE_UCHAR_LIST: return "UCHAR_LIST";
    case DTYPE_SHORT_LIST: return "SHORT_LIST";
    case DTYPE_SHORT_INT: return "SHORT_INT";
    case DTYPE_CHAR: return "CHAR";
    case DTYPE_UCHAR: return "UCHAR";
    case DTYPE_VAR_IN_TARRAY0: return "VAR_IN_TARRAY0";
    case DTYPE_VAR_IN_TARRAY1: return "VAR_IN_TARRAY1";
    case DTYPE_VAR_IN_TARRAY2: return "VAR_IN_TARRAY2";
    case DTYPE_VAR_IN_TARRAY3: return "VAR_IN_TARRAY3";
    case DTYPE_VAR_IN_TARRAY4: return "VAR_IN_TARRAY4";
    case DTYPE_VAR_IN_TARRAY5: return "VAR_IN_TARRAY5";
    case DTYPE_VAR_IN_TARRAY6: return "VAR_IN_TARRAY6";
    case DTYPE_VAR_IN_TARRAY7: return "VAR_IN_TARRAY7";
    case DTYPE_VAR_IN_TARRAY8: return "VAR_IN_TARRAY8";
    case DTYPE_VAR_IN_TARRAY9: return "VAR_IN_TARRAY9";
    case DTYPE_VAR_IN_TARRAY10: return "VAR_IN_TARRAY10";
    case DTYPE_STRING_IND: return "STRING_IND";
    case DTYPE_STRING_IND_LIST: return "STRING_IND_LIST";
    case DTYPE_OTHER_GLOBAL_ID: return "OTHER_GLOBAL_ID";
    case DTYPE_OTHER_IO_GLOBAL_ID: return "OTHER_IO_GLOBAL_ID";
    case DTYPE_OTHER_IO_GLOBAL_ID_LIST: return "OTHER_IO_GLOBAL_ID_LIST";
    case DTYPE_REFERENCE_POINT_NUM: return "REFERENCE_POINT_NUM";
    case DTYPE_FUNCTION: return "FUNCTION";
    case DTYPE_CLIENT_NUM: return "CLIENT_NUM";
    case DTYPE_OSTRING: return "OSTRING";
    case DTYPE_IGNORE: return "IGNORE";
    default: return "UNKNOWN!!!";
    }
}

struct CRefPoint;

static inline unsigned short ReferencePointNumber(CRefPoint* point) {
    return *(unsigned short*)((char*)point + 0xdc);
}

// Field offsets are relative to the base selected by GetFieldBase.
#define FIELD(type) ((type*)((char*)base + field->offset))

void CShineObject::WriteNonDefaultFields(_iobuf* file, void* base, ShineTypedFieldDescriptor* field) {
    if (!base || !field || !file)
        return;
    int i, row, component, last;
    float scalar, v[3];
    char* text;
    int number;
    char ch;
    unsigned char byte;
    CRefPoint* point;
    switch (field->type) {
    case DTYPE_INT:
        number = *FIELD(int);
        if (number)
            fprintf(file, " \"%s\" \"%i\"\n", field->name, number);
        break;
    case DTYPE_BYTE:
    case DTYPE_CHAR:
        ch = *FIELD(char);
        if (ch)
            fprintf(file, " \"%s\" \"%i\"\n", field->name, ch);
        break;
    case DTYPE_FLOAT:
        scalar = *FIELD(float);
        if (scalar)
            fprintf(file, " \"%s\" \"%.4f\"\n", field->name, scalar);
        break;
    case DTYPE_LSTRING:
        text = *FIELD(char*);
        if (text)
            fprintf(file, " \"%s\" \"%s\"\n", field->name, text);
        break;
    case DTYPE_VECTOR: {
        v[0] = FIELD(float)[0];
        v[1] = FIELD(float)[1];
        v[2] = FIELD(float)[2];
        if (fabs(v[0] - g_vectorOrigin[0]) > 0.031 ||
            fabs(v[1] - g_vectorOrigin[1]) > 0.031 ||
            fabs(v[2] - g_vectorOrigin[2]) > 0.031)
            fprintf(file, " \"%s\" \"%.3f %.3f %.3f\"\n", field->name, v[0], v[1], v[2]);
        break;
    }
    case DTYPE_ANGLEHACK:
        scalar = FIELD(float)[1];
        if (scalar)
            fprintf(file, " \"%s\" \"0 %.3f 0\"\n", field->name, scalar);
        break;
    // Lists preserve interior zeroes and omit the default-valued suffix.
    case DTYPE_INT_LIST:
        if (field->count > 0) {
            last = -1;
            for (i = 0; i < field->count; ++i)
                if (FIELD(int)[i])
                    last = i;
            if (last >= 0) {
                fprintf(file, " \"%s\" \"", field->name);
                for (i = 0; i <= last; ++i)
                    fprintf(file, "%i ", FIELD(int)[i]);
                fprintf(file, "\"\n");
            }
        }
        break;
    case DTYPE_FLOAT_LIST:
        if (field->count > 0) {
            last = -1;
            for (i = 0; i < field->count; ++i)
                if (FIELD(float)[i])
                    last = i;
            if (last >= 0) {
                fprintf(file, " \"%s\" \"", field->name);
                for (i = 0; i <= last; ++i)
                    fprintf(file, "%f ", FIELD(float)[i]);
                fprintf(file, "\"\n");
            }
        }
        break;
    case DTYPE_LSTRING_LIST:
        if (field->count > 0) {
            last = -1;
            for (i = 0; i < field->count; ++i)
                if (FIELD(char*)[i])
                    last = i;
            if (last >= 0) {
                fprintf(file, " \"%s\" \"", field->name);
                for (i = 0; i <= last; ++i) {
                    if (FIELD(char*)[i])
                        fprintf(file, "%s ", FIELD(char*)[i]);
                    else
                        fprintf(file, "NULL ");
                }
                fprintf(file, "\"\n");
            }
        }
        break;
    case DTYPE_VECTOR_LIST:
        if (field->count > 0) {
            last = -1;
            for (row = 0; row < field->count; ++row)
                for (component = 0; component < 3; ++component)
                    if (FIELD(float)[row * 3 + component]) {
                        last = row;
                        break;
                    }
            if (last >= 0) {
                fprintf(file, " \"%s\" \"", field->name);
                int offset = 0;
                for (row = 0; row <= last; ++row) {
                    fprintf(file, "  ");
                    for (component = 0; component < 3; ++component, offset += sizeof(float))
                        fprintf(file, " %f", *(float*)((char*)base + field->offset + offset));
                }
                fprintf(file, "\"\n");
            }
        }
        break;
    case DTYPE_UCHAR_LIST:
        if (field->count > 0) {
            last = -1;
            for (i = 0; i < field->count; ++i)
                if (FIELD(unsigned char)[i])
                    last = i;
            if (last >= 0) {
                fprintf(file, " \"%s\" \"", field->name);
                for (i = 0; i <= last; ++i)
                    fprintf(file, "%i ", FIELD(unsigned char)[i]);
                fprintf(file, "\"\n");
            }
        }
        break;
    case DTYPE_SHORT_LIST:
        if (field->count > 0) {
            last = -1;
            for (i = 0; i < field->count; ++i)
                if (FIELD(short)[i])
                    last = i;
            if (last >= 0) {
                fprintf(file, " \"%s\" \"", field->name);
                for (i = 0; i <= last; ++i)
                    fprintf(file, "%i ", FIELD(short)[i]);
                fprintf(file, "\"\n");
            }
        }
        break;
    case DTYPE_SHORT_INT:
        number = *FIELD(short);
        if (number)
            fprintf(file, " \"%s\" \"%i\"\n", field->name, number);
        break;
    case DTYPE_UCHAR:
        byte = *FIELD(unsigned char);
        if (byte)
            fprintf(file, " \"%s\" \"%i\"\n", field->name, byte);
        break;
    case DTYPE_REFERENCE_POINT_NUM:
        point = *FIELD(CRefPoint*);
        if (point)
            fprintf(file, " \"%s\" \"%i\"\n", field->name, ReferencePointNumber(point));
        break;
    case DTYPE_OSTRING:
        text = FIELD(char);
        if (text && *text)
            fprintf(file, " \"%s\" \"%s\"\n", field->name, text);
        break;
    case DTYPE_IGNORE:
        break;
    default:
        g_pEngineHost->PrintFormatted(3, "%i is not correct DATA TYPE\n", field->type);
    }
}

void CShineObject::ReadTypedFieldFromString(void* base, ShineTypedFieldDescriptor* field, char* value) {
    if (!base || !field || !value)
        return;
    char text[256];
    float vector[3];
    int number = 0;
    float scalar = 0;
    int i, pos;
    switch (field->type) {
    case DTYPE_INT:
        *FIELD(int) = atoi(value);
        break;
    case DTYPE_BYTE:
    case DTYPE_CHAR:
        *FIELD(char) = (char)atoi(value);
        break;
    case DTYPE_FLOAT:
        *FIELD(float) = (float)atof(value);
        break;
    case DTYPE_LSTRING:
        *FIELD(char*) = g_idealFallbackPool.InternStringAndDecodeNewlines(value);
        break;
    case DTYPE_VECTOR:
        sscanf(value, "%f %f %f", &vector[0], &vector[1], &vector[2]);
        FIELD(float)[0] = vector[0];
        FIELD(float)[1] = vector[1];
        FIELD(float)[2] = vector[2];
        break;
    case DTYPE_ANGLEHACK:
        scalar = (float)atof(value);
        FIELD(float)[0] = 0;
        FIELD(float)[1] = scalar;
        FIELD(float)[2] = 0;
        break;
    // The original list reader stops at EOF, independent of the descriptor count.
    case DTYPE_INT_LIST:
        number = 0;
        i = 0;
        pos = IdealCountLeadingScriptWhitespace(value);
        while (sscanf(value + pos, "%i", &number) != -1) {
            FIELD(int)[i++] = number;
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
        }
        break;
    case DTYPE_FLOAT_LIST:
        scalar = 0;
        i = 0;
        pos = IdealCountLeadingScriptWhitespace(value);
        while (sscanf(value + pos, "%f", &scalar) != -1) {
            FIELD(float)[i++] = scalar;
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
        }
        break;
    case DTYPE_LSTRING_LIST:
        text[0] = 0;
        i = 0;
        pos = IdealCountLeadingScriptWhitespace(value);
        while (sscanf(value + pos, "%s", text) != -1) {
            FIELD(char*)[i++] = g_idealFallbackPool.InternStringAndDecodeNewlines(text);
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
        }
        break;
    case DTYPE_VECTOR_LIST:
        vector[0] = vector[1] = vector[2] = 0;
        i = 0;
        pos = IdealCountLeadingScriptWhitespace(value);
        while (sscanf(value + pos, "%f %f %f", &vector[0], &vector[1], &vector[2]) != -1) {
            FIELD(float)[i++] = vector[0];
            FIELD(float)[i++] = vector[1];
            FIELD(float)[i++] = vector[2];
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
        }
        break;
    case DTYPE_UCHAR_LIST:
        number = 0;
        i = 0;
        pos = IdealCountLeadingScriptWhitespace(value);
        while (sscanf(value + pos, "%i", &number) != -1) {
            FIELD(unsigned char)[i++] = (unsigned char)number;
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
        }
        break;
    case DTYPE_SHORT_LIST:
        number = 0;
        i = 0;
        pos = IdealCountLeadingScriptWhitespace(value);
        while (sscanf(value + pos, "%i", &number) != -1) {
            FIELD(short)[i++] = (short)number;
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
        }
        break;
    case DTYPE_SHORT_INT:
        *FIELD(short) = (short)atoi(value);
        break;
    case DTYPE_UCHAR:
        *FIELD(unsigned char) = (unsigned char)atoi(value);
        break;
    case DTYPE_REFERENCE_POINT_NUM:
        *FIELD(int) = atoi(value);
        break;
    case DTYPE_OSTRING:
        if (field->count)
            strncpy(FIELD(char), value, field->count);
        else
            strcpy(FIELD(char), value);
        break;
    case DTYPE_IGNORE:
        break;
    default:
        g_pEngineHost->PrintFormatted(3, "%i is not correct DATA TYPE\n", field->type);
    }
}

#undef FIELD

// The linker folded these two default handlers to the same address.
int CShineObject::ReadFields(char*, char*) {
    return -1;
}

int CShineObject::ParseKeyValue(char*, char*) {
    return -1;
}

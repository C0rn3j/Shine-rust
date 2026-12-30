#include "shine_object.h"

extern "C" __declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
extern "C" __declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);
extern "C" char* __cdecl DataTypeCodeToString(int);

CShineObject::CShineObject() {}
CShineObject::~CShineObject() {}

unsigned char CShineObject::Slot20(int) {
    return 1;
}

void CShineObject::WriteFieldTable(_iobuf* file, ShineTypedFieldDescriptor* fields, void* context) {
    for (; fields->name; ++fields) {
        void* base = GetFieldBase(fields, context);
        if (base)
            WriteNonDefaultFields(file, base, fields);
    }
}

void* CShineObject::GetFieldBase(ShineTypedFieldDescriptor* field, void* context) {
    if (field) {
        if (!field->base)
            return this;
        if (field->base == 3)
            return context;
    }
    return 0;
}

int CShineObject::FindCaseInsensitiveEntry(char* key, char* value,
                                           ShineTypedFieldDescriptor* fields, void* context) {
    if (!key || !*key)
        return -2;
    for (ShineTypedFieldDescriptor* p = fields; p->name; ++p) {
        if (!_stricmp(p->name, key)) {
            void* base = GetFieldBase(p, context);
            if (base) {
                ReadTypedFieldFromString(base, p, value);
                return 0;
            }
        }
    }
    return -1;
}

void CShineObject::PrintTypedFieldDescriptors(_iobuf* file, ShineTypedFieldDescriptor* fields) {
    if (file && fields) {
        for (ShineTypedFieldDescriptor* p = fields; p->name; ++p) {
            if (!p->count)
                fprintf(file, "%15s  %10s\n", p->name, DataTypeCodeToString(p->type));
            else
                fprintf(file, "%15s  %10s %i\n", p->name, DataTypeCodeToString(p->type), p->count);
        }
    }
}

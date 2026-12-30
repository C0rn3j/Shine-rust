#ifndef SHINE_ENGINE_OBJECT_H
#define SHINE_ENGINE_OBJECT_H

struct _iobuf;
struct ShineClassHierarchyNode;

struct CSObjectParser {
    CSObjectParser();
    virtual ~CSObjectParser();
    char* Parse(char*);
    void Reset();
    int count;
    char className[256];
    struct { char key[256], value[256]; } pairs[128];
};
typedef char CheckObjectParser[sizeof(CSObjectParser) == 0x10108 ? 1 : -1];

struct ShineTypedFieldDescriptor {
    char* name;
    int offset;
    int type;
    unsigned base;
    int count;
};

// The common 23 slots end at PrintHierarchy (+0x58). Object field tables
// have a null name sentinel. Slot names for shared stubs are provisional.
struct CShineObject {
    CShineObject();
    void PrintTypedFieldDescriptors(_iobuf*, ShineTypedFieldDescriptor*);

    virtual void PrintFieldDescriptors(_iobuf*);
    virtual int Slot04();
    virtual void Slot08(int);
    virtual int Slot0c();
    virtual int GetClassSize();
    virtual void ApplyFields(void*);
    virtual void Slot18(int);
    virtual int ReadFields(char*, char*);
    virtual unsigned char Slot20(int);
    virtual void Slot24();
    virtual int Slot28();
    virtual int Slot2c();
    virtual int Slot30();
    virtual void WriteFields(void*);
    virtual int ParseKeyValue(char*, char*);
    virtual void ReadTypedFieldFromString(void*, ShineTypedFieldDescriptor*, char*);
    virtual int FindCaseInsensitiveEntry(char*, char*, ShineTypedFieldDescriptor*, void*);
    virtual void WriteNonDefaultFields(_iobuf*, void*, ShineTypedFieldDescriptor*);
    virtual void* GetFieldBase(ShineTypedFieldDescriptor*, void*);
    virtual void WriteFieldTable(_iobuf*, ShineTypedFieldDescriptor*, void*);
    virtual ~CShineObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
};

typedef char CheckShineObject[sizeof(CShineObject) == 4 ? 1 : -1];
typedef char CheckFieldDescriptor[sizeof(ShineTypedFieldDescriptor) == 20 ? 1 : -1];

#endif

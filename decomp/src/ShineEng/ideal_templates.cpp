#include "ideal_classes.h"
#include "path_host.h"

extern "C" {
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
__declspec(dllimport) int __cdecl _mkdir(const char*);
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);
__declspec(dllimport) int __cdecl fflush(_iobuf*);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
}

// Each type gets a separate allocation and exception cleanup state.
#define DUMP_TEMPLATE(Type, Name) \
    g_pRealShineApp->BuildPath(Name ".params", folder, path); \
    file = fopen(path, "w"); \
    if (file) { \
        fprintf(file, "list of possible parameters for " Name "\n"); \
        CIdealObject* object = new Type; \
        if (object) { \
            object->PrintFieldDescriptors(file); \
            delete object; \
        } \
        fflush(file); \
        fclose(file); \
    }

void __cdecl DumpIdealObjectTemplatesToDir(char* directory) {
    if (!directory) return;
    char folder[256], path[256];
    strcpy(folder, directory);
    strcat(folder, "/IO_params");
    if (_mkdir(folder)) return;
    _iobuf* file;
    DUMP_TEMPLATE(CIdealCircumstance, "CIdeal_Circumstance_Object")
    DUMP_TEMPLATE(CIdealInstructionObject, "CIdeal_Instruction_Object")
    DUMP_TEMPLATE(CIdealObjective, "CIdeal_Objective_Object")
    DUMP_TEMPLATE(CIdealProcedure, "CIdeal_Procedure_Object")
    DUMP_TEMPLATE(CIdealRule, "CIdeal_Rule_Object")
    DUMP_TEMPLATE(CIdealSentence, "CIdeal_Sentence_Object")
}
#undef DUMP_TEMPLATE

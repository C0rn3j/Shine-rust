#define SHINEMAP_NEED_NEW
#include "../ShineMap/effector.h"

extern "C" {
void* __cdecl ReallocateCompilerMemoryTracked(void* ptr, unsigned int size, const char* tag);
int __cdecl _stricmp(const char*, const char*);
char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(strcpy)
}

// @va sym=_$E4 name=InitStaticMaterialManager v50=0x00443930 v51=0x0044d860..0x0044d87d
// @va sym=_$E2 name=DestroyStaticMaterialManager v50=0x00443950 v51=0x0044d880..0x0044d8a9

struct CMaterialArray {
    CMaterial** data;
    int count;
    int capacity;

    CMaterialArray() {
        data = 0;
        count = 0;
        capacity = 0;
    }
    ~CMaterialArray() {
        if (data) {
            FreeCompilerMemory(data);
            data = 0;
        }
        capacity = 0;
        count = 0;
    }
    void Grow(int add) {
        count += add;
        if (count > capacity) {
            capacity = count + (count >> 2) + 32;
            data = (CMaterial**)ReallocateCompilerMemoryTracked(data, capacity * sizeof(CMaterial*), "TArray");
        }
    }
};

static CMaterialArray g_materials;

// @va name=FindOrCreateMaterial v50=0x00443980 v51=0x0044d8b0
extern "C" CMaterial* __cdecl FindOrCreateMaterial(char* name, int readOnly) {
    if (!name || !*name)
        AbortCompilerFormatted("CMaterial::mfForName: NULL name\n");
    int i;
    CMaterial* mat;
    for (i = 0; i < g_materials.count; ++i) {
        mat = g_materials.data[i];
        if (!_stricmp(mat->aName, name)) return mat;
    }
    if (i == g_materials.count) {
        if (readOnly) return g_materials.data[0];
        mat = new CMaterial;
    }
    if (!mat) return 0;
    g_materials.Grow(1);
    strcpy(mat->aName, name);
    g_materials.data[i] = mat;
    mat->nIndex = i;
    return mat;
}

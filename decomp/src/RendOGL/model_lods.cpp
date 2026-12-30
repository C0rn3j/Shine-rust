#include "ogl_resfile.h"
#include "ogl_smd.h"
#include "ogl_smm.h"

extern OGLTArray<OGLModelBase*> g_modelRegistry;
void __cdecl CopyPathBeforeExtensionLikeDot(const char*, char*);
extern "C" {
OGLResourceFileHandle* g_pModel_resource;
extern char *g_szModels_resource_path, *g_szTextures_resource_path;
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(strcpy)
}

// Keep both loops in the switch's exception scope. A registry hit bypasses
// the release of the resource opened for that level in the original.
#define CREATE_MOTION_LOD(lod) lod = new OGLSmdModel
#define REUSE_MESH_LOD(lod)
#define LOAD_RELATED_LODS(T, pattern, create, error) \
    char file[1024], path_base[1024], name_base[1024]; \
    CopyPathBeforeExtensionLikeDot(path, path_base); \
    CopyPathBeforeExtensionLikeDot(name, name_base); \
    for (int level = 1; level < 16; ++level) { \
        sprintf(file, pattern, path_base, level); \
        OGLResourceFileHandle* resource = new OGLResourceFileHandle(file); \
        if (!resource->OpenResourceFile(1)) { \
            delete resource; \
            break; \
        } \
        g_pModel_resource = resource; \
        sprintf(file, pattern, name_base, level); \
        for (int i = 0; i < g_modelRegistry.Count(); ++i) { \
            found = g_modelRegistry[i]; \
            if (!_stricmp(found->name, file)) break; \
        } \
        T* lod; \
        if (i != g_modelRegistry.Count()) { \
            lod = (T*)found; \
        } else { \
            create(lod); \
            strcpy(lod->name, file); \
            int index = g_modelRegistry.AddOne(); \
            g_modelRegistry[index] = lod; \
            lod->registry_index = index; \
            lod->needs_load = 0; \
            lod->LoadModel(); \
            delete resource; \
        } \
        if (lod->loaded) { \
            previous->next_lod = lod; \
            previous = lod; \
        } else { \
            g_pEngine_import->methods->log(g_pEngine_import, 3, error, level, name); \
            break; \
        } \
    }

OGLModelBase* OGLModelBase::LoadModelAndRelatedLods(int required) {
    OGLModelBase* found;
    try {
        if (!needs_load) return this;
        needs_load = 0;
        char path[1024];
        OGLResourceFileHandle* resource;
        switch (model_type) {
        case 5:
            g_pEngine_filesystem->ResolvePath(name, g_szModels_resource_path, path);
            resource = new OGLResourceFileHandle(path);
            if (!resource->OpenResourceFile(1)) {
                if (required) g_pEngine_import->methods->fatal(g_pEngine_import,
                    "CModel::mfLoadModel: <%s> not found", path);
                delete resource;
                g_pEngine_import->methods->log(g_pEngine_import, 3, "Can't load BSP model '%s'\n", path);
                return this;
            }
            g_pModel_resource = resource;
            LoadModel();
            g_ppMemory_allocator->Slot10();
            CloseResourceFileCacheEntry(&resource->cache_index);
            delete resource;
            break;
        case 4: {
            g_pEngine_filesystem->ResolvePath(name, g_szTextures_resource_path, path);
            resource = new OGLResourceFileHandle(path);
            if (!resource->OpenResourceFile(1)) {
                if (required) g_pEngine_import->methods->fatal(g_pEngine_import,
                    "CModel::mfLoadModel: <%s> not found", path);
                delete resource;
                g_pEngine_import->methods->log(g_pEngine_import, 3, "Can't load Motion model '%s'\n", path);
                return 0;
            }
            g_pModel_resource = resource;
            OGLSmdModel* previous = (OGLSmdModel*)this;
            LoadModel();
            delete resource;
            LOAD_RELATED_LODS(OGLSmdModel, "%s_%d.smd", CREATE_MOTION_LOD,
                "Can't load LOD level %d for Motion model '%s' (skipping)\n")
            break;
        }
        case 3: {
            g_pEngine_filesystem->ResolvePath(name, g_szTextures_resource_path, path);
            resource = new OGLResourceFileHandle(path);
            if (!resource->OpenResourceFile(1)) {
                if (required) g_pEngine_import->methods->fatal(g_pEngine_import,
                    "CModel::mfLoadModel: <%s> not found", path);
                delete resource;
                g_pEngine_import->methods->log(g_pEngine_import, 3, "Can't load Mesh model '%s'\n", path);
                return 0;
            }
            g_pModel_resource = resource;
            OGLSmmModel* previous = (OGLSmmModel*)this;
            LoadModel();
            delete resource;
            // 0x2000f725 uses EBX without constructing a mesh on a miss.
            LOAD_RELATED_LODS(OGLSmmModel, "%s_%d.smm", REUSE_MESH_LOD,
                "Can't load LOD level %d for Mesh model '%s' (skipping)\n")
            break;
        }
        case 6:
            loaded = 1;
            break;
        default:
            loaded = 1;
            break;
        }
    } OGL_CATCH("CModel::mfLoadModel")
    return this;
}
#undef LOAD_RELATED_LODS
#undef REUSE_MESH_LOD
#undef CREATE_MOTION_LOD

#include "ogl_animation.h"

void CopyPathBeforeExtensionLikeDot(const char*, char*);
void AppendExtensionIfMissing(char*, const char*);
extern "C" {
struct _iobuf;
long __cdecl GetFileLengthPreservePosition(_iobuf*);
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
__declspec(dllimport) uint __cdecl fread(void*, uint, uint, _iobuf*);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(strcpy)
}

OGLSmdAnimationResource* OGLSmdModel::FindOrCreateAnimationResource(char* path) {
    OGLTArray<OGLSmdAnimationResource*>& registry = OGLSmdAnimationResource::registry;
    for (int i = 0; i < registry.Count(); ++i) {
        OGLSmdAnimationResource* item = registry[i];
        if (item && !_stricmp(item->name, path)) return item;
    }
    registry.Grow(1);
    OGLSmdAnimationResource* item = new OGLSmdAnimationResource;
    registry[i] = item;
    item->registry_index = i;
    strcpy(item->name, path);
    return item;
}

void OGLSmdModel::LoadTemporarySmdAnimationResource(char* path) {
    OGLSmdAnimationResource* item = new OGLSmdAnimationResource;
    item->owner = this;
    AppendExtensionIfMissing(path, ".sma");
    _iobuf* file = fopen(path, "rb");
    if (!file) {
        CopyPathBeforeExtensionLikeDot(path, path);
        AppendExtensionIfMissing(path, ".sms");
        file = fopen(path, "r");
        if (!file) return;
        int size = GetFileLengthPreservePosition(file);
        char* text = size + 1 == 0 ? 0 : (char*)g_ppMemory_allocator->allocate(size + 1, "malloc");
        fread(text, 1, size, file);
        item->ParseSmdAnimationText(text);
        if (text) g_ppMemory_allocator->free_allocation(text);
        fclose(file);
        delete item;
    } else {
        fclose(file);
        item->LoadSmaAnimationSections(path);
        delete item;
    }
}

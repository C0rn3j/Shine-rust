#include "ogl_animation.h"
#include "ogl_script.h"

void CopyPathBeforeExtensionLikeDot(const char*, char*);
void AppendExtensionIfMissing(char*, const char*);
extern "C" {
extern char* g_szTextures_resource_path;
const char* __cdecl FindLastForwardSlashBasename(const char*);
struct _iobuf;
long __cdecl GetFileLengthPreservePosition(_iobuf*);
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
__declspec(dllimport) uint __cdecl fread(void*, uint, uint, _iobuf*);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, uint);
__declspec(dllimport) void* __cdecl memmove(void*, const void*, uint);
char* __cdecl strcat(char*, const char*);
char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(strcat, strcpy)
OGLScriptKeyword DAT_2009ea38[] = {{1, "FileAnim"}, {2, "FileAlias"}, {0, 0}};
}

static __forceinline void ScriptRelativePath(char* dst, char* script, char* file) {
    int prefix = FindLastForwardSlashBasename(script) - script;
    strncpy(dst, script, prefix);
    dst[prefix] = 0;
    strcat(dst, file);
}

void OGLSmdModel::LoadSmdAnimationScript() {
    try {
        char script[256];
        animation = 0;
        g_pEngine_filesystem->ResolvePath(name, g_szTextures_resource_path, script);
        CopyPathBeforeExtensionLikeDot(script, script);
        AppendExtensionIfMissing(script, ".txt");
        _iobuf* file = fopen(script, "rb");
        if (!file) return;
        int size = GetFileLengthPreservePosition(file);
        char* cursor = new char[size + 1];
        if (!cursor) {
            g_pEngine_import->methods->log(g_pEngine_import, 3,
                "Can't allocate buffer for animation script file '%s'\n", script);
            fclose(file);
            return;
        }
        if (fread(cursor, 1, size, file) != size) {
            g_pEngine_import->methods->log(g_pEngine_import, 3,
                "Can't load animation script file '%s'\n", script);
            delete[] cursor;
            fclose(file);
            return;
        }
        cursor[size] = 0;
        fclose(file);
        char* buffer = cursor;
        try {
            char path[256], *token, *value;
            OGLSmdAnimationResource* item = 0;
            int id;
            while ((id = ParseScriptNamedToken(&cursor, DAT_2009ea38, &token, &value)) >= 0) {
                switch (id) {
                case 1:
                    ScriptRelativePath(path, script, value);
                    item = FindOrCreateAnimationResource(path);
                    if (!item) continue;
                    animation = item;
                    if (item->loaded) break;
                    item->owner = this;
                    item->scale = scale;
                    strcpy(item->name, path);
                    AppendExtensionIfMissing(path, ".sma");
                    file = fopen(path, "r");
                    if (!file) {
                        CopyPathBeforeExtensionLikeDot(path, path);
                        AppendExtensionIfMissing(path, ".sms");
                        file = fopen(path, "rb");
                        if (file) {
                            int len = GetFileLengthPreservePosition(file);
                            char* text = len + 1 == 0 ? 0 : (char*)g_ppMemory_allocator->allocate(len + 1, "malloc");
                            fread(text, 1, len, file);
                            item->ParseSmdAnimationText(text);
                            item->loaded = 1;
                            if (text) g_ppMemory_allocator->free_allocation(text);
                            fclose(file);
                        } else {
                            OGLTArray<OGLSmdAnimationResource*>& list = OGLSmdAnimationResource::registry;
                            list[item->registry_index] = 0;
                            int i = item->registry_index;
                            memmove(list.data + i, list.data + i + 1, (list.count - (i + 1)) * sizeof(item));
                            --list.count;
                            delete item;
                            animation = 0;
                        }
                    } else {
                        fclose(file);
                        item->LoadSmaAnimationSections(path);
                    }
                    break;
                case 2:
                    ScriptRelativePath(path, script, value);
                    LoadTemporarySmdAnimationResource(path);
                    break;
                }
                // The original retains item even after the failed-open deletion.
                if (item) item->loaded = 1;
            }
        } OGL_CATCH("CRModelMotion::mfCompileScript")
        delete[] buffer;
    } OGL_CATCH("CRModelMotion::mfLoadScript")
}

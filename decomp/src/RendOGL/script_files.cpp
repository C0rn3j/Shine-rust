#include "ogl_effector.h"
#include "ogl_word_map.h"
#include "ogl_texture.h"
#include "ogl_find.h"

extern "C" {
extern OGLRenderer* g_pRenderer;
extern uchar DAT_2021469c;
struct _iobuf;
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
__declspec(dllimport) int __cdecl fseek(_iobuf*, long, int);
__declspec(dllimport) long __cdecl ftell(_iobuf*);
__declspec(dllimport) uint __cdecl fread(void*, uint, uint, _iobuf*);
void __cdecl CopyPathWithForwardSlashes(char*, const char*);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
uint __cdecl strlen(const char*);
void* __cdecl memcpy(void*, const void*, uint);
#pragma intrinsic(strcpy, strcat, strlen, memcpy)
}

// Virtual view of OGLRuntimeImports. The variadic member call affects
// VC6's cleanup of the preceding fclose argument.
struct OGLScriptDiagnostics {
    virtual void slot00() = 0;
    virtual void slot04() = 0;
    virtual void slot08() = 0;
    virtual void slot0c() = 0;
    virtual void slot10() = 0;
    virtual void slot14() = 0;
    virtual void slot18() = 0;
    virtual void slot1c() = 0;
    virtual void slot20() = 0;
    virtual void slot24() = 0;
    virtual void slot28() = 0;
    virtual void slot2c() = 0;
    virtual void slot30() = 0;
    virtual void slot34() = 0;
    virtual void __cdecl Print(const char*, ...) = 0;
    virtual void __cdecl Log(int, const char*, ...) = 0;
    virtual void __cdecl Fatal(const char*, ...) = 0;
};

int OGLEffectorManager::EffectorScanAndReadScriptFiles(char* directory, int index) {
    char path[128], pattern[128];
    OGLFindData file;
    char subdir[128], relative[256], root[256];
    if (index == 256) return 256;
    strcpy(pattern, directory);
    strcat(pattern, "*.*");
    CopyPathWithBackslashes(pattern, pattern);
    long handle = _findfirst(pattern, &file);
    if (handle == -1) return index;
    do {
        if (file.name[0] == '.') continue;
        if (file.attributes & 0x10) {
            sprintf(subdir, "%s%s/", directory, file.name);
            index = EffectorScanAndReadScriptFiles(subdir, index);
            continue;
        }
        strcpy(path, directory);
        strcat(path, file.name);
        int suffix = strlen(path) - 4;
        if (suffix <= 0 || _stricmp(path + suffix, ".ses")) continue;
        _iobuf* fp = fopen(path, "rb");
        if (!fp) continue;
        fseek(fp, 0, 2);
        int length = ftell(fp);
        if (!length) {
            fclose(fp);
            continue;
        }
        char* text = (char*)AllocateTextureBytes(length + 1);
        if (!text) {
            fclose(fp);
            ((OGLScriptDiagnostics*)g_pEngine_import)->Fatal(
                "Can't allocate %d bytes for effector file '%s'\n", length + 1, path);
        }
        scripts[g_nEffector_script_bank][index] = text;
        text[length] = 0;
        fseek(fp, 0, 0);
        fread(text, 1, length, fp);
        fclose(fp);
        g_pEngine_filesystem->ResolvePath((char*)&DAT_2021469c,
                                         g_szCommon_effectors_path[g_nEffector_script_bank], root);
        strcpy(relative, path + strlen(root));
        char* name = (char*)AllocateTextureBytes(strlen(relative) + 1);
        strcpy(name, relative);
        names[g_nEffector_script_bank][index] = name;
        if (++index == 256) return 256;
    } while (_findnext(handle, &file) != -1);
    _findclose(handle);
    return index;
}

void OGLEffectorManager::EffectorsLoadScriptDirectory(int bank) {
    char path[128];
    file_count[bank] = 0;
    g_nEffector_script_bank = bank;
    g_pEngine_filesystem->ResolvePath((char*)&DAT_2021469c, g_szCommon_effectors_path[bank], path);
    CopyPathWithForwardSlashes(path, path);
    if (bank) {
        // The original overwrites the last character when the slash is missing.
        int length = strlen(path);
        if (path[length - 1] != '/') path[length - 1] = '/';
        if (g_pRenderer->GetFactoryInitializedValue() == 4) strcat(path, "OpenGL/");
        else if (g_pRenderer->GetFactoryInitializedValue() == 3) strcat(path, "Direct3D/");
        if (g_pRenderer->feature_flags & 0x10000) strcat(path, "GF2/");
        else if (g_pRenderer->feature_flags & 0x20000) strcat(path, "GF3/");
        else return;
        g_pEngine_import->methods->log(g_pEngine_import, 4,
            "\n  Load all hardware effectors (scanning directory '%s')...\n", path);
    } else {
        g_pEngine_import->methods->log(g_pEngine_import, 4,
            "\n  Load all common effectors (scanning directory '%s')...\n", path);
    }
    int n = EffectorScanAndReadScriptFiles(path, 0);
    if (!n) {
        g_pEngine_import->methods->log(g_pEngine_import, 4,
            "Effectors couldn't be found (assume defaults)\n\n");
        file_count[bank] = 0;
        return;
    }
    if (n == 256) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "MAX_EF_FILES were hit (skipping)\n");
        file_count[bank] = 256;
    }
    g_pEngine_import->methods->log(g_pEngine_import, 4, "  %d Effector files found.\n\n", n);
    file_count[bank] = n;
    script_hash[bank] = new OGLWordHashMap;
    for (int i = 0; i < file_count[bank]; ++i) {
        int bytes = strlen(scripts[bank][i]) + 1;
        char* backup = new char[bytes];
        memcpy(backup, scripts[bank][i], bytes);
        EffectorIndexScriptDeclarations(scripts[bank][i], i);
        memcpy(scripts[bank][i], backup, bytes);
        delete[] backup;
    }
}

#include "ogl_effector.h"
#include "ogl_find.h"
#include "ogl_image.h"
#include "ogl_shader_eval.h"
#include "ogl_texture.h"

extern "C" {
extern OGLRenderer* g_pRenderer;
extern char *g_szTextures_resource_path, *g_szAlt_textures_resource_path, *g_szSystem_resource_path;
OGLImage* __cdecl LoadImageFromFilePath(const char*);
OGLTextureInfo* __cdecl CreateTextureFromImageObject(OGLImage*, char*, const char*, uint, int, int);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) void __cdecl _splitpath(const char*, char*, char*, char*, char*);
__declspec(dllimport) char* __cdecl strtok(char*, const char*);
__declspec(dllimport) char* __cdecl strchr(const char*, int);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, uint);
__declspec(dllimport) int __cdecl isdigit(int);
__declspec(dllimport) long __cdecl strtol(const char*, char**, int);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
#pragma intrinsic(strcpy, strcat)
}

int OGLEffectorManager::LoadNumberedTextureSequence(OGLEffector*, OGLEffectorLayer* layer,
                                                   char* pattern) {
    try {
        OGLTextureInfo* last = 0;
        if (!strchr(pattern, '#')) return 0;
        int width = 0, first = -1, pos = -1;
        int i;
        for (i = 0; pattern[i]; ++i) {
            if (pattern[i] == '#') {
                ++width;
                if (first == -1) first = i;
            } else if (first >= 0 && pos < 0) pos = i;
        }
        if (!width) return 0;
        char number[64], format[64], prefix[64], suffix[64], path[64];
        strncpy(prefix, pattern, first);
        prefix[first] = 0;
        for (i = 0; isdigit(pattern[pos]); ++i) number[i] = pattern[pos++];
        number[i] = 0;
        int start = strtol(number, 0, 10);
        ++pos;
        for (i = 0; isdigit(pattern[pos]); ++i) number[i] = pattern[pos++];
        number[i] = 0;
        int end = strtol(number, 0, 10);
        strcpy(suffix, pattern + pos);
        char precision[2];
        precision[0] = (char)('0' + width);
        precision[1] = 0;
        strcpy(format, "%s%.");
        strcat(format, precision);
        strcat(format, "d%s");
        int count = 0;
        for (i = 0; i < end - start + 1; ++i) {
            sprintf(path, format, prefix, start + i, suffix);
            OGLTextureInfo* frame = g_pRenderer->LoadTextureArchiveOrImageVirtual(
                path, 0, layer->state_flags, 0);
            if (!frame) break;
            if (!last) layer->texture_layers[0]->animation->first_texture = frame;
            else last->next_frame = frame;
            last = frame;
            ++count;
        }
        // The original also writes through last when the first load failed.
        last->next_frame = 0;
        return count;
    } OGL_CATCH("CEffector::mfReadTexSequence")
}

int OGLEffectorManager::LoadWildcardTextureSequence(OGLEffector* owner, OGLTextureLayer*, OGLTextureInfo** head,
                                                   char* pattern) {
    try {
        int count = 0;
        OGLTextureInfo* last = 0;
        int literal = 0;
        OGLFindData file;
        char ext[64], source[1024], directory[1024], path[1024], normalized[1024];
        char prefix[1024], drive[1024], filename[1024];
        char* token = strtok(pattern, "%");
        if (token) {
            char* root = 0;
            // These names select factory slots +0x10 and +0x14, respectively.
            if (!_stricmp(token, "ModelsPath")) root = g_szTextures_resource_path;
            else if (!_stricmp(token, "TexturesPath")) root = g_szAlt_textures_resource_path;
            else if (!_stricmp(token, "SystemPath")) root = g_szSystem_resource_path;
            if (root) g_pEngine_filesystem->ResolvePath(owner->name, root, source);
            else strcpy(source, token);
        } else {
            strcpy(source, pattern);
            literal = 1;
        }
        CopyPathWithBackslashes(normalized, source);
        _splitpath(normalized, drive, directory, filename, ext);
        strcpy(prefix, directory);
        if (!literal) strcat(directory, "*.*");
        long handle = _findfirst(directory, &file);
        if (handle == -1) return 0;
        do {
            if ((file.attributes & 0x10) || file.name[0] == '.') continue;
            strcpy(path, drive);
            strcat(path, prefix);
            strcat(path, file.name);
            OGLImage* image = LoadImageFromFilePath(path);
            if (!image) continue;
            if (!g_nImage_load_failed_flag && image->format) {
                OGLTextureInfo* frame = CreateTextureFromImageObject(image, file.name, "AllImages", 3, 0, 0);
                if (!frame) continue;
                if (!last) {
                    last = frame;
                    *head = frame;
                } else {
                    last->next_frame = frame;
                    last = frame;
                }
                ++count;
            } else delete image;
        } while (_findnext(handle, &file) != -1);
        // No _findclose or explicit tail store in this path.
        return count;
    } OGL_CATCH("CEffector::mfReadAllImgFiles")
}

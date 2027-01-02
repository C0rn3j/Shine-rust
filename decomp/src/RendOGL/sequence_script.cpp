#include "ogl_effector.h"
#include "ogl_script.h"
#include "ogl_texture.h"
#include "ogl_shader_eval.h"
#include "ogl_byte_cleanup.h"

extern "C" {
extern OGLRenderer* g_pRenderer;
float __cdecl ParseScriptFloat(const char*);
int __cdecl ParseScriptInteger(const char*);
__declspec(dllimport) int __cdecl rand();
__declspec(dllimport) char* __cdecl strchr(const char*, int);
__declspec(dllimport) char* __cdecl strstr(const char*, const char*);
void* __cdecl memcpy(void*, const void*, uint);
void* __cdecl memset(void*, int, uint);
char* __cdecl strcpy(char*, const char*);
uint __cdecl strlen(const char*);
#pragma intrinsic(strcpy, strlen, memcpy, memset)
OGLScriptKeyword DAT_200a0f48[] = {
    {1, "Maps"}, {2, "Time"}, {3, "Random"}, {4, "Loop"}, {0, 0}
};
}

inline OGLMapName::OGLMapName() {}

inline OGLMapName& OGLMapName::operator=(const char* text) {
    if ((char*)&(*this)(0) != text) {
        count = capacity = *text ? strlen(text) + 1 : 0;
        data = (uchar*)ReallocateMemory(data, count, "TArray");
        if (count) memcpy(&(*this)(0), text, count);
    }
    return *this;
}

int OGLEffectorManager::ParseEffectorTextureSequence(
    OGLEffector* effect, OGLEffectorLayer* layer, char* text) {
    try {
        // The map buffer starts at EBP-0x134, immediately below the catch parameter.
        char maps[256], *name, *value;
        float time = 0;
        int random = 0, loop = 0, token;
        while ((token = ParseScriptNamedToken(&text, DAT_200a0f48, &name, &value)) > 0) {
            char* arg = 0;
            if (name) arg = name;
            else if (value) arg = value;
#define REQUIRE_SEQUENCE_ARG(key) \
            if (!arg || !*arg) { \
                g_pEngine_import->methods->log(g_pEngine_import, 3, \
                    "missing " key " Sequence argument for layer %d in Effector '%s'\n", \
                    layer - effect->layers.data, effect->name); \
                return 0; \
            }
            switch (token) {
            case 1:
                REQUIRE_SEQUENCE_ARG("Maps")
                strcpy(maps, arg);
                break;
            case 2:
                REQUIRE_SEQUENCE_ARG("Time")
                time = ParseScriptFloat(arg);
                break;
            case 4: loop = 1; break;
            case 3:
                REQUIRE_SEQUENCE_ARG("Random")
                random = ParseScriptInteger(arg);
                break;
            }
#undef REQUIRE_SEQUENCE_ARG
        }
        if (!maps[0]) return 0;
        OGLEffectorTextureSequence* seq = new OGLEffectorTextureSequence;
        memset(seq, 0, sizeof(*seq));
        layer->texture_layers[0]->animation = seq;
        seq->map_name = maps;
        int count;
        if (strstr(maps, "*.*"))
            count = LoadWildcardTextureSequence(effect, layer->texture_layers[0],
                                                &seq->first_texture, maps);
        else if (strchr(maps, '#'))
            count = LoadNumberedTextureSequence(effect, layer, maps);
        else {
            layer->texture_layers[0]->current_texture =
                g_pRenderer->LoadTextureArchiveOrImageVirtual(maps, 0, layer->state_flags, 0);
            // 0x2003cd32 reloads the layer address as the single-map count.
            count = (int)layer;
        }
        if (!layer->texture_layers[0]->current_texture &&
            !layer->texture_layers[0]->animation->first_texture) {
            delete seq;
            layer->texture_layers[0]->animation = 0;
            return 0;
        }
        seq->frame_count = count;
        if (seq->first_texture) {
            int skip;
            if (random >= 0) skip = -random;
            else {
                if (count >= -random) count = -random;
                skip = rand() % count;
            }
            OGLTextureInfo* frame = seq->first_texture;
            for (; skip; --skip) {
                frame = frame->next_frame;
                if (!frame) {
                    frame = seq->first_texture;
                    break;
                }
            }
            layer->texture_layers[0]->current_texture = frame;
            if (loop) {
                seq->loop_enabled = loop;
                frame = seq->first_texture;
                while (frame->next_frame) frame = frame->next_frame;
                frame->next_frame = seq->first_texture;
            }
        }
        seq->random_start = random;
        seq->frame_time = time;
        return 1;
    } OGL_CATCH("CEffector::mfCompileSequence")
}

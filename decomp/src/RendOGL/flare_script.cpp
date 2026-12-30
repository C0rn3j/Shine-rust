#include "ogl_effector.h"
#include "ogl_script.h"
#include "ogl_shader_eval.h"
#include "ogl_renderer.h"

extern "C" {
extern OGLRenderer* g_pRenderer;
extern int g_nScript_color_bgr_swap;
char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(strcpy)
float __cdecl ParseScriptFloat(const char*);
void __cdecl ParseNamedOrNumericColor(const char*, float*);
OGLScriptKeyword DAT_200a1208[] = {
    {1, "Name"}, {2, "Location"}, {3, "Scale"}, {4, "Color"}, {0, 0}
};
OGLScriptKeyword DAT_200a1230[] = {{1, "Flare"}, {0, 0}};
}

#define REQUIRE_FLARE_VALUE(label) \
    if (!arg || !*arg) { \
        g_pEngine_import->methods->log(g_pEngine_import, 3, \
            "Missing " label " in system Effector '%s'\n", effect->name); \
        return 0; \
    }

int OGLEffectorManager::ParseSystemFlareEntry(OGLEffector* effect, OGLSystemFlareEntry* entry,
                                               char* text) {
    char *name, *value;
    try {
        char texture[64];
        int token;
        while ((token = ParseScriptNamedToken(&text, DAT_200a1208, &name, &value)) > 0) {
            char* arg = 0;
            if (name) arg = name;
            else if (value) arg = value;
            switch (token) {
            case 1:
                REQUIRE_FLARE_VALUE("flare name")
                strcpy(texture, arg);
                break;
            case 2:
                REQUIRE_FLARE_VALUE("Location arg")
                entry->location = ParseScriptFloat(arg);
                break;
            case 3:
                REQUIRE_FLARE_VALUE("Scale arg")
                entry->scale = ParseScriptFloat(arg);
                break;
            case 4: {
                REQUIRE_FLARE_VALUE("Color arg")
                float* rgb = entry->color;
                ParseNamedOrNumericColor(arg, rgb);
                if (g_nScript_color_bgr_swap) {
                    float red = rgb[0];
                    entry->color[0] = rgb[2];
                    rgb[2] = red;
                }
                break;
            }
            }
        }
        entry->texture = g_pRenderer->LoadTextureArchiveOrImageVirtual(texture, 3, 0, 0);
        return 1;
    } OGL_CATCH("CEffector::mfCompileFlare")
}
#undef REQUIRE_FLARE_VALUE

int OGLEffectorManager::ParseAndRegisterSystemFlare(OGLEffector* effect, char* name, char* text) {
    OGLSystemFlareEntry entries[64];
    try {
        int count = 0;
        OGLSystemFlare* flare = new OGLSystemFlare;
        strcpy(flare->name, name);
        OGLSystemFlare::list.Append(flare);
        char *key, *value;
        int token;
        while ((token = ParseScriptNamedToken(&text, DAT_200a1230, &key, &value)) > 0) {
            switch (token) {
            case 1:
                if (ParseSystemFlareEntry(effect, &entries[count], value) && ++count >= 64) {
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "Too many flares in system Effector '%s'\n", effect->name);
                    goto done;
                }
                break;
            }
        }
    done:
        if (count > 0) {
            flare->entries = new OGLSystemFlareEntry[count];
            for (int i = 0; i < count; ++i) flare->entries[i] = entries[i];
            flare->count = count;
            effect->flags |= 0x2000;
            return 1;
        }
        return 0;
    } OGL_CATCH("CEffector::mfCompileSunFlares")
}

#include "ogl_action_init.h"
#include "ogl_script.h"

extern "C" {
extern OGLScriptKeyword DAT_2009f090[], DAT_2009f038[];
float __cdecl ParseScriptFloat(const char*);
}

static inline void ParseActionBody(OGLSmdAnimationResource* resource, OGLSmdAction* action,
                                   char* body) {
    char *name, *params;
    int sub;
    while ((sub = ParseScriptNamedToken(&body, DAT_2009f038, &name, &params)) > 0) {
        switch (sub) {
        case 1: resource->ParseSmdActionParameters(action, params); break;
        case 2: resource->ParseSmdActionBoneTrack(action, name, params); break;
        }
    }
}

int OGLSmdAnimationResource::ParseSmdAnimationText(char* text) {
    int started = 0;
    try {
        char *key, *value;
        int token;
        while ((token = ParseScriptNamedToken(&text, DAT_2009f090, &key, &value)) >= 0) {
            if (!started && token != 1) continue;
            switch (token) {
            case 1: started = 1; break;
            case 2: return 1;
            case 5: ParseSmdBoneAliases(value); break;
            case 4: {
                float version = ParseScriptFloat(value);
                if (version != 1.0) {
                    g_pEngine_import->methods->log(g_pEngine_import, 5,
                        "Anim Script version (%f) must be %f\n", version, 1.0);
                    return 0;
                }
                break;
            }
            case 3: {
                OGLSmdAction* action = new OGLSmdAction(key);
                int index = actions.count;
                action->index = index;
                actions.Append(action);
                ParseActionBody(this, action, value);
                break;
            }
            }
        }
        return 1;
    } OGL_CATCH("CMAnimation::mfCompileScript")
}

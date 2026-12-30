#include "ogl_array.h"

struct OGLLightMaterial {
    static OGLTArray<OGLLightMaterial*> materials;
};

OGLTArray<OGLLightMaterial*> OGLLightMaterial::materials;

#ifndef SHINE_DECOMP_OGL_MATERIAL_H
#define SHINE_DECOMP_OGL_MATERIAL_H

#include "ogl_array.h"
#include "ogl_color.h"

struct OGLLightMaterialColors {
    OGLColorRGBA ambient, diffuse, specular, emission;
    float shininess;
    OGLLightMaterialColors()
        : ambient(0.2f, 0.2f, 0.2f), diffuse(0.8f, 0.8f, 0.8f),
          specular(0, 0, 0), emission(0, 0, 0), shininess(0) {}
};

struct OGLLightMaterial {
    int index;
    char name[64];
    int side_mode;
    OGLLightMaterialColors front, back;
    static OGLTArray<OGLLightMaterial> materials;
};
typedef char CheckMaterialSize[sizeof(OGLLightMaterial) == 0xd0 ? 1 : -1];

#endif

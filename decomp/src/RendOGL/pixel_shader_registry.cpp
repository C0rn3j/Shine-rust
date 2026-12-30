#include "ogl_array.h"

struct OGLPixelShader {
    static OGLTArray<OGLPixelShader*> registry;
};

OGLTArray<OGLPixelShader*> OGLPixelShader::registry;

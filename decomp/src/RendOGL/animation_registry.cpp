#include "ogl_array.h"

struct OGLSmdAnimationResource {
    static OGLTArray<OGLSmdAnimationResource*> registry;
};

OGLTArray<OGLSmdAnimationResource*> OGLSmdAnimationResource::registry;

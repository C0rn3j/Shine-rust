#include "ogl_array.h"

struct OGLSystemFlare {
    static OGLTArray<OGLSystemFlare*> list;
};

OGLTArray<OGLSystemFlare*> OGLSystemFlare::list;

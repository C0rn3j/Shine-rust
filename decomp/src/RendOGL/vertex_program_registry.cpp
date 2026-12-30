#include "ogl_array.h"

struct OGLVertexProgram {
    static OGLTArray<OGLVertexProgram*> registry;
};

OGLTArray<OGLVertexProgram*> OGLVertexProgram::registry;

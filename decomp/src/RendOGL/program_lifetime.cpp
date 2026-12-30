#include "ogl_programs.h"
#include "ogl_calls.h"

template<class T>
static inline void DeleteArray(T*& data) {
    if (data) {
        delete[] data;
        data = 0;
    }
}

OGLPixelShader::~OGLPixelShader() {
    DeleteArray(texture_script);
    DeleteArray(texture_commands);
    DeleteArray(combiner_script);
    DeleteArray(combiner_commands);
}

OGLVertexProgramBase::~OGLVertexProgramBase() {
    if (program_created) glDeleteProgramsNV(1, &program);
    program_created = 0;
}

OGLVertexProgram::~OGLVertexProgram() {
    DeleteArray(script);
    int i;
    for (i = 0; i < static_params.count; ++i) static_params[i].Clear();
    static_params.Free();
    for (i = 0; i < dynamic_params.count; ++i) dynamic_params[i].Clear();
    dynamic_params.Free();
    matrix_tracks.Free();
}

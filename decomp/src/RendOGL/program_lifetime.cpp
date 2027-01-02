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
    {
        int i = 0;
        if (i < static_params.Count()) {
            // VC6 keeps a separate byte offset and reloads the array base
            // after each parameter's component deletions.
            int offset = 0;
            do {
                OGLProgramParameter* param =
                    (OGLProgramParameter*)((char*)static_params.data + offset);
                param->Clear();
                ++i;
                offset += sizeof(OGLProgramParameter);
            } while (i < static_params.Count());
        }
    }
    static_params.Free();
    for (int i = 0; i < dynamic_params.Count(); ++i) dynamic_params[i].Clear();
    dynamic_params.Free();
    matrix_tracks.Free();
}

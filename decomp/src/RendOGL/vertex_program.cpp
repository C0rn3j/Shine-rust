#include "ogl_calls.h"
#include "ogl_programs.h"

extern "C" {
uint __cdecl strlen(const char*);
#pragma intrinsic(strlen)
float DAT_20552e8c[4];
}

static inline void SetProgramParameter(uint& target, OGLProgramParameter& param) {
    for (int j = 0; j < 4; ++j) {
        if (param.component[j]) DAT_20552e8c[j] = param.component[j]->Value();
        else DAT_20552e8c[j] = 0;
    }
    glProgramParameter4fvNV(target, param.index, DAT_20552e8c);
}

int OGLVertexProgram::CompileAndUploadVertexProgram() {
    if (compiled) return 1;
    compiled = 1;
    if (!program_created) {
        glGenProgramsNV(1, &program);
        program_created = 1;
    }
    glBindProgramNV(target, program);
    UploadNvVertexProgram(strlen(script), script);
    for (int i = 0; i < matrix_tracks.count; ++i) {
        OGLMatrixTrack& track = matrix_tracks[i];
        glTrackMatrixNV(target, track.address, track.matrix, track.transform);
    }
    for (int k = 0; k < static_params.count; ++k)
        SetProgramParameter(target, static_params[k]);
    glBindProgramNV(target, 0);
    return 1;
}

void OGLVertexProgram::UploadNvVertexProgram(int length, char* text) {
    if (!program_created) {
        glGenProgramsNV(1, &program);
        program_created = 1;
    }
    glLoadProgramNV(target, program, length, (uchar*)text);
    int position;
    glGetIntegerv(0x864b, &position);
    if (position != -1) {
        g_pEngine_import->methods->log(g_pEngine_import, 3, "program error:\n");
        int start = position - 10;
        char* p = &text[start];
        for (int i = 0; i < 30; ++i) {
            if (start + i >= length - 1) break;
            int ch = *p;
            ++p;
            g_pEngine_import->methods->log(g_pEngine_import, 3, "%c", ch);
        }
        g_pEngine_import->methods->log(g_pEngine_import, 3, "\n");
    }
}

int OGLVertexProgram::BindOrDisableVertexProgram(int enable) {
    if (!compiled) return 0;
    if (!enable) {
        glDisable(target);
        return 1;
    }
    if (!program_created) {
        glGenProgramsNV(1, &program);
        program_created = 1;
    }
    glBindProgramNV(target, program);
    glEnable(target);
    for (int k = 0; k < dynamic_params.count; ++k)
        SetProgramParameter(target, dynamic_params[k]);
    return 1;
}

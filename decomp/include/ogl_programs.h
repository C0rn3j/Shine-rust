#ifndef SHINE_DECOMP_OGL_PROGRAMS_H
#define SHINE_DECOMP_OGL_PROGRAMS_H

#include "ogl_array.h"

struct OGLEffector;
struct OGLPixelShaderInterface {
    virtual ~OGLPixelShaderInterface() {}
    virtual int ParsePixelShaderScripts(char*, OGLEffector*) { return 0; }
    virtual int CompileAndUploadPixelShader() { return 0; }
    virtual int BindOrDisablePixelShader(int) { return 0; }
    int registry_index;
    char name[64];
    int compiled;
    uint flags;
    OGLPixelShaderInterface() : registry_index(0), compiled(0), flags(0) {}
};

struct OGLPixelShader : OGLPixelShaderInterface {
    static OGLTArray<OGLPixelShader*> registry;
    char* texture_script;
    uchar* texture_commands;
    char* combiner_script;
    uchar* combiner_commands;
    OGLPixelShader() : texture_script(0), texture_commands(0), combiner_script(0), combiner_commands(0) {}
    virtual ~OGLPixelShader();
    virtual int ParsePixelShaderScripts(char*, OGLEffector*);
    virtual int CompileAndUploadPixelShader();
    virtual int BindOrDisablePixelShader(int);
};
typedef char CheckPixelShader[sizeof(OGLPixelShader) == 96 ? 1 : -1];

struct OGLVertexProgramInterface {
    virtual ~OGLVertexProgramInterface() {}
    virtual int ParseVertexProgramScript(char*, OGLEffector*) { return 0; }
    virtual int CompileAndUploadVertexProgram() { return 0; }
    virtual int BindOrDisableVertexProgram(int) { return 0; }
    int registry_index;
    char name[64];
    int compiled;
    OGLVertexProgramInterface() : registry_index(0), compiled(0) {}
};

struct OGLVertexProgramBase : OGLVertexProgramInterface {
    int program_created;
    uint target, program;
    OGLVertexProgramBase() : program_created(0), target(0x8620) {}
    virtual ~OGLVertexProgramBase();
};

struct OGLProgramComponent {
    virtual float Value() = 0;
};
struct OGLProgramParameter {
    uint index;
    OGLProgramComponent* component[4];
    void Clear() {
        for (int i = 0; i < 4; ++i) {
            if (component[i]) {
                delete component[i];
                component[i] = 0;
            }
        }
    }
};
struct OGLMatrixTrack {
    uint address, matrix, transform;
};

struct OGLVertexProgram : OGLVertexProgramBase {
    static OGLTArray<OGLVertexProgram*> registry;
    uint unknown_58;
    char* script;
    OGLTArray<OGLMatrixTrack> matrix_tracks;
    OGLTArray<OGLProgramParameter> static_params, dynamic_params;
    OGLVertexProgram() {
        unknown_58 = 0;
        script = 0;
    }
    virtual ~OGLVertexProgram();
    virtual int ParseVertexProgramScript(char*, OGLEffector*);
    virtual int CompileAndUploadVertexProgram();
    virtual int BindOrDisableVertexProgram(int);
    void UploadNvVertexProgram(int, char*);
    int ParseVertexProgramParameterComponent(int, OGLProgramParameter*, char*, char*, OGLEffector*);
    int ParseVertexProgramParameterVector(char*, OGLEffector*, int);
};
typedef char CheckVertexProgram[sizeof(OGLVertexProgram) == 132 ? 1 : -1];

#endif

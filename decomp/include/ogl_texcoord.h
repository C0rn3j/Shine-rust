#ifndef SHINE_DECOMP_OGL_TEXCOORD_H
#define SHINE_DECOMP_OGL_TEXCOORD_H

#include "ogl_shader_eval.h"

struct OGLTexCoordModifier { int kind; };
struct OGLTexCoordPair : OGLTexCoordModifier { float first, second; };
struct OGLTexCoordWave : OGLTexCoordModifier { OGLEffectorWaveform wave; };
struct OGLTexCoordTransform : OGLTexCoordModifier {
    struct Row { float xyz[3]; };
    Row u, v;
};

#endif

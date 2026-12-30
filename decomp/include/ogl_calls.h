#ifndef SHINE_DECOMP_OGL_CALLS_H
#define SHINE_DECOMP_OGL_CALLS_H

#include "ogl_types.h"

// gl_driver.cpp owns the active slots and switches them to logging wrappers.
extern "C" {
#define OGL_GROUP(group)
#define OGL_PROC(group, name, wrapper) extern void* g_pfnActive_##wrapper;
#include "ogl_driver.inc"
#undef OGL_PROC
#undef OGL_GROUP
}

#define OGL_CALL(name, args) ((void (__stdcall *) args)g_pfnActive_LogGl##name)
#define glActiveTextureARB OGL_CALL(ActiveTextureARB, (uint))
#define glClientActiveTextureARB OGL_CALL(ClientActiveTextureARB, (uint))
#define glBegin OGL_CALL(Begin, (uint))
#define glBindTexture OGL_CALL(BindTexture, (uint, uint))
#define glClear OGL_CALL(Clear, (uint))
#define glClearColor OGL_CALL(ClearColor, (float, float, float, float))
#define glColor4fv OGL_CALL(Color4fv, (const float*))
#define glCombinerInputNV OGL_CALL(CombinerInputNV, (uint, uint, uint, uint, uint, uint))
#define glCombinerOutputNV OGL_CALL(CombinerOutputNV, (uint, uint, uint, uint, uint, uint, uint, uchar, uchar, uchar))
#define glCombinerParameterfvNV OGL_CALL(CombinerParameterfvNV, (uint, const float*))
#define glCombinerParameteriNV OGL_CALL(CombinerParameteriNV, (uint, int))
#define glCombinerStageParameterfvNV OGL_CALL(CombinerStageParameterfvNV, (uint, uint, const float*))
#define glFinalCombinerInputNV OGL_CALL(FinalCombinerInputNV, (uint, uint, uint, uint))
#define glDeleteTextures OGL_CALL(DeleteTextures, (int, const uint*))
#define glDisable OGL_CALL(Disable, (uint))
#define glDisableClientState OGL_CALL(DisableClientState, (uint))
#define glEnable OGL_CALL(Enable, (uint))
#define glEnd OGL_CALL(End, ())
#define glGenTextures OGL_CALL(GenTextures, (int, uint*))
#define glTexEnvf OGL_CALL(TexEnvf, (uint, uint, float))
#define glTexEnvfv OGL_CALL(TexEnvfv, (uint, uint, const float*))
#define glTexEnvi OGL_CALL(TexEnvi, (uint, uint, int))
#define glTexGeni OGL_CALL(TexGeni, (uint, uint, int))
#define glTexImage2D OGL_CALL(TexImage2D, (uint, int, int, int, int, int, uint, uint, const void*))
#define glTexSubImage2D OGL_CALL(TexSubImage2D, (uint, int, int, int, int, int, uint, uint, const void*))
#define glTexParameterf OGL_CALL(TexParameterf, (uint, uint, float))
#define glTexParameteri OGL_CALL(TexParameteri, (uint, uint, int))
#define glVertex3fv OGL_CALL(Vertex3fv, (const float*))

#endif

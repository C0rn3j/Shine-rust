#include "ogl_types.h"

extern "C" {

extern void* g_pRenderer;
extern void __cdecl WriteRendererLogIfEnabled(void* renderer, const char* fmt, ...);
extern int g_bOpenGL_call_logging_enabled;

extern void (__stdcall *g_pfn_LogGlAccum)(unsigned int op, float value);
extern void (__stdcall *g_pfn_LogGlAlphaFunc)(unsigned int func, float ref);
extern unsigned char (__stdcall *g_pfn_LogGlAreTexturesResident)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlArrayElement)(int i);
extern void (__stdcall *g_pfn_LogGlBegin)(unsigned int mode);
extern void (__stdcall *g_pfn_LogGlBindTexture)(unsigned int target, unsigned int texture);
extern void (__stdcall *g_pfn_LogGlBitmap)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6);
extern void (__stdcall *g_pfn_LogGlBlendFunc)(unsigned int sfactor, unsigned int dfactor);
extern void (__stdcall *g_pfn_LogGlCallList)(unsigned int list);
extern void (__stdcall *g_pfn_LogGlCallLists)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlClear)(unsigned int mask);
extern void (__stdcall *g_pfn_LogGlClearAccum)(float r, float g, float b, float a);
extern void (__stdcall *g_pfn_LogGlClearColor)(float r, float g, float b, float a);
extern void (__stdcall *g_pfn_LogGlClearDepth)(double depth);
extern void (__stdcall *g_pfn_LogGlClearIndex)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlClearStencil)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlClipPlane)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlColor3b)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlColor3bv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlColor3d)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5);
extern void (__stdcall *g_pfn_LogGlColor3dv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlColor3f)(float r, float g, float b);
extern void (__stdcall *g_pfn_LogGlColor3fv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlColor3i)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlColor3iv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlColor3s)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlColor3sv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlColor3ub)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlColor3ubv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlColor3ui)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlColor3uiv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlColor3us)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlColor3usv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlColor4b)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlColor4bv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlColor4d)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7);
extern void (__stdcall *g_pfn_LogGlColor4dv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlColor4f)(float r, float g, float b, float a);
extern void (__stdcall *g_pfn_LogGlColor4fv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlColor4i)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlColor4iv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlColor4s)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlColor4sv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlColor4ub)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlColor4ubv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlColor4ui)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlColor4uiv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlColor4us)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlColor4usv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlColorMask)(unsigned int r, unsigned int g, unsigned int b, unsigned int a);
extern void (__stdcall *g_pfn_LogGlColorMaterial)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlColorPointer)(int size, unsigned int type, int stride, void* ptr);
extern void (__stdcall *g_pfn_LogGlCopyPixels)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4);
extern void (__stdcall *g_pfn_LogGlCopyTexImage1D)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6);
extern void (__stdcall *g_pfn_LogGlCopyTexImage2D)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7);
extern void (__stdcall *g_pfn_LogGlCopyTexSubImage1D)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5);
extern void (__stdcall *g_pfn_LogGlCopyTexSubImage2D)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7);
extern void (__stdcall *g_pfn_LogGlCullFace)(unsigned int mode);
extern void (__stdcall *g_pfn_LogGlDeleteLists)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlDeleteTextures)(int n, unsigned int* textures);
extern void (__stdcall *g_pfn_LogGlDepthFunc)(unsigned int func);
extern void (__stdcall *g_pfn_LogGlDepthMask)(unsigned int flag);
extern void (__stdcall *g_pfn_LogGlDepthRange)(double zNear, double zFar);
extern void (__stdcall *g_pfn_LogGlDisable)(unsigned int cap);
extern void (__stdcall *g_pfn_LogGlDisableClientState)(unsigned int cap);
extern void (__stdcall *g_pfn_LogGlDrawArrays)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlDrawBuffer)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlDrawElements)(unsigned int mode, int count, unsigned int type, void* indices);
extern void (__stdcall *g_pfn_LogGlDrawPixels)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4);
extern void (__stdcall *g_pfn_LogGlEdgeFlag)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlEdgeFlagPointer)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlEdgeFlagv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlEnable)(unsigned int cap);
extern void (__stdcall *g_pfn_LogGlEnableClientState)(unsigned int cap);
extern void (__stdcall *g_pfn_LogGlEnd)();
extern void (__stdcall *g_pfn_LogGlEndList)();
extern void (__stdcall *g_pfn_LogGlEvalCoord1d)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlEvalCoord1dv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlEvalCoord1f)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlEvalCoord1fv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlEvalCoord2d)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlEvalCoord2dv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlEvalCoord2f)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlEvalCoord2fv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlEvalMesh1)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlEvalMesh2)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4);
extern void (__stdcall *g_pfn_LogGlEvalPoint1)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlEvalPoint2)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlFeedbackBuffer)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlFinish)();
extern void (__stdcall *g_pfn_LogGlFlush)();
extern void (__stdcall *g_pfn_LogGlFogf)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlFogfv)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlFogi)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlFogiv)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlFrontFace)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlFrustum)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8, unsigned int a9, unsigned int a10, unsigned int a11);
extern unsigned int (__stdcall *g_pfn_LogGlGenLists)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlGenTextures)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlGetBooleanv)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlGetClipPlane)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlGetDoublev)(unsigned int a0, unsigned int a1);
extern unsigned int (__stdcall *g_pfn_LogGlGetError)();
extern void (__stdcall *g_pfn_LogGlGetFloatv)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlGetIntegerv)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlGetLightfv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlGetLightiv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlGetMapdv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlGetMapfv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlGetMapiv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlGetMaterialfv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlGetMaterialiv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlGetPixelMapfv)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlGetPixelMapuiv)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlGetPixelMapusv)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlGetPointerv)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlGetPolygonStipple)(unsigned int a0);
extern void* (__stdcall *g_pfn_LogGlGetString)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlGetTexEnvfv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlGetTexEnviv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlGetTexGendv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlGetTexGenfv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlGetTexGeniv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlGetTexImage)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4);
extern void (__stdcall *g_pfn_LogGlGetTexLevelParameterfv)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlGetTexLevelParameteriv)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlGetTexParameterfv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlGetTexParameteriv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlHint)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlIndexMask)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlIndexPointer)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlIndexd)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlIndexdv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlIndexf)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlIndexfv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlIndexi)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlIndexiv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlIndexs)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlIndexsv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlIndexub)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlIndexubv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlInitNames)();
extern void (__stdcall *g_pfn_LogGlInterleavedArrays)(unsigned int a0, unsigned int a1, unsigned int a2);
extern unsigned char (__stdcall *g_pfn_LogGlIsEnabled)(unsigned int a0);
extern unsigned char (__stdcall *g_pfn_LogGlIsList)(unsigned int a0);
extern unsigned char (__stdcall *g_pfn_LogGlIsTexture)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlLightModelf)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlLightModelfv)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlLightModeli)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlLightModeliv)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlLightf)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlLightfv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlLighti)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlLightiv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlLineStipple)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlLineWidth)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlListBase)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlLoadIdentity)();
extern void (__stdcall *g_pfn_LogGlLoadMatrixd)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlLoadMatrixf)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlLoadName)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlLogicOp)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlMap1d)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7);
extern void (__stdcall *g_pfn_LogGlMap1f)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5);
extern void (__stdcall *g_pfn_LogGlMap2d)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8, unsigned int a9, unsigned int a10, unsigned int a11, unsigned int a12, unsigned int a13);
extern void (__stdcall *g_pfn_LogGlMap2f)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8, unsigned int a9);
extern void (__stdcall *g_pfn_LogGlMapGrid1d)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4);
extern void (__stdcall *g_pfn_LogGlMapGrid1f)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlMapGrid2d)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8, unsigned int a9);
extern void (__stdcall *g_pfn_LogGlMapGrid2f)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5);
extern void (__stdcall *g_pfn_LogGlMaterialf)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlMaterialfv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlMateriali)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlMaterialiv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlMatrixMode)(unsigned int mode);
extern void (__stdcall *g_pfn_LogGlMultMatrixd)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlMultMatrixf)(unsigned int a0);
extern void (__stdcall *g_pfn_FormatGlListModeName)(unsigned int list, int mode);
extern void (__stdcall *g_pfn_LogGlNormal3b)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlNormal3bv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlNormal3d)(double nx, double ny, double nz);
extern void (__stdcall *g_pfn_LogGlNormal3dv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlNormal3f)(float nx, float ny, float nz);
extern void (__stdcall *g_pfn_LogGlNormal3fv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlNormal3i)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlNormal3iv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlNormal3s)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlNormal3sv)(unsigned int a0);
extern void (__stdcall *g_pfn_FormatGlPixelTypeName)(unsigned int type, unsigned int stride, unsigned int ptr);
extern void (__stdcall *g_pfn_LogGlOrtho)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8, unsigned int a9, unsigned int a10, unsigned int a11);
extern void (__stdcall *g_pfn_LogGlPassThrough)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlPixelMapfv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlPixelMapuiv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlPixelMapusv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlPixelStoref)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlPixelStorei)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlPixelTransferf)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlPixelTransferi)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlPixelZoom)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlPointSize)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlPolygonMode)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlPolygonOffset)(float factor, float units);
extern void (__stdcall *g_pfn_LogGlPolygonStipple)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlPopAttrib)();
extern void (__stdcall *g_pfn_LogGlPopClientAttrib)();
extern void (__stdcall *g_pfn_LogGlPopMatrix)();
extern void (__stdcall *g_pfn_LogGlPopName)();
extern void (__stdcall *g_pfn_LogGlPrioritizeTextures)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlPushAttrib)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlPushClientAttrib)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlPushMatrix)();
extern void (__stdcall *g_pfn_LogGlPushName)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlRasterPos2d)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlRasterPos2dv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlRasterPos2f)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlRasterPos2fv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlRasterPos2i)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlRasterPos2iv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlRasterPos2s)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlRasterPos2sv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlRasterPos3d)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5);
extern void (__stdcall *g_pfn_LogGlRasterPos3dv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlRasterPos3f)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlRasterPos3fv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlRasterPos3i)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlRasterPos3iv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlRasterPos3s)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlRasterPos3sv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlRasterPos4d)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7);
extern void (__stdcall *g_pfn_LogGlRasterPos4dv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlRasterPos4f)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlRasterPos4fv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlRasterPos4i)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlRasterPos4iv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlRasterPos4s)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlRasterPos4sv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlReadBuffer)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlReadPixels)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6);
extern void (__stdcall *g_pfn_LogGlRectd)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7);
extern void (__stdcall *g_pfn_LogGlRectdv)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlRectf)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlRectfv)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlRecti)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlRectiv)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlRects)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlRectsv)(unsigned int a0, unsigned int a1);
extern int (__stdcall *g_pfn_LogGlRenderMode)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlRotated)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7);
extern void (__stdcall *g_pfn_LogGlRotatef)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlScaled)(double x, double y, double z);
extern void (__stdcall *g_pfn_LogGlScalef)(float x, float y, float z);
extern void (__stdcall *g_pfn_LogGlScissor)(int x, int y, int width, int height);
extern void (__stdcall *g_pfn_LogGlSelectBuffer)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlShadeModel)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlStencilFunc)(unsigned int func, int ref, unsigned int mask);
extern void (__stdcall *g_pfn_LogGlStencilMask)(unsigned int mask);
extern void (__stdcall *g_pfn_LogGlStencilOp)(unsigned int fail, unsigned int zfail, unsigned int zpass);
extern void (__stdcall *g_pfn_LogGlTexCoord1d)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlTexCoord1dv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlTexCoord1f)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlTexCoord1fv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlTexCoord1i)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlTexCoord1iv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlTexCoord1s)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlTexCoord1sv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlTexCoord2d)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlTexCoord2dv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlTexCoord2f)(float s, float t);
extern void (__stdcall *g_pfn_LogGlTexCoord2fv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlTexCoord2i)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlTexCoord2iv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlTexCoord2s)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlTexCoord2sv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlTexCoord3d)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5);
extern void (__stdcall *g_pfn_LogGlTexCoord3dv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlTexCoord3f)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlTexCoord3fv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlTexCoord3i)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlTexCoord3iv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlTexCoord3s)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlTexCoord3sv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlTexCoord4d)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7);
extern void (__stdcall *g_pfn_LogGlTexCoord4dv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlTexCoord4f)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlTexCoord4fv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlTexCoord4i)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlTexCoord4iv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlTexCoord4s)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlTexCoord4sv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlTexCoordPointer)(int size, unsigned int type, int stride, void* ptr);
extern void (__stdcall *g_pfn_LogGlTexEnvf)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlTexEnvfv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlTexEnvi)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlTexEnviv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlTexGend)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlTexGendv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlTexGenf)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlTexGenfv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlTexGeni)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlTexGeniv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlTexImage1D)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7);
extern void (__stdcall *g_pfn_LogGlTexImage2D)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8);
extern void (__stdcall *g_pfn_LogGlTexParameterf)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlTexParameterfv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlTexParameteri)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlTexParameteriv)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlTexSubImage1D)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6);
extern void (__stdcall *g_pfn_LogGlTexSubImage2D)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8);
extern void (__stdcall *g_pfn_LogGlTranslated)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5);
extern void (__stdcall *g_pfn_LogGlTranslatef)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlVertex2d)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlVertex2dv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlVertex2f)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlVertex2fv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlVertex2i)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlVertex2iv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlVertex2s)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlVertex2sv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlVertex3d)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5);
extern void (__stdcall *g_pfn_LogGlVertex3dv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlVertex3f)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlVertex3fv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlVertex3i)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlVertex3iv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlVertex3s)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlVertex3sv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlVertex4d)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7);
extern void (__stdcall *g_pfn_LogGlVertex4dv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlVertex4f)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlVertex4fv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlVertex4i)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlVertex4iv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlVertex4s)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlVertex4sv)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlVertexPointer)(int size, unsigned int type, int stride, void* ptr);
extern void (__stdcall *g_pfn_LogGlViewport)(int x, int y, int width, int height);
extern int (__stdcall *g_pfn_LogWglCopyContext)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void* (__stdcall *g_pfn_LogWglCreateContext)(unsigned int a0);
extern void* (__stdcall *g_pfn_LogWglCreateLayerContext)(unsigned int a0);
extern int (__stdcall *g_pfn_LogWglDeleteContext)(unsigned int a0);
extern void* (__stdcall *g_pfn_LogWglGetCurrentContext)();
extern void* (__stdcall *g_pfn_LogWglGetCurrentDC)();
extern void* (__stdcall *g_pfn_LogWglGetProcAddress)(unsigned int a0);
extern int (__stdcall *g_pfn_LogWglMakeCurrent)(unsigned int a0, unsigned int a1);
extern int (__stdcall *g_pfn_LogWglShareLists)(unsigned int a0, unsigned int a1);
extern int (__stdcall *g_pfn_LogWglChoosePixelFormat)(unsigned int a0, unsigned int a1);
extern int (__stdcall *g_pfn_LogWglDescribePixelFormat)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern int (__stdcall *g_pfn_LogWglSetPixelFormat)(unsigned int a0, unsigned int a1, unsigned int a2);
extern int (__stdcall *g_pfn_LogWglSwapBuffers)(unsigned int a0);
extern int (__stdcall *g_pfn_LogWglChoosePixelFormat_20065ea0)(unsigned int a0, unsigned int a1);
extern int (__stdcall *g_pfn_LogWglDescribePixelFormat_20065ed0)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern int (__stdcall *g_pfn_LogWglGetPixelFormat)(unsigned int a0);
extern int (__stdcall *g_pfn_LogWglSetPixelFormat_20065f40)(unsigned int a0, unsigned int a1, unsigned int a2);
extern int (__stdcall *g_pfn_LogWglSwapBuffers_20065f70)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlColorTableEXT)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5);
extern void (__stdcall *g_pfn_LogGlColorSubTableEXT)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5);
extern void (__stdcall *g_pfn_LogGlGetColorTableEXT)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlGetColorTableParameterivEXT)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlGetColorTableParameterfvEXT)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlCompressedTexImage3DARB)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8);
extern void (__stdcall *g_pfn_LogGlCompressedTexImage2DARB)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7);
extern void (__stdcall *g_pfn_LogGlCompressedTexImage1DARB)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6);
extern void (__stdcall *g_pfn_LogGlCompressedTexSubImage3DARB)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8, unsigned int a9, unsigned int a10);
extern void (__stdcall *g_pfn_LogGlCompressedTexSubImage2DARB)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8);
extern void (__stdcall *g_pfn_LogGlCompressedTexSubImage1DARB)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6);
extern void (__stdcall *g_pfn_LogGlGetCompressedTexImageARB)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlLockArraysEXT)(int first, int count);
extern void (__stdcall *g_pfn_LogGlUnlockArraysEXT)();
extern int (__stdcall *g_pfn_LogWglSwapIntervalEXT)(int interval);
extern void (__stdcall *g_pfn_LogGlMultiTexCoord1fARB)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlMultiTexCoord2fARB)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlMultiTexCoord3fARB)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlMultiTexCoord4fARB)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4);
extern void (__stdcall *g_pfn_LogGlMultiTexCoord1fvARB)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlMultiTexCoord2fvARB)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlMultiTexCoord3fvARB)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlMultiTexCoord4fvARB)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4);
extern void (__stdcall *g_pfn_LogGlActiveTextureARB)(unsigned int texture);
extern void (__stdcall *g_pfn_LogGlClientActiveTextureARB)(unsigned int texture);
extern void (__stdcall *g_pfn_LogGlPointParameterfEXT)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlPointParameterfvEXT)(unsigned int a0, unsigned int a1);
extern int (__stdcall *g_pfn_LogWglGetDeviceGammaRamp3DFX)(unsigned int a0, unsigned int a1);
extern int (__stdcall *g_pfn_LogWglSetDeviceGammaRamp3DFX)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlCullParameterdvSGI)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlCullParameterfvSGI)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlVertexArrayRangeNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlFlushVertexArrayRangeNV)();
extern void* (__stdcall *g_pfn_LogWglAllocateMemoryNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogWglFreeMemoryNV)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlDeleteFencesNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlGenFencesNV)(unsigned int a0, unsigned int a1);
extern unsigned char (__stdcall *g_pfn_LogGlIsFenceNV)(unsigned int a0);
extern unsigned char (__stdcall *g_pfn_LogGlTestFenceNV)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlGetFenceivNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlFinishFenceNV)(unsigned int fence);
extern void (__stdcall *g_pfn_FormatGlFenceConditionName)(unsigned int fence, int condition);
extern void (__stdcall *g_pfn_LogGlSecondaryColor3bEXT)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlSecondaryColor3bvEXT)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlSecondaryColor3dEXT)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5);
extern void (__stdcall *g_pfn_LogGlSecondaryColor3dvEXT)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlSecondaryColor3fEXT)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlSecondaryColor3fvEXT)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlSecondaryColor3iEXT)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlSecondaryColor3ivEXT)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlSecondaryColor3sEXT)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlSecondaryColor3svEXT)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlSecondaryColor3ubEXT)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlSecondaryColor3ubvEXT)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlSecondaryColor3uiEXT)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlSecondaryColor3uivEXT)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlSecondaryColor3usEXT)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlSecondaryColor3usvEXT)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlSecondaryColorPointerEXT)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlCombinerParameterfvNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlCombinerStageParameterfvNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlCombinerParameterfNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlCombinerParameterivNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlCombinerParameteriNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlCombinerInputNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5);
extern void (__stdcall *g_pfn_LogGlCombinerOutputNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8, unsigned int a9);
extern void (__stdcall *g_pfn_LogGlFinalCombinerInputNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlGetCombinerInputParameterfvNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4);
extern void (__stdcall *g_pfn_LogGlGetCombinerStageParameterfvNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlGetCombinerInputParameterivNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4);
extern void (__stdcall *g_pfn_LogGlGetCombinerOutputParameterfvNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlGetCombinerOutputParameterivNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlGetFinalCombinerInputParameterfvNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlGetFinalCombinerInputParameterivNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern unsigned char (__stdcall *g_pfn_LogGlAreProgramsResidentNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlBindProgramNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlDeleteProgramsNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlExecuteProgramNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlGenProgramsNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlGetProgramParameterdvNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlGetProgramParameterfvNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlGetProgramivNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlGetProgramStringNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlGetTrackMatrixivNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlGetVertexAttribdvNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlGetVertexAttribfvNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlGetVertexAttribivNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern unsigned char (__stdcall *g_pfn_LogGlIsProgramNV)(unsigned int a0);
extern void (__stdcall *g_pfn_LogGlLoadProgramNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlProgramParameter4dNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8, unsigned int a9);
extern void (__stdcall *g_pfn_LogGlProgramParameter4dvNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlProgramParameter4fNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5);
extern void (__stdcall *g_pfn_LogGlProgramParameter4fvNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlProgramParameters4dvNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlProgramParameters4fvNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlRequestResidentProgramsNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlTrackMatrixNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlVertexAttribPointerNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4);
extern void (__stdcall *g_pfn_LogGlVertexAttrib1dNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlVertexAttrib1dvNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlVertexAttrib1fNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlVertexAttrib1fvNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlVertexAttrib1sNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlVertexAttrib1svNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlVertexAttrib2dNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4);
extern void (__stdcall *g_pfn_LogGlVertexAttrib2dvNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlVertexAttrib2fNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlVertexAttrib2fvNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlVertexAttrib2sNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlVertexAttrib2svNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlVertexAttrib3dNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6);
extern void (__stdcall *g_pfn_LogGlVertexAttrib3dvNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlVertexAttrib3fNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlVertexAttrib3fvNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlVertexAttrib3sNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3);
extern void (__stdcall *g_pfn_LogGlVertexAttrib3svNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlVertexAttrib4dNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8);
extern void (__stdcall *g_pfn_LogGlVertexAttrib4dvNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlVertexAttrib4fNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4);
extern void (__stdcall *g_pfn_LogGlVertexAttrib4fvNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlVertexAttrib4sNV)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4);
extern void (__stdcall *g_pfn_LogGlVertexAttrib4svNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlVertexAttrib4ubvNV)(unsigned int a0, unsigned int a1);
extern void (__stdcall *g_pfn_LogGlVertexAttribs1dvNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlVertexAttribs1fvNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlVertexAttribs1svNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlVertexAttribs2dvNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlVertexAttribs2fvNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlVertexAttribs2svNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlVertexAttribs3dvNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlVertexAttribs3fvNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlVertexAttribs3svNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlVertexAttribs4dvNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlVertexAttribs4fvNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlVertexAttribs4svNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void (__stdcall *g_pfn_LogGlVertexAttribs4ubvNV)(unsigned int a0, unsigned int a1, unsigned int a2);
extern int (__stdcall *g_pfn_LogWglGetPixelFormatAttribivARB)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5);
extern int (__stdcall *g_pfn_LogWglGetPixelFormatAttribfvARB)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5);
extern int (__stdcall *g_pfn_LogWglChoosePixelFormatARB)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5);
extern int (__stdcall *g_pfn_LogWglMakeContextCurrentARB)(unsigned int a0, unsigned int a1, unsigned int a2);
extern void* (__stdcall *g_pfn_LogWglGetCurrentReadDCARB)();
extern void* (__stdcall *g_pfn_LogWglCreatePbufferARB)(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4);
extern void* (__stdcall *g_pfn_LogWglGetPbufferDCARB)(unsigned int a0);
extern int (__stdcall *g_pfn_LogWglReleasePbufferDCARB)(unsigned int a0, unsigned int a1);
extern int (__stdcall *g_pfn_LogWglDestroyPbufferARB)(unsigned int a0);
extern int (__stdcall *g_pfn_LogWglQueryPbufferARB)(unsigned int a0, unsigned int a1, unsigned int a2);

extern void* g_pfnActive_LogGlVertexAttribs4ubvNV;
extern void* g_pfnActive_LogGlVertexAttribs4svNV;
extern void* g_pfnActive_LogGlVertexAttribs4fvNV;
extern void* g_pfnActive_LogGlVertexAttribs4dvNV;
extern void* g_pfnActive_LogGlVertexAttribs3svNV;
extern void* g_pfnActive_LogGlVertexAttribs3fvNV;
extern void* g_pfnActive_LogGlVertexAttribs3dvNV;
extern void* g_pfnActive_LogGlVertexAttribs2svNV;
extern void* g_pfnActive_LogGlVertexAttribs2fvNV;
extern void* g_pfnActive_LogGlVertexAttribs2dvNV;
extern void* g_pfnActive_LogGlVertexAttribs1svNV;
extern void* g_pfnActive_LogGlVertexAttribs1fvNV;
extern void* g_pfnActive_LogGlVertexAttribs1dvNV;
extern void* g_pfnActive_LogGlVertexAttrib4ubvNV;
extern void* g_pfnActive_LogGlVertexAttrib4svNV;
extern void* g_pfnActive_LogGlVertexAttrib4sNV;
extern void* g_pfnActive_LogGlVertexAttrib4fvNV;
extern void* g_pfnActive_LogGlVertexAttrib4fNV;
extern void* g_pfnActive_LogGlVertexAttrib4dvNV;
extern void* g_pfnActive_LogGlVertexAttrib4dNV;
extern void* g_pfnActive_LogGlVertexAttrib3svNV;
extern void* g_pfnActive_LogGlVertexAttrib3sNV;
extern void* g_pfnActive_LogGlVertexAttrib3fvNV;
extern void* g_pfnActive_LogGlVertexAttrib3fNV;
extern void* g_pfnActive_LogGlVertexAttrib3dvNV;
extern void* g_pfnActive_LogGlVertexAttrib3dNV;
extern void* g_pfnActive_LogGlVertexAttrib2svNV;
extern void* g_pfnActive_LogGlVertexAttrib2sNV;
extern void* g_pfnActive_LogGlVertexAttrib2fvNV;
extern void* g_pfnActive_LogGlVertexAttrib2fNV;
extern void* g_pfnActive_LogGlVertexAttrib2dvNV;
extern void* g_pfnActive_LogGlVertexAttrib2dNV;
extern void* g_pfnActive_LogGlVertexAttrib1svNV;
extern void* g_pfnActive_LogGlVertexAttrib1sNV;
extern void* g_pfnActive_LogGlVertexAttrib1fvNV;
extern void* g_pfnActive_LogGlVertexAttrib1fNV;
extern void* g_pfnActive_LogGlVertexAttrib1dvNV;
extern void* g_pfnActive_LogGlVertexAttrib1dNV;
extern void* g_pfnActive_LogGlVertexAttribPointerNV;
extern void* g_pfnActive_LogGlRequestResidentProgramsNV;
extern void* g_pfnActive_LogGlProgramParameters4fvNV;
extern void* g_pfnActive_LogGlProgramParameters4dvNV;
extern void* g_pfnActive_LogGlProgramParameter4dvNV;
extern void* g_pfnActive_LogGlProgramParameter4dNV;
extern void* g_pfnActive_LogGlIsProgramNV;
extern void* g_pfnActive_LogGlGetVertexAttribivNV;
extern void* g_pfnActive_LogGlGetVertexAttribfvNV;
extern void* g_pfnActive_LogGlGetVertexAttribdvNV;
extern void* g_pfnActive_LogGlGetTrackMatrixivNV;
extern void* g_pfnActive_LogGlGetProgramStringNV;
extern void* g_pfnActive_LogGlGetProgramivNV;
extern void* g_pfnActive_LogGlGetProgramParameterfvNV;
extern void* g_pfnActive_LogGlGetProgramParameterdvNV;
extern void* g_pfnActive_LogGlExecuteProgramNV;
extern void* g_pfnActive_LogGlAreProgramsResidentNV;
extern void* g_pfnActive_LogGlGetCombinerStageParameterfvNV;
extern void* g_pfnActive_LogGlCombinerStageParameterfvNV;
extern void* g_pfnActive_LogGlGetFinalCombinerInputParameterivNV;
extern void* g_pfnActive_LogGlGetFinalCombinerInputParameterfvNV;
extern void* g_pfnActive_LogGlGetCombinerOutputParameterivNV;
extern void* g_pfnActive_LogGlGetCombinerOutputParameterfvNV;
extern void* g_pfnActive_LogGlGetCombinerInputParameterivNV;
extern void* g_pfnActive_LogGlGetCombinerInputParameterfvNV;
extern void* g_pfnActive_LogGlFinalCombinerInputNV;
extern void* g_pfnActive_LogGlCombinerOutputNV;
extern void* g_pfnActive_LogGlCombinerInputNV;
extern void* g_pfnActive_LogGlCombinerParameteriNV;
extern void* g_pfnActive_LogGlCombinerParameterivNV;
extern void* g_pfnActive_LogGlCombinerParameterfNV;
extern void* g_pfnActive_LogGlCombinerParameterfvNV;
extern void* g_pfnActive_LogGlSecondaryColorPointerEXT;
extern void* g_pfnActive_LogGlSecondaryColor3usvEXT;
extern void* g_pfnActive_LogGlSecondaryColor3usEXT;
extern void* g_pfnActive_LogGlSecondaryColor3uivEXT;
extern void* g_pfnActive_LogGlSecondaryColor3uiEXT;
extern void* g_pfnActive_LogGlSecondaryColor3ubvEXT;
extern void* g_pfnActive_LogGlSecondaryColor3ubEXT;
extern void* g_pfnActive_LogGlSecondaryColor3svEXT;
extern void* g_pfnActive_LogGlSecondaryColor3sEXT;
extern void* g_pfnActive_LogGlSecondaryColor3ivEXT;
extern void* g_pfnActive_LogGlSecondaryColor3iEXT;
extern void* g_pfnActive_LogGlSecondaryColor3fvEXT;
extern void* g_pfnActive_LogGlSecondaryColor3fEXT;
extern void* g_pfnActive_LogGlSecondaryColor3dvEXT;
extern void* g_pfnActive_LogGlSecondaryColor3dEXT;
extern void* g_pfnActive_LogGlSecondaryColor3bvEXT;
extern void* g_pfnActive_LogGlSecondaryColor3bEXT;
extern void* g_pfnActive_FormatGlFenceConditionName;
extern void* g_pfnActive_LogGlFinishFenceNV;
extern void* g_pfnActive_LogGlGetFenceivNV;
extern void* g_pfnActive_LogGlTestFenceNV;
extern void* g_pfnActive_LogGlIsFenceNV;
extern void* g_pfnActive_LogGlGenFencesNV;
extern void* g_pfnActive_LogGlDeleteFencesNV;
extern void* g_pfnActive_LogWglFreeMemoryNV;
extern void* g_pfnActive_LogWglAllocateMemoryNV;
extern void* g_pfnActive_LogGlFlushVertexArrayRangeNV;
extern void* g_pfnActive_LogGlVertexArrayRangeNV;
extern void* g_pfnActive_LogGlCullParameterfvSGI;
extern void* g_pfnActive_LogGlCullParameterdvSGI;
extern void* g_pfnActive_LogGlPointParameterfvEXT;
extern void* g_pfnActive_LogGlPointParameterfEXT;
extern void* g_pfnActive_LogGlMultiTexCoord4fvARB;
extern void* g_pfnActive_LogGlMultiTexCoord3fvARB;
extern void* g_pfnActive_LogGlMultiTexCoord2fvARB;
extern void* g_pfnActive_LogGlMultiTexCoord1fvARB;
extern void* g_pfnActive_LogGlMultiTexCoord4fARB;
extern void* g_pfnActive_LogGlMultiTexCoord3fARB;
extern void* g_pfnActive_LogGlMultiTexCoord2fARB;
extern void* g_pfnActive_LogGlMultiTexCoord1fARB;
extern void* g_pfnActive_LogWglSetDeviceGammaRamp3DFX;
extern void* g_pfnActive_LogWglGetDeviceGammaRamp3DFX;
extern void* g_pfnActive_LogWglQueryPbufferARB;
extern void* g_pfnActive_LogWglDestroyPbufferARB;
extern void* g_pfnActive_LogWglReleasePbufferDCARB;
extern void* g_pfnActive_LogWglGetPbufferDCARB;
extern void* g_pfnActive_LogWglCreatePbufferARB;
extern void* g_pfnActive_LogWglGetCurrentReadDCARB;
extern void* g_pfnActive_LogWglMakeContextCurrentARB;
extern void* g_pfnActive_LogWglChoosePixelFormatARB;
extern void* g_pfnActive_LogWglGetPixelFormatAttribfvARB;
extern void* g_pfnActive_LogWglGetPixelFormatAttribivARB;
extern void* g_pfnActive_LogWglSwapIntervalEXT;
extern void* g_pfnActive_LogGlUnlockArraysEXT;
extern void* g_pfnActive_LogGlGetCompressedTexImageARB;
extern void* g_pfnActive_LogGlCompressedTexSubImage1DARB;
extern void* g_pfnActive_LogGlCompressedTexSubImage2DARB;
extern void* g_pfnActive_LogGlCompressedTexSubImage3DARB;
extern void* g_pfnActive_LogGlCompressedTexImage1DARB;
extern void* g_pfnActive_LogGlCompressedTexImage2DARB;
extern void* g_pfnActive_LogGlCompressedTexImage3DARB;
extern void* g_pfnActive_LogGlGetColorTableParameterfvEXT;
extern void* g_pfnActive_LogGlGetColorTableParameterivEXT;
extern void* g_pfnActive_LogGlGetColorTableEXT;
extern void* g_pfnActive_LogGlColorSubTableEXT;
extern void* g_pfnActive_LogGlColorTableEXT;
extern void* g_pfnActive_LogWglSwapBuffers_20065f70;
extern void* g_pfnActive_LogWglSetPixelFormat_20065f40;
extern void* g_pfnActive_LogWglGetPixelFormat;
extern void* g_pfnActive_LogWglDescribePixelFormat_20065ed0;
extern void* g_pfnActive_LogWglChoosePixelFormat_20065ea0;
extern void* g_pfnActive_LogWglSwapBuffers;
extern void* g_pfnActive_LogWglSetPixelFormat;
extern void* g_pfnActive_LogWglDescribePixelFormat;
extern void* g_pfnActive_LogWglChoosePixelFormat;
extern void* g_pfnActive_LogWglShareLists;
extern void* g_pfnActive_LogWglMakeCurrent;
extern void* g_pfnActive_LogWglGetProcAddress;
extern void* g_pfnActive_LogWglGetCurrentDC;
extern void* g_pfnActive_LogWglGetCurrentContext;
extern void* g_pfnActive_LogWglDeleteContext;
extern void* g_pfnActive_LogWglCreateLayerContext;
extern void* g_pfnActive_LogWglCreateContext;
extern void* g_pfnActive_LogWglCopyContext;
extern void* g_pfnActive_LogGlViewport;
extern void* g_pfnActive_LogGlVertexPointer;
extern void* g_pfnActive_LogGlVertex4sv;
extern void* g_pfnActive_LogGlVertex4s;
extern void* g_pfnActive_LogGlVertex4iv;
extern void* g_pfnActive_LogGlVertex4i;
extern void* g_pfnActive_LogGlVertex4fv;
extern void* g_pfnActive_LogGlVertex4f;
extern void* g_pfnActive_LogGlVertex4dv;
extern void* g_pfnActive_LogGlVertex4d;
extern void* g_pfnActive_LogGlVertex3sv;
extern void* g_pfnActive_LogGlVertex3s;
extern void* g_pfnActive_LogGlVertex3iv;
extern void* g_pfnActive_LogGlVertex3i;
extern void* g_pfnActive_LogGlVertex3fv;
extern void* g_pfnActive_LogGlVertex3f;
extern void* g_pfnActive_LogGlVertex3dv;
extern void* g_pfnActive_LogGlVertex3d;
extern void* g_pfnActive_LogGlVertex2sv;
extern void* g_pfnActive_LogGlVertex2s;
extern void* g_pfnActive_LogGlVertex2iv;
extern void* g_pfnActive_LogGlVertex2i;
extern void* g_pfnActive_LogGlVertex2fv;
extern void* g_pfnActive_LogGlVertex2f;
extern void* g_pfnActive_LogGlVertex2dv;
extern void* g_pfnActive_LogGlVertex2d;
extern void* g_pfnActive_LogGlTranslatef;
extern void* g_pfnActive_LogGlTranslated;
extern void* g_pfnActive_LogGlTexSubImage2D;
extern void* g_pfnActive_LogGlTexSubImage1D;
extern void* g_pfnActive_LogGlTexParameteriv;
extern void* g_pfnActive_LogGlTexParameteri;
extern void* g_pfnActive_LogGlTexParameterfv;
extern void* g_pfnActive_LogGlTexParameterf;
extern void* g_pfnActive_LogGlTexImage2D;
extern void* g_pfnActive_LogGlTexImage1D;
extern void* g_pfnActive_LogGlTexGeniv;
extern void* g_pfnActive_LogGlTexGenfv;
extern void* g_pfnActive_LogGlTexGenf;
extern void* g_pfnActive_LogGlTexGendv;
extern void* g_pfnActive_LogGlTexGend;
extern void* g_pfnActive_LogGlTexEnviv;
extern void* g_pfnActive_LogGlTexEnvi;
extern void* g_pfnActive_LogGlTexEnvfv;
extern void* g_pfnActive_LogGlTexEnvf;
extern void* g_pfnActive_LogGlTexCoordPointer;
extern void* g_pfnActive_LogGlTexCoord4sv;
extern void* g_pfnActive_LogGlTexCoord4s;
extern void* g_pfnActive_LogGlTexCoord4iv;
extern void* g_pfnActive_LogGlTexCoord4i;
extern void* g_pfnActive_LogGlTexCoord4fv;
extern void* g_pfnActive_LogGlTexCoord4f;
extern void* g_pfnActive_LogGlTexCoord4dv;
extern void* g_pfnActive_LogGlTexCoord4d;
extern void* g_pfnActive_LogGlTexCoord3sv;
extern void* g_pfnActive_LogGlTexCoord3s;
extern void* g_pfnActive_LogGlTexCoord3iv;
extern void* g_pfnActive_LogGlTexCoord3i;
extern void* g_pfnActive_LogGlTexCoord3fv;
extern void* g_pfnActive_LogGlTexCoord3f;
extern void* g_pfnActive_LogGlTexCoord3dv;
extern void* g_pfnActive_LogGlTexCoord3d;
extern void* g_pfnActive_LogGlTexCoord2sv;
extern void* g_pfnActive_LogGlTexCoord2s;
extern void* g_pfnActive_LogGlTexCoord2iv;
extern void* g_pfnActive_LogGlTexCoord2i;
extern void* g_pfnActive_LogGlTexCoord2fv;
extern void* g_pfnActive_LogGlTexCoord2f;
extern void* g_pfnActive_LogGlTexCoord2dv;
extern void* g_pfnActive_LogGlTexCoord2d;
extern void* g_pfnActive_LogGlTexCoord1sv;
extern void* g_pfnActive_LogGlTexCoord1s;
extern void* g_pfnActive_LogGlTexCoord1iv;
extern void* g_pfnActive_LogGlTexCoord1i;
extern void* g_pfnActive_LogGlTexCoord1fv;
extern void* g_pfnActive_LogGlTexCoord1f;
extern void* g_pfnActive_LogGlTexCoord1dv;
extern void* g_pfnActive_LogGlTexCoord1d;
extern void* g_pfnActive_LogGlStencilOp;
extern void* g_pfnActive_LogGlStencilMask;
extern void* g_pfnActive_LogGlStencilFunc;
extern void* g_pfnActive_LogGlShadeModel;
extern void* g_pfnActive_LogGlSelectBuffer;
extern void* g_pfnActive_LogGlScissor;
extern void* g_pfnActive_LogGlScalef;
extern void* g_pfnActive_LogGlScaled;
extern void* g_pfnActive_LogGlRotatef;
extern void* g_pfnActive_LogGlRotated;
extern void* g_pfnActive_LogGlRenderMode;
extern void* g_pfnActive_LogGlRectsv;
extern void* g_pfnActive_LogGlRects;
extern void* g_pfnActive_LogGlRectiv;
extern void* g_pfnActive_LogGlRecti;
extern void* g_pfnActive_LogGlRectfv;
extern void* g_pfnActive_LogGlRectf;
extern void* g_pfnActive_LogGlRectdv;
extern void* g_pfnActive_LogGlRectd;
extern void* g_pfnActive_LogGlReadPixels;
extern void* g_pfnActive_LogGlReadBuffer;
extern void* g_pfnActive_LogGlRasterPos4sv;
extern void* g_pfnActive_LogGlRasterPos4s;
extern void* g_pfnActive_LogGlRasterPos4iv;
extern void* g_pfnActive_LogGlRasterPos4i;
extern void* g_pfnActive_LogGlRasterPos4fv;
extern void* g_pfnActive_LogGlRasterPos4f;
extern void* g_pfnActive_LogGlRasterPos4dv;
extern void* g_pfnActive_LogGlRasterPos4d;
extern void* g_pfnActive_LogGlRasterPos3sv;
extern void* g_pfnActive_LogGlRasterPos3s;
extern void* g_pfnActive_LogGlRasterPos3iv;
extern void* g_pfnActive_LogGlRasterPos3i;
extern void* g_pfnActive_LogGlRasterPos3fv;
extern void* g_pfnActive_LogGlRasterPos3f;
extern void* g_pfnActive_LogGlRasterPos3dv;
extern void* g_pfnActive_LogGlRasterPos3d;
extern void* g_pfnActive_LogGlRasterPos2sv;
extern void* g_pfnActive_LogGlRasterPos2s;
extern void* g_pfnActive_LogGlRasterPos2iv;
extern void* g_pfnActive_LogGlRasterPos2i;
extern void* g_pfnActive_LogGlRasterPos2fv;
extern void* g_pfnActive_LogGlRasterPos2f;
extern void* g_pfnActive_LogGlRasterPos2dv;
extern void* g_pfnActive_LogGlRasterPos2d;
extern void* g_pfnActive_LogGlPushName;
extern void* g_pfnActive_LogGlPushMatrix;
extern void* g_pfnActive_LogGlPushClientAttrib;
extern void* g_pfnActive_LogGlPushAttrib;
extern void* g_pfnActive_LogGlPrioritizeTextures;
extern void* g_pfnActive_LogGlPopName;
extern void* g_pfnActive_LogGlPopMatrix;
extern void* g_pfnActive_LogGlPopClientAttrib;
extern void* g_pfnActive_LogGlPopAttrib;
extern void* g_pfnActive_LogGlPolygonStipple;
extern void* g_pfnActive_LogGlPolygonOffset;
extern void* g_pfnActive_LogGlPolygonMode;
extern void* g_pfnActive_LogGlPointSize;
extern void* g_pfnActive_LogGlPixelZoom;
extern void* g_pfnActive_LogGlPixelTransferi;
extern void* g_pfnActive_LogGlPixelTransferf;
extern void* g_pfnActive_LogGlPixelStorei;
extern void* g_pfnActive_LogGlPixelStoref;
extern void* g_pfnActive_LogGlPixelMapusv;
extern void* g_pfnActive_LogGlPixelMapuiv;
extern void* g_pfnActive_LogGlPixelMapfv;
extern void* g_pfnActive_LogGlPassThrough;
extern void* g_pfnActive_LogGlOrtho;
extern void* g_pfnActive_FormatGlPixelTypeName;
extern void* g_pfnActive_LogGlNormal3sv;
extern void* g_pfnActive_LogGlNormal3s;
extern void* g_pfnActive_LogGlNormal3iv;
extern void* g_pfnActive_LogGlNormal3i;
extern void* g_pfnActive_LogGlNormal3fv;
extern void* g_pfnActive_LogGlNormal3f;
extern void* g_pfnActive_LogGlNormal3dv;
extern void* g_pfnActive_LogGlNormal3d;
extern void* g_pfnActive_LogGlNormal3bv;
extern void* g_pfnActive_LogGlNormal3b;
extern void* g_pfnActive_FormatGlListModeName;
extern void* g_pfnActive_LogGlMultMatrixf;
extern void* g_pfnActive_LogGlMultMatrixd;
extern void* g_pfnActive_LogGlMatrixMode;
extern void* g_pfnActive_LogGlMaterialiv;
extern void* g_pfnActive_LogGlMateriali;
extern void* g_pfnActive_LogGlMaterialfv;
extern void* g_pfnActive_LogGlMaterialf;
extern void* g_pfnActive_LogGlMapGrid2f;
extern void* g_pfnActive_LogGlMapGrid2d;
extern void* g_pfnActive_LogGlMapGrid1f;
extern void* g_pfnActive_LogGlMapGrid1d;
extern void* g_pfnActive_LogGlMap2f;
extern void* g_pfnActive_LogGlMap2d;
extern void* g_pfnActive_LogGlMap1f;
extern void* g_pfnActive_LogGlMap1d;
extern void* g_pfnActive_LogGlLogicOp;
extern void* g_pfnActive_LogGlLoadName;
extern void* g_pfnActive_LogGlLoadMatrixf;
extern void* g_pfnActive_LogGlLoadMatrixd;
extern void* g_pfnActive_LogGlLoadIdentity;
extern void* g_pfnActive_LogGlListBase;
extern void* g_pfnActive_LogGlLineWidth;
extern void* g_pfnActive_LogGlLineStipple;
extern void* g_pfnActive_LogGlLightiv;
extern void* g_pfnActive_LogGlLighti;
extern void* g_pfnActive_LogGlLightfv;
extern void* g_pfnActive_LogGlLightf;
extern void* g_pfnActive_LogGlLightModeliv;
extern void* g_pfnActive_LogGlLightModeli;
extern void* g_pfnActive_LogGlLightModelfv;
extern void* g_pfnActive_LogGlLightModelf;
extern void* g_pfnActive_LogGlIsTexture;
extern void* g_pfnActive_LogGlIsList;
extern void* g_pfnActive_LogGlIsEnabled;
extern void* g_pfnActive_LogGlInterleavedArrays;
extern void* g_pfnActive_LogGlInitNames;
extern void* g_pfnActive_LogGlIndexubv;
extern void* g_pfnActive_LogGlIndexub;
extern void* g_pfnActive_LogGlIndexsv;
extern void* g_pfnActive_LogGlIndexs;
extern void* g_pfnActive_LogGlIndexiv;
extern void* g_pfnActive_LogGlIndexi;
extern void* g_pfnActive_LogGlIndexfv;
extern void* g_pfnActive_LogGlIndexf;
extern void* g_pfnActive_LogGlIndexdv;
extern void* g_pfnActive_LogGlIndexd;
extern void* g_pfnActive_LogGlIndexPointer;
extern void* g_pfnActive_LogGlIndexMask;
extern void* g_pfnActive_LogGlHint;
extern void* g_pfnActive_LogGlGetTexParameteriv;
extern void* g_pfnActive_LogGlGetTexParameterfv;
extern void* g_pfnActive_LogGlGetTexLevelParameteriv;
extern void* g_pfnActive_LogGlGetTexLevelParameterfv;
extern void* g_pfnActive_LogGlGetTexImage;
extern void* g_pfnActive_LogGlGetTexGeniv;
extern void* g_pfnActive_LogGlGetTexGenfv;
extern void* g_pfnActive_LogGlGetTexGendv;
extern void* g_pfnActive_LogGlGetTexEnviv;
extern void* g_pfnActive_LogGlGetTexEnvfv;
extern void* g_pfnActive_LogGlGetString;
extern void* g_pfnActive_LogGlGetPolygonStipple;
extern void* g_pfnActive_LogGlGetPointerv;
extern void* g_pfnActive_LogGlGetPixelMapusv;
extern void* g_pfnActive_LogGlGetPixelMapuiv;
extern void* g_pfnActive_LogGlGetPixelMapfv;
extern void* g_pfnActive_LogGlGetMaterialiv;
extern void* g_pfnActive_LogGlGetMaterialfv;
extern void* g_pfnActive_LogGlGetMapiv;
extern void* g_pfnActive_LogGlGetMapfv;
extern void* g_pfnActive_LogGlGetMapdv;
extern void* g_pfnActive_LogGlGetLightiv;
extern void* g_pfnActive_LogGlGetLightfv;
extern void* g_pfnActive_LogGlGetFloatv;
extern void* g_pfnActive_LogGlGetError;
extern void* g_pfnActive_LogGlGetDoublev;
extern void* g_pfnActive_LogGlGetClipPlane;
extern void* g_pfnActive_LogGlGetBooleanv;
extern void* g_pfnActive_LogGlGenTextures;
extern void* g_pfnActive_LogGlGenLists;
extern void* g_pfnActive_LogGlFrustum;
extern void* g_pfnActive_LogGlFrontFace;
extern void* g_pfnActive_LogGlFogiv;
extern void* g_pfnActive_LogGlFogi;
extern void* g_pfnActive_LogGlFogfv;
extern void* g_pfnActive_LogGlFogf;
extern void* g_pfnActive_LogGlFlush;
extern void* g_pfnActive_LogGlFinish;
extern void* g_pfnActive_LogGlFeedbackBuffer;
extern void* g_pfnActive_LogGlEvalPoint2;
extern void* g_pfnActive_LogGlEvalPoint1;
extern void* g_pfnActive_LogGlEvalMesh2;
extern void* g_pfnActive_LogGlEvalMesh1;
extern void* g_pfnActive_LogGlEvalCoord2fv;
extern void* g_pfnActive_LogGlEvalCoord2f;
extern void* g_pfnActive_LogGlEvalCoord2dv;
extern void* g_pfnActive_LogGlEvalCoord2d;
extern void* g_pfnActive_LogGlEvalCoord1fv;
extern void* g_pfnActive_LogGlEvalCoord1f;
extern void* g_pfnActive_LogGlEvalCoord1dv;
extern void* g_pfnActive_LogGlEvalCoord1d;
extern void* g_pfnActive_LogGlEndList;
extern void* g_pfnActive_LogGlEnd;
extern void* g_pfnActive_LogGlEnableClientState;
extern void* g_pfnActive_LogGlEdgeFlagv;
extern void* g_pfnActive_LogGlEdgeFlagPointer;
extern void* g_pfnActive_LogGlEdgeFlag;
extern void* g_pfnActive_LogGlDrawPixels;
extern void* g_pfnActive_LogGlDrawBuffer;
extern void* g_pfnActive_LogGlDrawArrays;
extern void* g_pfnActive_LogGlDepthRange;
extern void* g_pfnActive_LogGlDepthMask;
extern void* g_pfnActive_LogGlDepthFunc;
extern void* g_pfnActive_LogGlDeleteTextures;
extern void* g_pfnActive_LogGlDeleteLists;
extern void* g_pfnActive_LogGlCullFace;
extern void* g_pfnActive_LogGlCopyTexSubImage2D;
extern void* g_pfnActive_LogGlCopyTexSubImage1D;
extern void* g_pfnActive_LogGlCopyTexImage2D;
extern void* g_pfnActive_LogGlCopyTexImage1D;
extern void* g_pfnActive_LogGlCopyPixels;
extern void* g_pfnActive_LogGlColorPointer;
extern void* g_pfnActive_LogGlColorMaterial;
extern void* g_pfnActive_LogGlColorMask;
extern void* g_pfnActive_LogGlColor4usv;
extern void* g_pfnActive_LogGlColor4us;
extern void* g_pfnActive_LogGlColor4uiv;
extern void* g_pfnActive_LogGlColor4ui;
extern void* g_pfnActive_LogGlColor4ubv;
extern void* g_pfnActive_LogGlColor4ub;
extern void* g_pfnActive_LogGlColor4sv;
extern void* g_pfnActive_LogGlColor4s;
extern void* g_pfnActive_LogGlColor4iv;
extern void* g_pfnActive_LogGlColor4i;
extern void* g_pfnActive_LogGlColor4fv;
extern void* g_pfnActive_LogGlColor4f;
extern void* g_pfnActive_LogGlColor4dv;
extern void* g_pfnActive_LogGlColor4d;
extern void* g_pfnActive_LogGlColor4bv;
extern void* g_pfnActive_LogGlColor4b;
extern void* g_pfnActive_LogGlColor3usv;
extern void* g_pfnActive_LogGlColor3us;
extern void* g_pfnActive_LogGlColor3uiv;
extern void* g_pfnActive_LogGlColor3ui;
extern void* g_pfnActive_LogGlColor3ubv;
extern void* g_pfnActive_LogGlColor3ub;
extern void* g_pfnActive_LogGlColor3sv;
extern void* g_pfnActive_LogGlColor3s;
extern void* g_pfnActive_LogGlColor3iv;
extern void* g_pfnActive_LogGlColor3i;
extern void* g_pfnActive_LogGlColor3fv;
extern void* g_pfnActive_LogGlColor3f;
extern void* g_pfnActive_LogGlColor3dv;
extern void* g_pfnActive_LogGlColor3d;
extern void* g_pfnActive_LogGlColor3bv;
extern void* g_pfnActive_LogGlColor3b;
extern void* g_pfnActive_LogGlClipPlane;
extern void* g_pfnActive_LogGlClearStencil;
extern void* g_pfnActive_LogGlClearIndex;
extern void* g_pfnActive_LogGlClearDepth;
extern void* g_pfnActive_LogGlClearColor;
extern void* g_pfnActive_LogGlClearAccum;
extern void* g_pfnActive_LogGlClear;
extern void* g_pfnActive_LogGlCallLists;
extern void* g_pfnActive_LogGlCallList;
extern void* g_pfnActive_LogGlBlendFunc;
extern void* g_pfnActive_LogGlBitmap;
extern void* g_pfnActive_LogGlBegin;
extern void* g_pfnActive_LogGlAreTexturesResident;
extern void* g_pfnActive_LogGlAlphaFunc;
extern void* g_pfnActive_LogGlAccum;
extern void* g_pfnActive_LogGlTexGeni;
extern void* g_pfnActive_LogGlDisableClientState;
extern void* g_pfnActive_LogGlClientActiveTextureARB;
extern void* g_pfnActive_LogGlActiveTextureARB;
extern void* g_pfnActive_LogGlBindTexture;
extern void* g_pfnActive_LogGlArrayElement;
extern void* g_pfnActive_LogGlDrawElements;
extern void* g_pfnActive_LogGlLockArraysEXT;
extern void* g_pfnActive_LogGlGenProgramsNV;
extern void* g_pfnActive_LogGlDeleteProgramsNV;
extern void* g_pfnActive_LogGlDisable;
extern void* g_pfnActive_LogGlEnable;
extern void* g_pfnActive_LogGlTrackMatrixNV;
extern void* g_pfnActive_LogGlProgramParameter4fvNV;
extern void* g_pfnActive_LogGlProgramParameter4fNV;
extern void* g_pfnActive_LogGlGetIntegerv;
extern void* g_pfnActive_LogGlLoadProgramNV;
extern void* g_pfnActive_LogGlBindProgramNV;

// Forward declaration for GetGlCapabilityName (defined below).
const char* __cdecl GetGlCapabilityName(unsigned int capability);

// 0x20060a80: LogGlAccum
void __stdcall LogGlAccum(unsigned int op, float value) {
    const char* sOp;
    switch (op) {
    case 0x100: sOp = "GL_ACCUM"; break;
    case 0x101: sOp = "GL_LOAD"; break;
    case 0x102: sOp = "GL_RETURN"; break;
    case 0x103: sOp = "GL_MULT"; break;
    case 0x104: sOp = "GL_ADD"; break;
    default:    sOp = "Unknown"; break;
    }
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%s, %f)\n", "glAccum", sOp, value);
    g_pfn_LogGlAccum(op, value);
}

// 0x20060b10: LogGlAlphaFunc
void __stdcall LogGlAlphaFunc(unsigned int func, float ref) {
    const char* sFunc;
    switch (func) {
    case 0x200: sFunc = "GL_NEVER"; break;
    case 0x201: sFunc = "GL_LESS"; break;
    case 0x202: sFunc = "GL_EQUAL"; break;
    case 0x203: sFunc = "GL_LEQUAL"; break;
    case 0x204: sFunc = "GL_GREATER"; break;
    case 0x205: sFunc = "GL_NOTEQUAL"; break;
    case 0x206: sFunc = "GL_GEQUAL"; break;
    case 0x207: sFunc = "GL_ALWAYS"; break;
    default:    sFunc = "Unknown"; break;
    }
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%s, 0x%x)\n", "glAlphaFunc", sFunc, ref);
    g_pfn_LogGlAlphaFunc(func, ref);
}

// 0x20060bc0: LogGlAreTexturesResident
unsigned char __stdcall LogGlAreTexturesResident(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glAreTexturesResident");
    return g_pfn_LogGlAreTexturesResident(a0, a1, a2);
}

// 0x20060bf0: LogGlArrayElement
void __stdcall LogGlArrayElement(int i) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (0x%x)\n", "glArrayElement", i);
    g_pfn_LogGlArrayElement(i);
}

// 0x20060c20: LogGlBegin
void __stdcall LogGlBegin(unsigned int mode) {
    const char* sMode;
    switch (mode) {
    case 0: sMode = "GL_POINTS"; break;
    case 1: sMode = "GL_LINES"; break;
    case 2: sMode = "GL_LINE_LOOP"; break;
    case 3: sMode = "GL_LINE_STRIP"; break;
    case 4: sMode = "GL_TRIANGLES"; break;
    case 5: sMode = "GL_TRIANGLE_STRIP"; break;
    case 6: sMode = "GL_TRIANGLE_FAN"; break;
    case 7: sMode = "GL_QUADS"; break;
    case 8: sMode = "GL_QUAD_STRIP"; break;
    case 9: sMode = "GL_POLYGON"; break;
    default: sMode = "Unknown"; break;
    }
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%s)\n", "glBegin", sMode);
    g_pfn_LogGlBegin(mode);
}

// 0x20060cd0: LogGlBindTexture
void __stdcall LogGlBindTexture(unsigned int target, unsigned int texture) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (0x%x, 0x%x)\n", "glBindTexture", target, texture);
    g_pfn_LogGlBindTexture(target, texture);
}

// 0x20060d10: LogGlBitmap
void __stdcall LogGlBitmap(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glBitmap");
    g_pfn_LogGlBitmap(a0, a1, a2, a3, a4, a5, a6);
}

// 0x20060d60: LogGlBlendFunc
void __stdcall LogGlBlendFunc(unsigned int sfactor, unsigned int dfactor) {
    const char* sSrc;
    const char* sDst;
    switch (dfactor) {
    case 0:     sDst = "GL_ZERO"; break;
    case 1:     sDst = "GL_ONE"; break;
    case 0x300: sDst = "GL_SRC_COLOR"; break;
    case 0x301: sDst = "GL_ONE_MINUS_SRC_COLOR"; break;
    case 0x302: sDst = "GL_SRC_ALPHA"; break;
    case 0x303: sDst = "GL_ONE_MINUS_SRC_ALPHA"; break;
    case 0x304: sDst = "GL_DST_ALPHA"; break;
    case 0x305: sDst = "GL_ONE_MINUS_DST_ALPHA"; break;
    case 0x306: sDst = "GL_DST_COLOR"; break;
    case 0x307: sDst = "GL_ONE_MINUS_DST_COLOR"; break;
    case 0x308: sDst = "GL_SRC_ALPHA_SATURATE"; break;
    default:    sDst = "Unknown"; break;
    }
    switch (sfactor) {
    case 0:     sSrc = "GL_ZERO"; break;
    case 1:     sSrc = "GL_ONE"; break;
    case 0x300: sSrc = "GL_SRC_COLOR"; break;
    case 0x301: sSrc = "GL_ONE_MINUS_SRC_COLOR"; break;
    case 0x302: sSrc = "GL_SRC_ALPHA"; break;
    case 0x303: sSrc = "GL_ONE_MINUS_SRC_ALPHA"; break;
    case 0x304: sSrc = "GL_DST_ALPHA"; break;
    case 0x305: sSrc = "GL_ONE_MINUS_DST_ALPHA"; break;
    case 0x306: sSrc = "GL_DST_COLOR"; break;
    case 0x307: sSrc = "GL_ONE_MINUS_DST_COLOR"; break;
    case 0x308: sSrc = "GL_SRC_ALPHA_SATURATE"; break;
    default:    sSrc = "Unknown"; break;
    }
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%s, %s)\n", "glBlendFunc", sSrc, sDst);
    g_pfn_LogGlBlendFunc(sfactor, dfactor);
}

// 0x20060ee0: LogGlCallList
void __stdcall LogGlCallList(unsigned int list) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (0x%x)\n", "glCallList", list);
    g_pfn_LogGlCallList(list);
}

// 0x20060f10: LogGlCallLists
void __stdcall LogGlCallLists(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glCallLists");
    g_pfn_LogGlCallLists(a0, a1, a2);
}

// 0x20060f40: LogGlClear
void __stdcall LogGlClear(unsigned int mask) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (0x%x)\n", "glClear", mask);
    g_pfn_LogGlClear(mask);
}

// 0x20060f70: LogGlClearAccum
void __stdcall LogGlClearAccum(float r, float g, float b, float a) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%f, %f, %f, %f)\n", "glClearAccum", r, g, b, a);
    g_pfn_LogGlClearAccum(r, g, b, a);
}

// 0x20060fd0: LogGlClearColor
void __stdcall LogGlClearColor(float r, float g, float b, float a) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%f, %f, %f, %f)\n", "glClearColor", r, g, b, a);
    g_pfn_LogGlClearColor(r, g, b, a);
}

// 0x20061030: LogGlClearDepth
void __stdcall LogGlClearDepth(double depth) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (0x%x)\n", "glClearDepth", depth);
    g_pfn_LogGlClearDepth(depth);
}

// 0x20061070: LogGlClearIndex
void __stdcall LogGlClearIndex(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glClearIndex");
    g_pfn_LogGlClearIndex(a0);
}

// 0x200610a0: LogGlClearStencil
void __stdcall LogGlClearStencil(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glClearStencil");
    g_pfn_LogGlClearStencil(a0);
}

// 0x200610d0: LogGlClipPlane
void __stdcall LogGlClipPlane(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glClipPlane");
    g_pfn_LogGlClipPlane(a0, a1);
}

// 0x20061100: LogGlColor3b
void __stdcall LogGlColor3b(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor3b");
    g_pfn_LogGlColor3b(a0, a1, a2);
}

// 0x20061130: LogGlColor3bv
void __stdcall LogGlColor3bv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor3bv");
    g_pfn_LogGlColor3bv(a0);
}

// 0x20061160: LogGlColor3d
void __stdcall LogGlColor3d(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor3d");
    g_pfn_LogGlColor3d(a0, a1, a2, a3, a4, a5);
}

// 0x200611a0: LogGlColor3dv
void __stdcall LogGlColor3dv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor3dv");
    g_pfn_LogGlColor3dv(a0);
}

// 0x200611d0: LogGlColor3f
void __stdcall LogGlColor3f(float r, float g, float b) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%f, %f, %f)\n", "glColor3f", r, g, b);
    g_pfn_LogGlColor3f(r, g, b);
}

// 0x20061220: LogGlColor3fv
void __stdcall LogGlColor3fv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor3fv");
    g_pfn_LogGlColor3fv(a0);
}

// 0x20061250: LogGlColor3i
void __stdcall LogGlColor3i(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor3i");
    g_pfn_LogGlColor3i(a0, a1, a2);
}

// 0x20061280: LogGlColor3iv
void __stdcall LogGlColor3iv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor3iv");
    g_pfn_LogGlColor3iv(a0);
}

// 0x200612b0: LogGlColor3s
void __stdcall LogGlColor3s(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor3s");
    g_pfn_LogGlColor3s(a0, a1, a2);
}

// 0x200612e0: LogGlColor3sv
void __stdcall LogGlColor3sv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor3sv");
    g_pfn_LogGlColor3sv(a0);
}

// 0x20061310: LogGlColor3ub
void __stdcall LogGlColor3ub(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor3ub");
    g_pfn_LogGlColor3ub(a0, a1, a2);
}

// 0x20061340: LogGlColor3ubv
void __stdcall LogGlColor3ubv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor3ubv");
    g_pfn_LogGlColor3ubv(a0);
}

// 0x20061370: LogGlColor3ui
void __stdcall LogGlColor3ui(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor3ui");
    g_pfn_LogGlColor3ui(a0, a1, a2);
}

// 0x200613a0: LogGlColor3uiv
void __stdcall LogGlColor3uiv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor3uiv");
    g_pfn_LogGlColor3uiv(a0);
}

// 0x200613d0: LogGlColor3us
void __stdcall LogGlColor3us(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor3us");
    g_pfn_LogGlColor3us(a0, a1, a2);
}

// 0x20061400: LogGlColor3usv
void __stdcall LogGlColor3usv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor3usv");
    g_pfn_LogGlColor3usv(a0);
}

// 0x20061430: LogGlColor4b
void __stdcall LogGlColor4b(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor4b");
    g_pfn_LogGlColor4b(a0, a1, a2, a3);
}

// 0x20061470: LogGlColor4bv
void __stdcall LogGlColor4bv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor4bv");
    g_pfn_LogGlColor4bv(a0);
}

// 0x200614a0: LogGlColor4d
void __stdcall LogGlColor4d(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor4d");
    g_pfn_LogGlColor4d(a0, a1, a2, a3, a4, a5, a6, a7);
}

// 0x200614f0: LogGlColor4dv
void __stdcall LogGlColor4dv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor4dv");
    g_pfn_LogGlColor4dv(a0);
}

// 0x20061520: LogGlColor4f
void __stdcall LogGlColor4f(float r, float g, float b, float a) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%f, %f, %f, %f)\n", "glColor4f", r, g, b, a);
    g_pfn_LogGlColor4f(r, g, b, a);
}

// 0x20061580: LogGlColor4fv
void __stdcall LogGlColor4fv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor4fv");
    g_pfn_LogGlColor4fv(a0);
}

// 0x200615b0: LogGlColor4i
void __stdcall LogGlColor4i(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor4i");
    g_pfn_LogGlColor4i(a0, a1, a2, a3);
}

// 0x200615f0: LogGlColor4iv
void __stdcall LogGlColor4iv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor4iv");
    g_pfn_LogGlColor4iv(a0);
}

// 0x20061620: LogGlColor4s
void __stdcall LogGlColor4s(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor4s");
    g_pfn_LogGlColor4s(a0, a1, a2, a3);
}

// 0x20061660: LogGlColor4sv
void __stdcall LogGlColor4sv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor4sv");
    g_pfn_LogGlColor4sv(a0);
}

// 0x20061690: LogGlColor4ub
void __stdcall LogGlColor4ub(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor4ub");
    g_pfn_LogGlColor4ub(a0, a1, a2, a3);
}

// 0x200616d0: LogGlColor4ubv
void __stdcall LogGlColor4ubv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor4ubv");
    g_pfn_LogGlColor4ubv(a0);
}

// 0x20061700: LogGlColor4ui
void __stdcall LogGlColor4ui(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor4ui");
    g_pfn_LogGlColor4ui(a0, a1, a2, a3);
}

// 0x20061740: LogGlColor4uiv
void __stdcall LogGlColor4uiv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor4uiv");
    g_pfn_LogGlColor4uiv(a0);
}

// 0x20061770: LogGlColor4us
void __stdcall LogGlColor4us(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor4us");
    g_pfn_LogGlColor4us(a0, a1, a2, a3);
}

// 0x200617b0: LogGlColor4usv
void __stdcall LogGlColor4usv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColor4usv");
    g_pfn_LogGlColor4usv(a0);
}

// 0x200617e0: LogGlColorMask
void __stdcall LogGlColorMask(unsigned int r, unsigned int g, unsigned int b, unsigned int a) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%d, %d, %d, %d)\n", "glColorMask", r & 0xff, g & 0xff, b & 0xff, a & 0xff);
    g_pfn_LogGlColorMask(r, g, b, a);
}

// 0x20061840: LogGlColorMaterial
void __stdcall LogGlColorMaterial(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColorMaterial");
    g_pfn_LogGlColorMaterial(a0, a1);
}

// 0x20061870: LogGlColorPointer
void __stdcall LogGlColorPointer(int size, unsigned int type, int stride, void* ptr) {
    const char* sType;
    switch (type) {
    case 0x1400: sType = "GL_BYTE"; break;
    case 0x1401: sType = "GL_UNSIGNED_BYTE"; break;
    case 0x1402: sType = "GL_SHORT"; break;
    case 0x1403: sType = "GL_UNSIGNED_SHORT"; break;
    case 0x1404: sType = "GL_INT"; break;
    case 0x1405: sType = "GL_UNSIGNED_INT"; break;
    case 0x1406: sType = "GL_FLOAT"; break;
    case 0x140a: sType = "GL_DOUBLE"; break;
    default:     sType = "Unknown"; break;
    }
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%d, %s, %d, MEM)\n", "glColorPointer", size, sType, stride);
    g_pfn_LogGlColorPointer(size, type, stride, ptr);
}

// 0x20061930: LogGlCopyPixels
void __stdcall LogGlCopyPixels(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glCopyPixels");
    g_pfn_LogGlCopyPixels(a0, a1, a2, a3, a4);
}

// 0x20061970: LogGlCopyTexImage1D
void __stdcall LogGlCopyTexImage1D(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glCopyTexImage1D");
    g_pfn_LogGlCopyTexImage1D(a0, a1, a2, a3, a4, a5, a6);
}

// 0x200619c0: LogGlCopyTexImage2D
void __stdcall LogGlCopyTexImage2D(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glCopyTexImage2D");
    g_pfn_LogGlCopyTexImage2D(a0, a1, a2, a3, a4, a5, a6, a7);
}

// 0x20061a10: LogGlCopyTexSubImage1D
void __stdcall LogGlCopyTexSubImage1D(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glCopyTexSubImage1D");
    g_pfn_LogGlCopyTexSubImage1D(a0, a1, a2, a3, a4, a5);
}

// 0x20061a50: LogGlCopyTexSubImage2D
void __stdcall LogGlCopyTexSubImage2D(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glCopyTexSubImage2D");
    g_pfn_LogGlCopyTexSubImage2D(a0, a1, a2, a3, a4, a5, a6, a7);
}

// 0x20061aa0: LogGlCullFace
void __stdcall LogGlCullFace(unsigned int mode) {
    const char* sMode;
    switch (mode) {
    case 0x404: sMode = "GL_FRONT"; break;
    case 0x405: sMode = "GL_BACK"; break;
    case 0x408: sMode = "GL_FRONT_AND_BACK"; break;
    default:    sMode = "Unknown"; break;
    }
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%s)\n", "glCullFace", sMode);
    g_pfn_LogGlCullFace(mode);
}

// 0x20061b00: LogGlDeleteLists
void __stdcall LogGlDeleteLists(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glDeleteLists");
    g_pfn_LogGlDeleteLists(a0, a1);
}

// 0x20061b30: LogGlDeleteTextures
void __stdcall LogGlDeleteTextures(int n, unsigned int* textures) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%d, MEM)\n", "glDeleteTextures", n);
    g_pfn_LogGlDeleteTextures(n, textures);
}

// 0x20061b60: LogGlDepthFunc
void __stdcall LogGlDepthFunc(unsigned int func) {
    const char* sFunc;
    switch (func) {
    case 0x200: sFunc = "GL_NEVER"; break;
    case 0x201: sFunc = "GL_LESS"; break;
    case 0x202: sFunc = "GL_EQUAL"; break;
    case 0x203: sFunc = "GL_LEQUAL"; break;
    case 0x204: sFunc = "GL_GREATER"; break;
    case 0x205: sFunc = "GL_NOTEQUAL"; break;
    case 0x206: sFunc = "GL_GEQUAL"; break;
    case 0x207: sFunc = "GL_ALWAYS"; break;
    default:    sFunc = "Unknown"; break;
    }
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%s)\n", "glDepthFunc", sFunc);
    g_pfn_LogGlDepthFunc(func);
}

// 0x20061c00: LogGlDepthMask
void __stdcall LogGlDepthMask(unsigned int flag) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%d)\n", "glDepthMask", flag & 0xff);
    g_pfn_LogGlDepthMask(flag);
}

// 0x20061c40: LogGlDepthRange
void __stdcall LogGlDepthRange(double zNear, double zFar) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%f, %f)\n", "glDepthRange", zNear, zFar);
    g_pfn_LogGlDepthRange(zNear, zFar);
}

// 0x20061c90: LogGlDisable
void __stdcall LogGlDisable(unsigned int cap) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%s)\n", "glDisable", GetGlCapabilityName(cap));
    g_pfn_LogGlDisable(cap);
}

// 0x20061cd0: GetGlCapabilityName
const char* __cdecl GetGlCapabilityName(unsigned int capability) {
    switch (capability) {
    // VC6 lays out the return blocks in source order. The jump tables
    // and string references depend on this order even after optimization.
    case 0xb60:  return "GL_FOG";
    case 0xb50:  return "GL_LIGHTING";
    case 0xb24:  return "GL_LINE_STIPPLE";
    case 0xb42:  return "GL_POLYGON_STIPPLE";
    case 0xb44:  return "GL_CULL_FACE";
    case 0xb71:  return "GL_DEPTH_TEST";
    case 0xb10:  return "GL_POINT_SMOOTH";
    case 0xb20:  return "GL_LINE_SMOOTH";
    case 0xb57:  return "GL_COLOR_MATERIAL";
    case 0xb90:  return "GL_STENCIL_TEST";
    case 0xbc0:  return "GL_ALPHA_TEST";
    case 0xbe2:  return "GL_BLEND";
    case 0xbf1:  return "GL_INDEX_LOGIC_OP";
    case 0xbd0:  return "GL_DITHER";
    case 0xbf2:  return "GL_COLOR_LOGIC_OP";
    case 0xc11:  return "GL_SCISSOR_TEST";
    case 0xde0:  return "GL_TEXTURE_1D";
    case 0xde1:  return "GL_TEXTURE_2D";
    case 0x3000: return "GL_CLIP_PLANE0";
    case 0x3001: return "GL_CLIP_PLANE1";
    case 0x3002: return "GL_CLIP_PLANE2";
    case 0x3003: return "GL_CLIP_PLANE3";
    case 0x3004: return "GL_CLIP_PLANE4";
    case 0x3005: return "GL_CLIP_PLANE5";
    case 0x4000: return "GL_LIGHT0";
    case 0x4001: return "GL_LIGHT1";
    case 0x4002: return "GL_LIGHT2";
    case 0x4003: return "GL_LIGHT3";
    case 0x4004: return "GL_LIGHT4";
    case 0x4005: return "GL_LIGHT5";
    case 0x4006: return "GL_LIGHT6";
    case 0x4007: return "GL_LIGHT7";
    case 0x8037: return "GL_POLYGON_OFFSET_FILL";
    case 0x8074: return "GL_VERTEX_ARRAY";
    case 0x8075: return "GL_NORMAL_ARRAY";
    case 0x8076: return "GL_COLOR_ARRAY";
    case 0x8078: return "GL_TEXTURE_COORD_ARRAY";
    default:     return "Unknown";
    }
}

// 0x20061f90: LogGlDisableClientState
void __stdcall LogGlDisableClientState(unsigned int cap) {
    const char* sCap;
    switch (cap) {
    case 0x8074: sCap = "GL_VERTEX_ARRAY"; break;
    case 0x8075: sCap = "GL_NORMAL_ARRAY"; break;
    case 0x8076: sCap = "GL_COLOR_ARRAY"; break;
    case 0x8078: sCap = "GL_TEXTURE_COORD_ARRAY"; break;
    case 0x851d: sCap = "GL_VERTEX_ARRAY_RANGE_NV"; break;
    default:     sCap = "Unknown"; break;
    }
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%s)\n", "glDisableClientState", sCap);
    g_pfn_LogGlDisableClientState(cap);
}

// 0x20062010: LogGlDrawArrays
void __stdcall LogGlDrawArrays(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glDrawArrays");
    g_pfn_LogGlDrawArrays(a0, a1, a2);
}

// 0x20062040: LogGlDrawBuffer
void __stdcall LogGlDrawBuffer(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glDrawBuffer");
    g_pfn_LogGlDrawBuffer(a0);
}

// 0x20062070: LogGlDrawElements
void __stdcall LogGlDrawElements(unsigned int mode, int count, unsigned int type, void* indices) {
    const char* sType;
    const char* sMode;
    switch (type) {
    case 0x1400: sType = "GL_BYTE"; break;
    case 0x1401: sType = "GL_UNSIGNED_BYTE"; break;
    case 0x1402: sType = "GL_SHORT"; break;
    case 0x1403: sType = "GL_UNSIGNED_SHORT"; break;
    case 0x1404: sType = "GL_INT"; break;
    case 0x1405: sType = "GL_UNSIGNED_INT"; break;
    case 0x1406: sType = "GL_FLOAT"; break;
    case 0x140a: sType = "GL_DOUBLE"; break;
    default:     sType = "Unknown"; break;
    }
    switch (mode) {
    case 0: sMode = "GL_POINTS"; break;
    case 1: sMode = "GL_LINES"; break;
    case 2: sMode = "GL_LINE_LOOP"; break;
    case 3: sMode = "GL_LINE_STRIP"; break;
    case 4: sMode = "GL_TRIANGLES"; break;
    case 5: sMode = "GL_TRIANGLE_STRIP"; break;
    case 6: sMode = "GL_TRIANGLE_FAN"; break;
    case 7: sMode = "GL_QUADS"; break;
    case 8: sMode = "GL_QUAD_STRIP"; break;
    case 9: sMode = "GL_POLYGON"; break;
    default: sMode = "Unknown"; break;
    }
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%s, %d, %s, MEM)\n", "glDrawElements", sMode, count, sType);
    g_pfn_LogGlDrawElements(mode, count, type, indices);
}

// 0x200621b0: LogGlDrawPixels
void __stdcall LogGlDrawPixels(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glDrawPixels");
    g_pfn_LogGlDrawPixels(a0, a1, a2, a3, a4);
}

// 0x200621f0: LogGlEdgeFlag
void __stdcall LogGlEdgeFlag(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glEdgeFlag");
    g_pfn_LogGlEdgeFlag(a0);
}

// 0x20062220: LogGlEdgeFlagPointer
void __stdcall LogGlEdgeFlagPointer(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glEdgeFlagPointer");
    g_pfn_LogGlEdgeFlagPointer(a0, a1);
}

// 0x20062250: LogGlEdgeFlagv
void __stdcall LogGlEdgeFlagv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glEdgeFlagv");
    g_pfn_LogGlEdgeFlagv(a0);
}

// 0x20062280: LogGlEnable
void __stdcall LogGlEnable(unsigned int cap) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%s)\n", "glEnable", GetGlCapabilityName(cap));
    g_pfn_LogGlEnable(cap);
}

// 0x200622c0: LogGlEnableClientState
void __stdcall LogGlEnableClientState(unsigned int cap) {
    const char* sCap;
    switch (cap) {
    case 0x8074: sCap = "GL_VERTEX_ARRAY"; break;
    case 0x8075: sCap = "GL_NORMAL_ARRAY"; break;
    case 0x8076: sCap = "GL_COLOR_ARRAY"; break;
    case 0x8078: sCap = "GL_TEXTURE_COORD_ARRAY"; break;
    case 0x851d: sCap = "GL_VERTEX_ARRAY_RANGE_NV"; break;
    default:     sCap = "Unknown"; break;
    }
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%s)\n", "glEnableClientState", sCap);
    g_pfn_LogGlEnableClientState(cap);
}

// 0x20062340: LogGlEnd
void __stdcall LogGlEnd() {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glEnd");
    g_pfn_LogGlEnd();
}

// 0x20062360: LogGlEndList
void __stdcall LogGlEndList() {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glEndList");
    g_pfn_LogGlEndList();
}

// 0x20062380: LogGlEvalCoord1d
void __stdcall LogGlEvalCoord1d(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glEvalCoord1d");
    g_pfn_LogGlEvalCoord1d(a0, a1);
}

// 0x200623b0: LogGlEvalCoord1dv
void __stdcall LogGlEvalCoord1dv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glEvalCoord1dv");
    g_pfn_LogGlEvalCoord1dv(a0);
}

// 0x200623e0: LogGlEvalCoord1f
void __stdcall LogGlEvalCoord1f(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glEvalCoord1f");
    g_pfn_LogGlEvalCoord1f(a0);
}

// 0x20062410: LogGlEvalCoord1fv
void __stdcall LogGlEvalCoord1fv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glEvalCoord1fv");
    g_pfn_LogGlEvalCoord1fv(a0);
}

// 0x20062440: LogGlEvalCoord2d
void __stdcall LogGlEvalCoord2d(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glEvalCoord2d");
    g_pfn_LogGlEvalCoord2d(a0, a1, a2, a3);
}

// 0x20062480: LogGlEvalCoord2dv
void __stdcall LogGlEvalCoord2dv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glEvalCoord2dv");
    g_pfn_LogGlEvalCoord2dv(a0);
}

// 0x200624b0: LogGlEvalCoord2f
void __stdcall LogGlEvalCoord2f(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glEvalCoord2f");
    g_pfn_LogGlEvalCoord2f(a0, a1);
}

// 0x200624e0: LogGlEvalCoord2fv
void __stdcall LogGlEvalCoord2fv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glEvalCoord2fv");
    g_pfn_LogGlEvalCoord2fv(a0);
}

// 0x20062510: LogGlEvalMesh1
void __stdcall LogGlEvalMesh1(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glEvalMesh1");
    g_pfn_LogGlEvalMesh1(a0, a1, a2);
}

// 0x20062540: LogGlEvalMesh2
void __stdcall LogGlEvalMesh2(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glEvalMesh2");
    g_pfn_LogGlEvalMesh2(a0, a1, a2, a3, a4);
}

// 0x20062580: LogGlEvalPoint1
void __stdcall LogGlEvalPoint1(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glEvalPoint1");
    g_pfn_LogGlEvalPoint1(a0);
}

// 0x200625b0: LogGlEvalPoint2
void __stdcall LogGlEvalPoint2(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glEvalPoint2");
    g_pfn_LogGlEvalPoint2(a0, a1);
}

// 0x200625e0: LogGlFeedbackBuffer
void __stdcall LogGlFeedbackBuffer(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glFeedbackBuffer");
    g_pfn_LogGlFeedbackBuffer(a0, a1, a2);
}

// 0x20062610: LogGlFinish
void __stdcall LogGlFinish() {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glFinish");
    g_pfn_LogGlFinish();
}

// 0x20062630: LogGlFlush
void __stdcall LogGlFlush() {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glFlush");
    g_pfn_LogGlFlush();
}

// 0x20062650: LogGlFogf
void __stdcall LogGlFogf(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glFogf");
    g_pfn_LogGlFogf(a0, a1);
}

// 0x20062680: LogGlFogfv
void __stdcall LogGlFogfv(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glFogfv");
    g_pfn_LogGlFogfv(a0, a1);
}

// 0x200626b0: LogGlFogi
void __stdcall LogGlFogi(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glFogi");
    g_pfn_LogGlFogi(a0, a1);
}

// 0x200626e0: LogGlFogiv
void __stdcall LogGlFogiv(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glFogiv");
    g_pfn_LogGlFogiv(a0, a1);
}

// 0x20062710: LogGlFrontFace
void __stdcall LogGlFrontFace(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glFrontFace");
    g_pfn_LogGlFrontFace(a0);
}

// 0x20062740: LogGlFrustum
void __stdcall LogGlFrustum(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8, unsigned int a9, unsigned int a10, unsigned int a11) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glFrustum");
    g_pfn_LogGlFrustum(a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11);
}

// 0x200627a0: LogGlGenLists
unsigned int __stdcall LogGlGenLists(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGenLists");
    return g_pfn_LogGlGenLists(a0);
}

// 0x200627d0: LogGlGenTextures
void __stdcall LogGlGenTextures(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGenTextures");
    g_pfn_LogGlGenTextures(a0, a1);
}

// 0x20062800: LogGlGetBooleanv
void __stdcall LogGlGetBooleanv(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetBooleanv");
    g_pfn_LogGlGetBooleanv(a0, a1);
}

// 0x20062830: LogGlGetClipPlane
void __stdcall LogGlGetClipPlane(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetClipPlane");
    g_pfn_LogGlGetClipPlane(a0, a1);
}

// 0x20062860: LogGlGetDoublev
void __stdcall LogGlGetDoublev(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetDoublev");
    g_pfn_LogGlGetDoublev(a0, a1);
}

// 0x20062890: LogGlGetError
unsigned int __stdcall LogGlGetError() {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetError");
    return g_pfn_LogGlGetError();
}

// 0x200628b0: LogGlGetFloatv
void __stdcall LogGlGetFloatv(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetFloatv");
    g_pfn_LogGlGetFloatv(a0, a1);
}

// 0x200628e0: LogGlGetIntegerv
void __stdcall LogGlGetIntegerv(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetIntegerv");
    g_pfn_LogGlGetIntegerv(a0, a1);
}

// 0x20062910: LogGlGetLightfv
void __stdcall LogGlGetLightfv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetLightfv");
    g_pfn_LogGlGetLightfv(a0, a1, a2);
}

// 0x20062940: LogGlGetLightiv
void __stdcall LogGlGetLightiv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetLightiv");
    g_pfn_LogGlGetLightiv(a0, a1, a2);
}

// 0x20062970: LogGlGetMapdv
void __stdcall LogGlGetMapdv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetMapdv");
    g_pfn_LogGlGetMapdv(a0, a1, a2);
}

// 0x200629a0: LogGlGetMapfv
void __stdcall LogGlGetMapfv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetMapfv");
    g_pfn_LogGlGetMapfv(a0, a1, a2);
}

// 0x200629d0: LogGlGetMapiv
void __stdcall LogGlGetMapiv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetMapiv");
    g_pfn_LogGlGetMapiv(a0, a1, a2);
}

// 0x20062a00: LogGlGetMaterialfv
void __stdcall LogGlGetMaterialfv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetMaterialfv");
    g_pfn_LogGlGetMaterialfv(a0, a1, a2);
}

// 0x20062a30: LogGlGetMaterialiv
void __stdcall LogGlGetMaterialiv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetMaterialiv");
    g_pfn_LogGlGetMaterialiv(a0, a1, a2);
}

// 0x20062a60: LogGlGetPixelMapfv
void __stdcall LogGlGetPixelMapfv(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetPixelMapfv");
    g_pfn_LogGlGetPixelMapfv(a0, a1);
}

// 0x20062a90: LogGlGetPixelMapuiv
void __stdcall LogGlGetPixelMapuiv(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetPixelMapuiv");
    g_pfn_LogGlGetPixelMapuiv(a0, a1);
}

// 0x20062ac0: LogGlGetPixelMapusv
void __stdcall LogGlGetPixelMapusv(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetPixelMapusv");
    g_pfn_LogGlGetPixelMapusv(a0, a1);
}

// 0x20062af0: LogGlGetPointerv
void __stdcall LogGlGetPointerv(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetPointerv");
    g_pfn_LogGlGetPointerv(a0, a1);
}

// 0x20062b20: LogGlGetPolygonStipple
void __stdcall LogGlGetPolygonStipple(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetPolygonStipple");
    g_pfn_LogGlGetPolygonStipple(a0);
}

// 0x20062b50: LogGlGetString
void* __stdcall LogGlGetString(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetString");
    return g_pfn_LogGlGetString(a0);
}

// 0x20062b80: LogGlGetTexEnvfv
void __stdcall LogGlGetTexEnvfv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetTexEnvfv");
    g_pfn_LogGlGetTexEnvfv(a0, a1, a2);
}

// 0x20062bb0: LogGlGetTexEnviv
void __stdcall LogGlGetTexEnviv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetTexEnviv");
    g_pfn_LogGlGetTexEnviv(a0, a1, a2);
}

// 0x20062be0: LogGlGetTexGendv
void __stdcall LogGlGetTexGendv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetTexGendv");
    g_pfn_LogGlGetTexGendv(a0, a1, a2);
}

// 0x20062c10: LogGlGetTexGenfv
void __stdcall LogGlGetTexGenfv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetTexGenfv");
    g_pfn_LogGlGetTexGenfv(a0, a1, a2);
}

// 0x20062c40: LogGlGetTexGeniv
void __stdcall LogGlGetTexGeniv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetTexGeniv");
    g_pfn_LogGlGetTexGeniv(a0, a1, a2);
}

// 0x20062c70: LogGlGetTexImage
void __stdcall LogGlGetTexImage(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetTexImage");
    g_pfn_LogGlGetTexImage(a0, a1, a2, a3, a4);
}

// 0x20062cb0: LogGlGetTexLevelParameterfv
void __stdcall LogGlGetTexLevelParameterfv(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetTexLevelParameterfv");
    g_pfn_LogGlGetTexLevelParameterfv(a0, a1, a2, a3);
}

// 0x20062cf0: LogGlGetTexLevelParameteriv
void __stdcall LogGlGetTexLevelParameteriv(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetTexLevelParameteriv");
    g_pfn_LogGlGetTexLevelParameteriv(a0, a1, a2, a3);
}

// 0x20062d30: LogGlGetTexParameterfv
void __stdcall LogGlGetTexParameterfv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetTexParameterfv");
    g_pfn_LogGlGetTexParameterfv(a0, a1, a2);
}

// 0x20062d60: LogGlGetTexParameteriv
void __stdcall LogGlGetTexParameteriv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetTexParameteriv");
    g_pfn_LogGlGetTexParameteriv(a0, a1, a2);
}

// 0x20062d90: LogGlHint
void __stdcall LogGlHint(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glHint");
    g_pfn_LogGlHint(a0, a1);
}

// 0x20062dc0: LogGlIndexMask
void __stdcall LogGlIndexMask(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glIndexMask");
    g_pfn_LogGlIndexMask(a0);
}

// 0x20062df0: LogGlIndexPointer
void __stdcall LogGlIndexPointer(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glIndexPointer");
    g_pfn_LogGlIndexPointer(a0, a1, a2);
}

// 0x20062e20: LogGlIndexd
void __stdcall LogGlIndexd(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glIndexd");
    g_pfn_LogGlIndexd(a0, a1);
}

// 0x20062e50: LogGlIndexdv
void __stdcall LogGlIndexdv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glIndexdv");
    g_pfn_LogGlIndexdv(a0);
}

// 0x20062e80: LogGlIndexf
void __stdcall LogGlIndexf(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glIndexf");
    g_pfn_LogGlIndexf(a0);
}

// 0x20062eb0: LogGlIndexfv
void __stdcall LogGlIndexfv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glIndexfv");
    g_pfn_LogGlIndexfv(a0);
}

// 0x20062ee0: LogGlIndexi
void __stdcall LogGlIndexi(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glIndexi");
    g_pfn_LogGlIndexi(a0);
}

// 0x20062f10: LogGlIndexiv
void __stdcall LogGlIndexiv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glIndexiv");
    g_pfn_LogGlIndexiv(a0);
}

// 0x20062f40: LogGlIndexs
void __stdcall LogGlIndexs(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glIndexs");
    g_pfn_LogGlIndexs(a0);
}

// 0x20062f70: LogGlIndexsv
void __stdcall LogGlIndexsv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glIndexsv");
    g_pfn_LogGlIndexsv(a0);
}

// 0x20062fa0: LogGlIndexub
void __stdcall LogGlIndexub(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glIndexub");
    g_pfn_LogGlIndexub(a0);
}

// 0x20062fd0: LogGlIndexubv
void __stdcall LogGlIndexubv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glIndexubv");
    g_pfn_LogGlIndexubv(a0);
}

// 0x20063000: LogGlInitNames
void __stdcall LogGlInitNames() {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glInitNames");
    g_pfn_LogGlInitNames();
}

// 0x20063020: LogGlInterleavedArrays
void __stdcall LogGlInterleavedArrays(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glInterleavedArrays");
    g_pfn_LogGlInterleavedArrays(a0, a1, a2);
}

// 0x20063050: LogGlIsEnabled
unsigned char __stdcall LogGlIsEnabled(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glIsEnabled");
    return g_pfn_LogGlIsEnabled(a0);
}

// 0x20063080: LogGlIsList
unsigned char __stdcall LogGlIsList(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glIsList");
    return g_pfn_LogGlIsList(a0);
}

// 0x200630b0: LogGlIsTexture
unsigned char __stdcall LogGlIsTexture(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glIsTexture");
    return g_pfn_LogGlIsTexture(a0);
}

// 0x200630e0: LogGlLightModelf
void __stdcall LogGlLightModelf(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glLightModelf");
    g_pfn_LogGlLightModelf(a0, a1);
}

// 0x20063110: LogGlLightModelfv
void __stdcall LogGlLightModelfv(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glLightModelfv");
    g_pfn_LogGlLightModelfv(a0, a1);
}

// 0x20063140: LogGlLightModeli
void __stdcall LogGlLightModeli(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glLightModeli");
    g_pfn_LogGlLightModeli(a0, a1);
}

// 0x20063170: LogGlLightModeliv
void __stdcall LogGlLightModeliv(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glLightModeliv");
    g_pfn_LogGlLightModeliv(a0, a1);
}

// 0x200631a0: LogGlLightf
void __stdcall LogGlLightf(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glLightf");
    g_pfn_LogGlLightf(a0, a1, a2);
}

// 0x200631d0: LogGlLightfv
void __stdcall LogGlLightfv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glLightfv");
    g_pfn_LogGlLightfv(a0, a1, a2);
}

// 0x20063200: LogGlLighti
void __stdcall LogGlLighti(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glLighti");
    g_pfn_LogGlLighti(a0, a1, a2);
}

// 0x20063230: LogGlLightiv
void __stdcall LogGlLightiv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glLightiv");
    g_pfn_LogGlLightiv(a0, a1, a2);
}

// 0x20063260: LogGlLineStipple
void __stdcall LogGlLineStipple(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glLineStipple");
    g_pfn_LogGlLineStipple(a0, a1);
}

// 0x20063290: LogGlLineWidth
void __stdcall LogGlLineWidth(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glLineWidth");
    g_pfn_LogGlLineWidth(a0);
}

// 0x200632c0: LogGlListBase
void __stdcall LogGlListBase(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glListBase");
    g_pfn_LogGlListBase(a0);
}

// 0x200632f0: LogGlLoadIdentity
void __stdcall LogGlLoadIdentity() {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glLoadIdentity");
    g_pfn_LogGlLoadIdentity();
}

// 0x20063310: LogGlLoadMatrixd
void __stdcall LogGlLoadMatrixd(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glLoadMatrixd");
    g_pfn_LogGlLoadMatrixd(a0);
}

// 0x20063340: LogGlLoadMatrixf
void __stdcall LogGlLoadMatrixf(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glLoadMatrixf");
    g_pfn_LogGlLoadMatrixf(a0);
}

// 0x20063370: LogGlLoadName
void __stdcall LogGlLoadName(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glLoadName");
    g_pfn_LogGlLoadName(a0);
}

// 0x200633a0: LogGlLogicOp
void __stdcall LogGlLogicOp(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glLogicOp");
    g_pfn_LogGlLogicOp(a0);
}

// 0x200633d0: LogGlMap1d
void __stdcall LogGlMap1d(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glMap1d");
    g_pfn_LogGlMap1d(a0, a1, a2, a3, a4, a5, a6, a7);
}

// 0x20063420: LogGlMap1f
void __stdcall LogGlMap1f(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glMap1f");
    g_pfn_LogGlMap1f(a0, a1, a2, a3, a4, a5);
}

// 0x20063460: LogGlMap2d
void __stdcall LogGlMap2d(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8, unsigned int a9, unsigned int a10, unsigned int a11, unsigned int a12, unsigned int a13) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glMap2d");
    g_pfn_LogGlMap2d(a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13);
}

// 0x200634d0: LogGlMap2f
void __stdcall LogGlMap2f(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8, unsigned int a9) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glMap2f");
    g_pfn_LogGlMap2f(a0, a1, a2, a3, a4, a5, a6, a7, a8, a9);
}

// 0x20063530: LogGlMapGrid1d
void __stdcall LogGlMapGrid1d(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glMapGrid1d");
    g_pfn_LogGlMapGrid1d(a0, a1, a2, a3, a4);
}

// 0x20063570: LogGlMapGrid1f
void __stdcall LogGlMapGrid1f(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glMapGrid1f");
    g_pfn_LogGlMapGrid1f(a0, a1, a2);
}

// 0x200635a0: LogGlMapGrid2d
void __stdcall LogGlMapGrid2d(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8, unsigned int a9) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glMapGrid2d");
    g_pfn_LogGlMapGrid2d(a0, a1, a2, a3, a4, a5, a6, a7, a8, a9);
}

// 0x20063600: LogGlMapGrid2f
void __stdcall LogGlMapGrid2f(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glMapGrid2f");
    g_pfn_LogGlMapGrid2f(a0, a1, a2, a3, a4, a5);
}

// 0x20063640: LogGlMaterialf
void __stdcall LogGlMaterialf(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glMaterialf");
    g_pfn_LogGlMaterialf(a0, a1, a2);
}

// 0x20063670: LogGlMaterialfv
void __stdcall LogGlMaterialfv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glMaterialfv");
    g_pfn_LogGlMaterialfv(a0, a1, a2);
}

// 0x200636a0: LogGlMateriali
void __stdcall LogGlMateriali(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glMateriali");
    g_pfn_LogGlMateriali(a0, a1, a2);
}

// 0x200636d0: LogGlMaterialiv
void __stdcall LogGlMaterialiv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glMaterialiv");
    g_pfn_LogGlMaterialiv(a0, a1, a2);
}

// 0x20063700: LogGlMatrixMode
void __stdcall LogGlMatrixMode(unsigned int mode) {
    const char* sMode;
    switch (mode) {
    case 0x1700: sMode = "GL_MODELVIEW"; break;
    case 0x1701: sMode = "GL_PROJECTION"; break;
    case 0x1702: sMode = "GL_TEXTURE"; break;
    default:     sMode = "Unknown"; break;
    }
    WriteRendererLogIfEnabled(g_pRenderer, "%s %s)\n", "glMatrixMode", sMode);
    g_pfn_LogGlMatrixMode(mode);
}

// 0x20063760: LogGlMultMatrixd
void __stdcall LogGlMultMatrixd(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glMultMatrixd");
    g_pfn_LogGlMultMatrixd(a0);
}

// 0x20063790: LogGlMultMatrixf
void __stdcall LogGlMultMatrixf(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glMultMatrixf");
    g_pfn_LogGlMultMatrixf(a0);
}

// 0x200637c0: FormatGlListModeName
void __stdcall FormatGlListModeName(unsigned int list, int mode) {
    const char* sMode;
    switch (mode) {
    case 0x1300: sMode = "GL_COMPILE"; break;
    case 0x1301: sMode = "GL_COMPILE_AND_EXECUTE"; break;
    default:     sMode = "Unknown"; break;
    }
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%d, %s)\n", "glNewList", list, sMode);
    g_pfn_FormatGlListModeName(list, mode);
}

// 0x20063810: LogGlNormal3b
void __stdcall LogGlNormal3b(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glNormal3b");
    g_pfn_LogGlNormal3b(a0, a1, a2);
}

// 0x20063840: LogGlNormal3bv
void __stdcall LogGlNormal3bv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glNormal3bv");
    g_pfn_LogGlNormal3bv(a0);
}

// 0x20063870: LogGlNormal3d
void __stdcall LogGlNormal3d(double nx, double ny, double nz) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%f, %f, %f)\n", "glNormal3d", nx, ny, nz);
    g_pfn_LogGlNormal3d(nx, ny, nz);
}

// 0x200638d0: LogGlNormal3dv
void __stdcall LogGlNormal3dv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glNormal3dv");
    g_pfn_LogGlNormal3dv(a0);
}

// 0x20063900: LogGlNormal3f
void __stdcall LogGlNormal3f(float nx, float ny, float nz) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%f, %f, %f)\n", "glNormal3f", nx, ny, nz);
    g_pfn_LogGlNormal3f(nx, ny, nz);
}

// 0x20063950: LogGlNormal3fv
void __stdcall LogGlNormal3fv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glNormal3fv");
    g_pfn_LogGlNormal3fv(a0);
}

// 0x20063980: LogGlNormal3i
void __stdcall LogGlNormal3i(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glNormal3i");
    g_pfn_LogGlNormal3i(a0, a1, a2);
}

// 0x200639b0: LogGlNormal3iv
void __stdcall LogGlNormal3iv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glNormal3iv");
    g_pfn_LogGlNormal3iv(a0);
}

// 0x200639e0: LogGlNormal3s
void __stdcall LogGlNormal3s(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glNormal3s");
    g_pfn_LogGlNormal3s(a0, a1, a2);
}

// 0x20063a10: LogGlNormal3sv
void __stdcall LogGlNormal3sv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glNormal3sv");
    g_pfn_LogGlNormal3sv(a0);
}

// 0x20063a40: FormatGlPixelTypeName
void __stdcall FormatGlPixelTypeName(unsigned int type, unsigned int stride, unsigned int ptr) {
    const char* sType;
    switch (type) {
    case 0x1400: sType = "GL_BYTE"; break;
    case 0x1401: sType = "GL_UNSIGNED_BYTE"; break;
    case 0x1402: sType = "GL_SHORT"; break;
    case 0x1403: sType = "GL_UNSIGNED_SHORT"; break;
    case 0x1404: sType = "GL_INT"; break;
    case 0x1405: sType = "GL_UNSIGNED_INT"; break;
    case 0x1406: sType = "GL_FLOAT"; break;
    case 0x140a: sType = "GL_DOUBLE"; break;
    default:     sType = "Unknown"; break;
    }
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%s, %d, MEM)\n", "glNormalPointer", sType, stride);
    g_pfn_FormatGlPixelTypeName(type, stride, ptr);
}

// 0x20063b00: LogGlOrtho
void __stdcall LogGlOrtho(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8, unsigned int a9, unsigned int a10, unsigned int a11) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glOrtho");
    g_pfn_LogGlOrtho(a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11);
}

// 0x20063b60: LogGlPassThrough
void __stdcall LogGlPassThrough(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glPassThrough");
    g_pfn_LogGlPassThrough(a0);
}

// 0x20063b90: LogGlPixelMapfv
void __stdcall LogGlPixelMapfv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glPixelMapfv");
    g_pfn_LogGlPixelMapfv(a0, a1, a2);
}

// 0x20063bc0: LogGlPixelMapuiv
void __stdcall LogGlPixelMapuiv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glPixelMapuiv");
    g_pfn_LogGlPixelMapuiv(a0, a1, a2);
}

// 0x20063bf0: LogGlPixelMapusv
void __stdcall LogGlPixelMapusv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glPixelMapusv");
    g_pfn_LogGlPixelMapusv(a0, a1, a2);
}

// 0x20063c20: LogGlPixelStoref
void __stdcall LogGlPixelStoref(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glPixelStoref");
    g_pfn_LogGlPixelStoref(a0, a1);
}

// 0x20063c50: LogGlPixelStorei
void __stdcall LogGlPixelStorei(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glPixelStorei");
    g_pfn_LogGlPixelStorei(a0, a1);
}

// 0x20063c80: LogGlPixelTransferf
void __stdcall LogGlPixelTransferf(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glPixelTransferf");
    g_pfn_LogGlPixelTransferf(a0, a1);
}

// 0x20063cb0: LogGlPixelTransferi
void __stdcall LogGlPixelTransferi(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glPixelTransferi");
    g_pfn_LogGlPixelTransferi(a0, a1);
}

// 0x20063ce0: LogGlPixelZoom
void __stdcall LogGlPixelZoom(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glPixelZoom");
    g_pfn_LogGlPixelZoom(a0, a1);
}

// 0x20063d10: LogGlPointSize
void __stdcall LogGlPointSize(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glPointSize");
    g_pfn_LogGlPointSize(a0);
}

// 0x20063d40: LogGlPolygonMode
void __stdcall LogGlPolygonMode(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glPolygonMode");
    g_pfn_LogGlPolygonMode(a0, a1);
}

// 0x20063d70: LogGlPolygonOffset
void __stdcall LogGlPolygonOffset(float factor, float units) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%f, %f)\n", "glPolygonOffset", factor, units);
    g_pfn_LogGlPolygonOffset(factor, units);
}

// 0x20063db0: LogGlPolygonStipple
void __stdcall LogGlPolygonStipple(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glPolygonStipple");
    g_pfn_LogGlPolygonStipple(a0);
}

// 0x20063de0: LogGlPopAttrib
void __stdcall LogGlPopAttrib() {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glPopAttrib");
    g_pfn_LogGlPopAttrib();
}

// 0x20063e00: LogGlPopClientAttrib
void __stdcall LogGlPopClientAttrib() {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glPopClientAttrib");
    g_pfn_LogGlPopClientAttrib();
}

// 0x20063e20: LogGlPopMatrix
void __stdcall LogGlPopMatrix() {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glPopMatrix");
    g_pfn_LogGlPopMatrix();
}

// 0x20063e40: LogGlPopName
void __stdcall LogGlPopName() {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glPopName");
    g_pfn_LogGlPopName();
}

// 0x20063e60: LogGlPrioritizeTextures
void __stdcall LogGlPrioritizeTextures(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glPrioritizeTextures");
    g_pfn_LogGlPrioritizeTextures(a0, a1, a2);
}

// 0x20063e90: LogGlPushAttrib
void __stdcall LogGlPushAttrib(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glPushAttrib");
    g_pfn_LogGlPushAttrib(a0);
}

// 0x20063ec0: LogGlPushClientAttrib
void __stdcall LogGlPushClientAttrib(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glPushClientAttrib");
    g_pfn_LogGlPushClientAttrib(a0);
}

// 0x20063ef0: LogGlPushMatrix
void __stdcall LogGlPushMatrix() {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glPushMatrix");
    g_pfn_LogGlPushMatrix();
}

// 0x20063f10: LogGlPushName
void __stdcall LogGlPushName(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glPushName");
    g_pfn_LogGlPushName(a0);
}

// 0x20063f40: LogGlRasterPos2d
void __stdcall LogGlRasterPos2d(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRasterPos2d");
    g_pfn_LogGlRasterPos2d(a0, a1, a2, a3);
}

// 0x20063f80: LogGlRasterPos2dv
void __stdcall LogGlRasterPos2dv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRasterPos2dv");
    g_pfn_LogGlRasterPos2dv(a0);
}

// 0x20063fb0: LogGlRasterPos2f
void __stdcall LogGlRasterPos2f(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRasterPos2f");
    g_pfn_LogGlRasterPos2f(a0, a1);
}

// 0x20063fe0: LogGlRasterPos2fv
void __stdcall LogGlRasterPos2fv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRasterPos2fv");
    g_pfn_LogGlRasterPos2fv(a0);
}

// 0x20064010: LogGlRasterPos2i
void __stdcall LogGlRasterPos2i(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRasterPos2i");
    g_pfn_LogGlRasterPos2i(a0, a1);
}

// 0x20064040: LogGlRasterPos2iv
void __stdcall LogGlRasterPos2iv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRasterPos2iv");
    g_pfn_LogGlRasterPos2iv(a0);
}

// 0x20064070: LogGlRasterPos2s
void __stdcall LogGlRasterPos2s(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRasterPos2s");
    g_pfn_LogGlRasterPos2s(a0, a1);
}

// 0x200640a0: LogGlRasterPos2sv
void __stdcall LogGlRasterPos2sv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRasterPos2sv");
    g_pfn_LogGlRasterPos2sv(a0);
}

// 0x200640d0: LogGlRasterPos3d
void __stdcall LogGlRasterPos3d(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRasterPos3d");
    g_pfn_LogGlRasterPos3d(a0, a1, a2, a3, a4, a5);
}

// 0x20064110: LogGlRasterPos3dv
void __stdcall LogGlRasterPos3dv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRasterPos3dv");
    g_pfn_LogGlRasterPos3dv(a0);
}

// 0x20064140: LogGlRasterPos3f
void __stdcall LogGlRasterPos3f(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRasterPos3f");
    g_pfn_LogGlRasterPos3f(a0, a1, a2);
}

// 0x20064170: LogGlRasterPos3fv
void __stdcall LogGlRasterPos3fv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRasterPos3fv");
    g_pfn_LogGlRasterPos3fv(a0);
}

// 0x200641a0: LogGlRasterPos3i
void __stdcall LogGlRasterPos3i(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRasterPos3i");
    g_pfn_LogGlRasterPos3i(a0, a1, a2);
}

// 0x200641d0: LogGlRasterPos3iv
void __stdcall LogGlRasterPos3iv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRasterPos3iv");
    g_pfn_LogGlRasterPos3iv(a0);
}

// 0x20064200: LogGlRasterPos3s
void __stdcall LogGlRasterPos3s(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRasterPos3s");
    g_pfn_LogGlRasterPos3s(a0, a1, a2);
}

// 0x20064230: LogGlRasterPos3sv
void __stdcall LogGlRasterPos3sv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRasterPos3sv");
    g_pfn_LogGlRasterPos3sv(a0);
}

// 0x20064260: LogGlRasterPos4d
void __stdcall LogGlRasterPos4d(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRasterPos4d");
    g_pfn_LogGlRasterPos4d(a0, a1, a2, a3, a4, a5, a6, a7);
}

// 0x200642b0: LogGlRasterPos4dv
void __stdcall LogGlRasterPos4dv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRasterPos4dv");
    g_pfn_LogGlRasterPos4dv(a0);
}

// 0x200642e0: LogGlRasterPos4f
void __stdcall LogGlRasterPos4f(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRasterPos4f");
    g_pfn_LogGlRasterPos4f(a0, a1, a2, a3);
}

// 0x20064320: LogGlRasterPos4fv
void __stdcall LogGlRasterPos4fv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRasterPos4fv");
    g_pfn_LogGlRasterPos4fv(a0);
}

// 0x20064350: LogGlRasterPos4i
void __stdcall LogGlRasterPos4i(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRasterPos4i");
    g_pfn_LogGlRasterPos4i(a0, a1, a2, a3);
}

// 0x20064390: LogGlRasterPos4iv
void __stdcall LogGlRasterPos4iv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRasterPos4iv");
    g_pfn_LogGlRasterPos4iv(a0);
}

// 0x200643c0: LogGlRasterPos4s
void __stdcall LogGlRasterPos4s(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRasterPos4s");
    g_pfn_LogGlRasterPos4s(a0, a1, a2, a3);
}

// 0x20064400: LogGlRasterPos4sv
void __stdcall LogGlRasterPos4sv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRasterPos4sv");
    g_pfn_LogGlRasterPos4sv(a0);
}

// 0x20064430: LogGlReadBuffer
void __stdcall LogGlReadBuffer(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glReadBuffer");
    g_pfn_LogGlReadBuffer(a0);
}

// 0x20064460: LogGlReadPixels
void __stdcall LogGlReadPixels(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glReadPixels");
    g_pfn_LogGlReadPixels(a0, a1, a2, a3, a4, a5, a6);
}

// 0x200644b0: LogGlRectd
void __stdcall LogGlRectd(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRectd");
    g_pfn_LogGlRectd(a0, a1, a2, a3, a4, a5, a6, a7);
}

// 0x20064500: LogGlRectdv
void __stdcall LogGlRectdv(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRectdv");
    g_pfn_LogGlRectdv(a0, a1);
}

// 0x20064530: LogGlRectf
void __stdcall LogGlRectf(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRectf");
    g_pfn_LogGlRectf(a0, a1, a2, a3);
}

// 0x20064570: LogGlRectfv
void __stdcall LogGlRectfv(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRectfv");
    g_pfn_LogGlRectfv(a0, a1);
}

// 0x200645a0: LogGlRecti
void __stdcall LogGlRecti(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRecti");
    g_pfn_LogGlRecti(a0, a1, a2, a3);
}

// 0x200645e0: LogGlRectiv
void __stdcall LogGlRectiv(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRectiv");
    g_pfn_LogGlRectiv(a0, a1);
}

// 0x20064610: LogGlRects
void __stdcall LogGlRects(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRects");
    g_pfn_LogGlRects(a0, a1, a2, a3);
}

// 0x20064650: LogGlRectsv
void __stdcall LogGlRectsv(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRectsv");
    g_pfn_LogGlRectsv(a0, a1);
}

// 0x20064680: LogGlRenderMode
int __stdcall LogGlRenderMode(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRenderMode");
    return g_pfn_LogGlRenderMode(a0);
}

// 0x200646b0: LogGlRotated
void __stdcall LogGlRotated(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRotated");
    g_pfn_LogGlRotated(a0, a1, a2, a3, a4, a5, a6, a7);
}

// 0x20064700: LogGlRotatef
void __stdcall LogGlRotatef(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRotatef");
    g_pfn_LogGlRotatef(a0, a1, a2, a3);
}

// 0x20064740: LogGlScaled
void __stdcall LogGlScaled(double x, double y, double z) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%f, %f, %f)\n", "glScaled", x, y, z);
    g_pfn_LogGlScaled(x, y, z);
}

// 0x200647a0: LogGlScalef
void __stdcall LogGlScalef(float x, float y, float z) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%f, %f, %f)\n", "glScalef", x, y, z);
    g_pfn_LogGlScalef(x, y, z);
}

// 0x200647f0: LogGlScissor
void __stdcall LogGlScissor(int x, int y, int width, int height) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%d, %d, %d, %d)\n", "glScissor", x, y, width, height);
    g_pfn_LogGlScissor(x, y, width, height);
}

// 0x20064840: LogGlSelectBuffer
void __stdcall LogGlSelectBuffer(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glSelectBuffer");
    g_pfn_LogGlSelectBuffer(a0, a1);
}

// 0x20064870: LogGlShadeModel
void __stdcall LogGlShadeModel(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glShadeModel");
    g_pfn_LogGlShadeModel(a0);
}

// 0x200648a0: LogGlStencilFunc
void __stdcall LogGlStencilFunc(unsigned int func, int ref, unsigned int mask) {
    const char* sFunc;
    switch (func) {
    case 0x200: sFunc = "GL_NEVER"; break;
    case 0x201: sFunc = "GL_LESS"; break;
    case 0x202: sFunc = "GL_EQUAL"; break;
    case 0x203: sFunc = "GL_LEQUAL"; break;
    case 0x204: sFunc = "GL_GREATER"; break;
    case 0x205: sFunc = "GL_NOTEQUAL"; break;
    case 0x206: sFunc = "GL_GEQUAL"; break;
    case 0x207: sFunc = "GL_ALWAYS"; break;
    default:    sFunc = "Unknown"; break;
    }
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%s, %d, 0x%x)\n", "glStencilFunc", sFunc, ref, mask);
    g_pfn_LogGlStencilFunc(func, ref, mask);
}

// 0x20064950: LogGlStencilMask
void __stdcall LogGlStencilMask(unsigned int mask) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (0x%x)\n", "glStencilMask", mask);
    g_pfn_LogGlStencilMask(mask);
}

// 0x20064980: LogGlStencilOp
void __stdcall LogGlStencilOp(unsigned int fail, unsigned int zfail, unsigned int zpass) {
    const char* sFail;
    const char* sZfail;
    const char* sZpass;
    switch (zpass) {
    case 0:      sZpass = "GL_ZERO"; break;
    case 0x1e00: sZpass = "GL_KEEP"; break;
    case 0x1e01: sZpass = "GL_REPLACE"; break;
    case 0x1e02: sZpass = "GL_INCR"; break;
    case 0x1e03: sZpass = "GL_DECR"; break;
    default:     sZpass = "Unknown"; break;
    }
    switch (zfail) {
    case 0:      sZfail = "GL_ZERO"; break;
    case 0x1e00: sZfail = "GL_KEEP"; break;
    case 0x1e01: sZfail = "GL_REPLACE"; break;
    case 0x1e02: sZfail = "GL_INCR"; break;
    case 0x1e03: sZfail = "GL_DECR"; break;
    default:     sZfail = "Unknown"; break;
    }
    switch (fail) {
    case 0:      sFail = "GL_ZERO"; break;
    case 0x1e00: sFail = "GL_KEEP"; break;
    case 0x1e01: sFail = "GL_REPLACE"; break;
    case 0x1e02: sFail = "GL_INCR"; break;
    case 0x1e03: sFail = "GL_DECR"; break;
    default:     sFail = "Unknown"; break;
    }
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%s, %s, %s)\n", "glStencilOp", sFail, sZfail, sZpass);
    g_pfn_LogGlStencilOp(fail, zfail, zpass);
}

// 0x20064aa0: LogGlTexCoord1d
void __stdcall LogGlTexCoord1d(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord1d");
    g_pfn_LogGlTexCoord1d(a0, a1);
}

// 0x20064ad0: LogGlTexCoord1dv
void __stdcall LogGlTexCoord1dv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord1dv");
    g_pfn_LogGlTexCoord1dv(a0);
}

// 0x20064b00: LogGlTexCoord1f
void __stdcall LogGlTexCoord1f(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord1f");
    g_pfn_LogGlTexCoord1f(a0);
}

// 0x20064b30: LogGlTexCoord1fv
void __stdcall LogGlTexCoord1fv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord1fv");
    g_pfn_LogGlTexCoord1fv(a0);
}

// 0x20064b60: LogGlTexCoord1i
void __stdcall LogGlTexCoord1i(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord1i");
    g_pfn_LogGlTexCoord1i(a0);
}

// 0x20064b90: LogGlTexCoord1iv
void __stdcall LogGlTexCoord1iv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord1iv");
    g_pfn_LogGlTexCoord1iv(a0);
}

// 0x20064bc0: LogGlTexCoord1s
void __stdcall LogGlTexCoord1s(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord1s");
    g_pfn_LogGlTexCoord1s(a0);
}

// 0x20064bf0: LogGlTexCoord1sv
void __stdcall LogGlTexCoord1sv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord1sv");
    g_pfn_LogGlTexCoord1sv(a0);
}

// 0x20064c20: LogGlTexCoord2d
void __stdcall LogGlTexCoord2d(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord2d");
    g_pfn_LogGlTexCoord2d(a0, a1, a2, a3);
}

// 0x20064c60: LogGlTexCoord2dv
void __stdcall LogGlTexCoord2dv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord2dv");
    g_pfn_LogGlTexCoord2dv(a0);
}

// 0x20064c90: LogGlTexCoord2f
void __stdcall LogGlTexCoord2f(float s, float t) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%f, %f)\n", "glTexCoord2f", s, t);
    g_pfn_LogGlTexCoord2f(s, t);
}

// 0x20064cd0: LogGlTexCoord2fv
void __stdcall LogGlTexCoord2fv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord2fv");
    g_pfn_LogGlTexCoord2fv(a0);
}

// 0x20064d00: LogGlTexCoord2i
void __stdcall LogGlTexCoord2i(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord2i");
    g_pfn_LogGlTexCoord2i(a0, a1);
}

// 0x20064d30: LogGlTexCoord2iv
void __stdcall LogGlTexCoord2iv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord2iv");
    g_pfn_LogGlTexCoord2iv(a0);
}

// 0x20064d60: LogGlTexCoord2s
void __stdcall LogGlTexCoord2s(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord2s");
    g_pfn_LogGlTexCoord2s(a0, a1);
}

// 0x20064d90: LogGlTexCoord2sv
void __stdcall LogGlTexCoord2sv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord2sv");
    g_pfn_LogGlTexCoord2sv(a0);
}

// 0x20064dc0: LogGlTexCoord3d
void __stdcall LogGlTexCoord3d(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord3d");
    g_pfn_LogGlTexCoord3d(a0, a1, a2, a3, a4, a5);
}

// 0x20064e00: LogGlTexCoord3dv
void __stdcall LogGlTexCoord3dv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord3dv");
    g_pfn_LogGlTexCoord3dv(a0);
}

// 0x20064e30: LogGlTexCoord3f
void __stdcall LogGlTexCoord3f(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord3f");
    g_pfn_LogGlTexCoord3f(a0, a1, a2);
}

// 0x20064e60: LogGlTexCoord3fv
void __stdcall LogGlTexCoord3fv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord3fv");
    g_pfn_LogGlTexCoord3fv(a0);
}

// 0x20064e90: LogGlTexCoord3i
void __stdcall LogGlTexCoord3i(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord3i");
    g_pfn_LogGlTexCoord3i(a0, a1, a2);
}

// 0x20064ec0: LogGlTexCoord3iv
void __stdcall LogGlTexCoord3iv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord3iv");
    g_pfn_LogGlTexCoord3iv(a0);
}

// 0x20064ef0: LogGlTexCoord3s
void __stdcall LogGlTexCoord3s(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord3s");
    g_pfn_LogGlTexCoord3s(a0, a1, a2);
}

// 0x20064f20: LogGlTexCoord3sv
void __stdcall LogGlTexCoord3sv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord3sv");
    g_pfn_LogGlTexCoord3sv(a0);
}

// 0x20064f50: LogGlTexCoord4d
void __stdcall LogGlTexCoord4d(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord4d");
    g_pfn_LogGlTexCoord4d(a0, a1, a2, a3, a4, a5, a6, a7);
}

// 0x20064fa0: LogGlTexCoord4dv
void __stdcall LogGlTexCoord4dv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord4dv");
    g_pfn_LogGlTexCoord4dv(a0);
}

// 0x20064fd0: LogGlTexCoord4f
void __stdcall LogGlTexCoord4f(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord4f");
    g_pfn_LogGlTexCoord4f(a0, a1, a2, a3);
}

// 0x20065010: LogGlTexCoord4fv
void __stdcall LogGlTexCoord4fv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord4fv");
    g_pfn_LogGlTexCoord4fv(a0);
}

// 0x20065040: LogGlTexCoord4i
void __stdcall LogGlTexCoord4i(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord4i");
    g_pfn_LogGlTexCoord4i(a0, a1, a2, a3);
}

// 0x20065080: LogGlTexCoord4iv
void __stdcall LogGlTexCoord4iv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord4iv");
    g_pfn_LogGlTexCoord4iv(a0);
}

// 0x200650b0: LogGlTexCoord4s
void __stdcall LogGlTexCoord4s(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord4s");
    g_pfn_LogGlTexCoord4s(a0, a1, a2, a3);
}

// 0x200650f0: LogGlTexCoord4sv
void __stdcall LogGlTexCoord4sv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexCoord4sv");
    g_pfn_LogGlTexCoord4sv(a0);
}

// 0x20065120: LogGlTexCoordPointer
void __stdcall LogGlTexCoordPointer(int size, unsigned int type, int stride, void* ptr) {
    const char* sType;
    switch (type) {
    case 0x1400: sType = "GL_BYTE"; break;
    case 0x1401: sType = "GL_UNSIGNED_BYTE"; break;
    case 0x1402: sType = "GL_SHORT"; break;
    case 0x1403: sType = "GL_UNSIGNED_SHORT"; break;
    case 0x1404: sType = "GL_INT"; break;
    case 0x1405: sType = "GL_UNSIGNED_INT"; break;
    case 0x1406: sType = "GL_FLOAT"; break;
    case 0x140a: sType = "GL_DOUBLE"; break;
    default:     sType = "Unknown"; break;
    }
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%d, %s, %d, MEM)\n", "glTexCoordPointer", size, sType, stride);
    g_pfn_LogGlTexCoordPointer(size, type, stride, ptr);
}

// 0x200651e0: LogGlTexEnvf
void __stdcall LogGlTexEnvf(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexEnvf");
    g_pfn_LogGlTexEnvf(a0, a1, a2);
}

// 0x20065210: LogGlTexEnvfv
void __stdcall LogGlTexEnvfv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexEnvfv");
    g_pfn_LogGlTexEnvfv(a0, a1, a2);
}

// 0x20065240: LogGlTexEnvi
void __stdcall LogGlTexEnvi(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexEnvi");
    g_pfn_LogGlTexEnvi(a0, a1, a2);
}

// 0x20065270: LogGlTexEnviv
void __stdcall LogGlTexEnviv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexEnviv");
    g_pfn_LogGlTexEnviv(a0, a1, a2);
}

// 0x200652a0: LogGlTexGend
void __stdcall LogGlTexGend(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexGend");
    g_pfn_LogGlTexGend(a0, a1, a2, a3);
}

// 0x200652e0: LogGlTexGendv
void __stdcall LogGlTexGendv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexGendv");
    g_pfn_LogGlTexGendv(a0, a1, a2);
}

// 0x20065310: LogGlTexGenf
void __stdcall LogGlTexGenf(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexGenf");
    g_pfn_LogGlTexGenf(a0, a1, a2);
}

// 0x20065340: LogGlTexGenfv
void __stdcall LogGlTexGenfv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexGenfv");
    g_pfn_LogGlTexGenfv(a0, a1, a2);
}

// 0x20065370: LogGlTexGeni
void __stdcall LogGlTexGeni(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexGeni");
    g_pfn_LogGlTexGeni(a0, a1, a2);
}

// 0x200653a0: LogGlTexGeniv
void __stdcall LogGlTexGeniv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexGeniv");
    g_pfn_LogGlTexGeniv(a0, a1, a2);
}

// 0x200653d0: LogGlTexImage1D
void __stdcall LogGlTexImage1D(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexImage1D");
    g_pfn_LogGlTexImage1D(a0, a1, a2, a3, a4, a5, a6, a7);
}

// 0x20065420: LogGlTexImage2D
void __stdcall LogGlTexImage2D(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexImage2D");
    g_pfn_LogGlTexImage2D(a0, a1, a2, a3, a4, a5, a6, a7, a8);
}

// 0x20065470: LogGlTexParameterf
void __stdcall LogGlTexParameterf(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexParameterf");
    g_pfn_LogGlTexParameterf(a0, a1, a2);
}

// 0x200654a0: LogGlTexParameterfv
void __stdcall LogGlTexParameterfv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexParameterfv");
    g_pfn_LogGlTexParameterfv(a0, a1, a2);
}

// 0x200654d0: LogGlTexParameteri
void __stdcall LogGlTexParameteri(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexParameteri");
    g_pfn_LogGlTexParameteri(a0, a1, a2);
}

// 0x20065500: LogGlTexParameteriv
void __stdcall LogGlTexParameteriv(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexParameteriv");
    g_pfn_LogGlTexParameteriv(a0, a1, a2);
}

// 0x20065530: LogGlTexSubImage1D
void __stdcall LogGlTexSubImage1D(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexSubImage1D");
    g_pfn_LogGlTexSubImage1D(a0, a1, a2, a3, a4, a5, a6);
}

// 0x20065580: LogGlTexSubImage2D
void __stdcall LogGlTexSubImage2D(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTexSubImage2D");
    g_pfn_LogGlTexSubImage2D(a0, a1, a2, a3, a4, a5, a6, a7, a8);
}

// 0x200655d0: LogGlTranslated
void __stdcall LogGlTranslated(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTranslated");
    g_pfn_LogGlTranslated(a0, a1, a2, a3, a4, a5);
}

// 0x20065610: LogGlTranslatef
void __stdcall LogGlTranslatef(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTranslatef");
    g_pfn_LogGlTranslatef(a0, a1, a2);
}

// 0x20065640: LogGlVertex2d
void __stdcall LogGlVertex2d(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertex2d");
    g_pfn_LogGlVertex2d(a0, a1, a2, a3);
}

// 0x20065680: LogGlVertex2dv
void __stdcall LogGlVertex2dv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertex2dv");
    g_pfn_LogGlVertex2dv(a0);
}

// 0x200656b0: LogGlVertex2f
void __stdcall LogGlVertex2f(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertex2f");
    g_pfn_LogGlVertex2f(a0, a1);
}

// 0x200656e0: LogGlVertex2fv
void __stdcall LogGlVertex2fv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertex2fv");
    g_pfn_LogGlVertex2fv(a0);
}

// 0x20065710: LogGlVertex2i
void __stdcall LogGlVertex2i(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertex2i");
    g_pfn_LogGlVertex2i(a0, a1);
}

// 0x20065740: LogGlVertex2iv
void __stdcall LogGlVertex2iv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertex2iv");
    g_pfn_LogGlVertex2iv(a0);
}

// 0x20065770: LogGlVertex2s
void __stdcall LogGlVertex2s(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertex2s");
    g_pfn_LogGlVertex2s(a0, a1);
}

// 0x200657a0: LogGlVertex2sv
void __stdcall LogGlVertex2sv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertex2sv");
    g_pfn_LogGlVertex2sv(a0);
}

// 0x200657d0: LogGlVertex3d
void __stdcall LogGlVertex3d(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertex3d");
    g_pfn_LogGlVertex3d(a0, a1, a2, a3, a4, a5);
}

// 0x20065810: LogGlVertex3dv
void __stdcall LogGlVertex3dv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertex3dv");
    g_pfn_LogGlVertex3dv(a0);
}

// 0x20065840: LogGlVertex3f
void __stdcall LogGlVertex3f(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertex3f");
    g_pfn_LogGlVertex3f(a0, a1, a2);
}

// 0x20065870: LogGlVertex3fv
void __stdcall LogGlVertex3fv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertex3fv");
    g_pfn_LogGlVertex3fv(a0);
}

// 0x200658a0: LogGlVertex3i
void __stdcall LogGlVertex3i(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertex3i");
    g_pfn_LogGlVertex3i(a0, a1, a2);
}

// 0x200658d0: LogGlVertex3iv
void __stdcall LogGlVertex3iv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertex3iv");
    g_pfn_LogGlVertex3iv(a0);
}

// 0x20065900: LogGlVertex3s
void __stdcall LogGlVertex3s(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertex3s");
    g_pfn_LogGlVertex3s(a0, a1, a2);
}

// 0x20065930: LogGlVertex3sv
void __stdcall LogGlVertex3sv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertex3sv");
    g_pfn_LogGlVertex3sv(a0);
}

// 0x20065960: LogGlVertex4d
void __stdcall LogGlVertex4d(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertex4d");
    g_pfn_LogGlVertex4d(a0, a1, a2, a3, a4, a5, a6, a7);
}

// 0x200659b0: LogGlVertex4dv
void __stdcall LogGlVertex4dv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertex4dv");
    g_pfn_LogGlVertex4dv(a0);
}

// 0x200659e0: LogGlVertex4f
void __stdcall LogGlVertex4f(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertex4f");
    g_pfn_LogGlVertex4f(a0, a1, a2, a3);
}

// 0x20065a20: LogGlVertex4fv
void __stdcall LogGlVertex4fv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertex4fv");
    g_pfn_LogGlVertex4fv(a0);
}

// 0x20065a50: LogGlVertex4i
void __stdcall LogGlVertex4i(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertex4i");
    g_pfn_LogGlVertex4i(a0, a1, a2, a3);
}

// 0x20065a90: LogGlVertex4iv
void __stdcall LogGlVertex4iv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertex4iv");
    g_pfn_LogGlVertex4iv(a0);
}

// 0x20065ac0: LogGlVertex4s
void __stdcall LogGlVertex4s(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertex4s");
    g_pfn_LogGlVertex4s(a0, a1, a2, a3);
}

// 0x20065b00: LogGlVertex4sv
void __stdcall LogGlVertex4sv(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertex4sv");
    g_pfn_LogGlVertex4sv(a0);
}

// 0x20065b30: LogGlVertexPointer
void __stdcall LogGlVertexPointer(int size, unsigned int type, int stride, void* ptr) {
    const char* sType;
    switch (type) {
    case 0x1400: sType = "GL_BYTE"; break;
    case 0x1401: sType = "GL_UNSIGNED_BYTE"; break;
    case 0x1402: sType = "GL_SHORT"; break;
    case 0x1403: sType = "GL_UNSIGNED_SHORT"; break;
    case 0x1404: sType = "GL_INT"; break;
    case 0x1405: sType = "GL_UNSIGNED_INT"; break;
    case 0x1406: sType = "GL_FLOAT"; break;
    case 0x140a: sType = "GL_DOUBLE"; break;
    default:     sType = "Unknown"; break;
    }
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%d, %s, %d, MEM)\n", "glVertexPointer", size, sType, stride);
    g_pfn_LogGlVertexPointer(size, type, stride, ptr);
}

// 0x20065bf0: LogGlViewport
void __stdcall LogGlViewport(int x, int y, int width, int height) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%d, %d, %d, %d)\n", "glViewport", x, y, width, height);
    g_pfn_LogGlViewport(x, y, width, height);
}

// 0x20065c40: LogWglCopyContext
int __stdcall LogWglCopyContext(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglCopyContext");
    return g_pfn_LogWglCopyContext(a0, a1, a2);
}

// 0x20065c70: LogWglCreateContext
void* __stdcall LogWglCreateContext(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglCreateContext");
    return g_pfn_LogWglCreateContext(a0);
}

// 0x20065ca0: LogWglCreateLayerContext
void* __stdcall LogWglCreateLayerContext(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglCreateLayerContext");
    return g_pfn_LogWglCreateLayerContext(a0);
}

// 0x20065cd0: LogWglDeleteContext
int __stdcall LogWglDeleteContext(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglDeleteContext");
    return g_pfn_LogWglDeleteContext(a0);
}

// 0x20065d00: LogWglGetCurrentContext
void* __stdcall LogWglGetCurrentContext() {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglGetCurrentContext");
    return g_pfn_LogWglGetCurrentContext();
}

// 0x20065d20: LogWglGetCurrentDC
void* __stdcall LogWglGetCurrentDC() {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglGetCurrentDC");
    return g_pfn_LogWglGetCurrentDC();
}

// 0x20065d40: LogWglGetProcAddress
void* __stdcall LogWglGetProcAddress(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglGetProcAddress");
    return g_pfn_LogWglGetProcAddress(a0);
}

// 0x20065d70: LogWglMakeCurrent
int __stdcall LogWglMakeCurrent(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglMakeCurrent");
    return g_pfn_LogWglMakeCurrent(a0, a1);
}

// 0x20065da0: LogWglShareLists
int __stdcall LogWglShareLists(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglShareLists");
    return g_pfn_LogWglShareLists(a0, a1);
}

// 0x20065dd0: LogWglChoosePixelFormat
int __stdcall LogWglChoosePixelFormat(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglChoosePixelFormat");
    return g_pfn_LogWglChoosePixelFormat(a0, a1);
}

// 0x20065e00: LogWglDescribePixelFormat
int __stdcall LogWglDescribePixelFormat(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglDescribePixelFormat");
    return g_pfn_LogWglDescribePixelFormat(a0, a1, a2, a3);
}

// 0x20065e40: LogWglSetPixelFormat
int __stdcall LogWglSetPixelFormat(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglSetPixelFormat");
    return g_pfn_LogWglSetPixelFormat(a0, a1, a2);
}

// 0x20065e70: LogWglSwapBuffers
int __stdcall LogWglSwapBuffers(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglSwapBuffers");
    return g_pfn_LogWglSwapBuffers(a0);
}

// 0x20065ea0: LogWglChoosePixelFormat_20065ea0
int __stdcall LogWglChoosePixelFormat_20065ea0(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "ChoosePixelFormat");
    return g_pfn_LogWglChoosePixelFormat_20065ea0(a0, a1);
}

// 0x20065ed0: LogWglDescribePixelFormat_20065ed0
int __stdcall LogWglDescribePixelFormat_20065ed0(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "DescribePixelFormat");
    return g_pfn_LogWglDescribePixelFormat_20065ed0(a0, a1, a2, a3);
}

// 0x20065f10: LogWglGetPixelFormat
int __stdcall LogWglGetPixelFormat(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "GetPixelFormat");
    return g_pfn_LogWglGetPixelFormat(a0);
}

// 0x20065f40: LogWglSetPixelFormat_20065f40
int __stdcall LogWglSetPixelFormat_20065f40(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "SetPixelFormat");
    return g_pfn_LogWglSetPixelFormat_20065f40(a0, a1, a2);
}

// 0x20065f70: LogWglSwapBuffers_20065f70
int __stdcall LogWglSwapBuffers_20065f70(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "SwapBuffers");
    return g_pfn_LogWglSwapBuffers_20065f70(a0);
}

// 0x20065fa0: LogGlColorTableEXT
void __stdcall LogGlColorTableEXT(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColorTableEXT");
    g_pfn_LogGlColorTableEXT(a0, a1, a2, a3, a4, a5);
}

// 0x20065fe0: LogGlColorSubTableEXT
void __stdcall LogGlColorSubTableEXT(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glColorSubTableEXT");
    g_pfn_LogGlColorSubTableEXT(a0, a1, a2, a3, a4, a5);
}

// 0x20066020: LogGlGetColorTableEXT
void __stdcall LogGlGetColorTableEXT(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetColorTableEXT");
    g_pfn_LogGlGetColorTableEXT(a0, a1, a2, a3);
}

// 0x20066060: LogGlGetColorTableParameterivEXT
void __stdcall LogGlGetColorTableParameterivEXT(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetColorTableParameterivEXT");
    g_pfn_LogGlGetColorTableParameterivEXT(a0, a1, a2);
}

// 0x20066090: LogGlGetColorTableParameterfvEXT
void __stdcall LogGlGetColorTableParameterfvEXT(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetColorTableParameterfvEXT");
    g_pfn_LogGlGetColorTableParameterfvEXT(a0, a1, a2);
}

// 0x200660c0: LogGlCompressedTexImage3DARB
void __stdcall LogGlCompressedTexImage3DARB(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glCompressedTexImage3DARB");
    g_pfn_LogGlCompressedTexImage3DARB(a0, a1, a2, a3, a4, a5, a6, a7, a8);
}

// 0x20066110: LogGlCompressedTexImage2DARB
void __stdcall LogGlCompressedTexImage2DARB(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glCompressedTexImage2DARB");
    g_pfn_LogGlCompressedTexImage2DARB(a0, a1, a2, a3, a4, a5, a6, a7);
}

// 0x20066160: LogGlCompressedTexImage1DARB
void __stdcall LogGlCompressedTexImage1DARB(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glCompressedTexImage1DARB");
    g_pfn_LogGlCompressedTexImage1DARB(a0, a1, a2, a3, a4, a5, a6);
}

// 0x200661b0: LogGlCompressedTexSubImage3DARB
void __stdcall LogGlCompressedTexSubImage3DARB(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8, unsigned int a9, unsigned int a10) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glCompressedTexSubImage3DARB");
    g_pfn_LogGlCompressedTexSubImage3DARB(a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10);
}

// 0x20066210: LogGlCompressedTexSubImage2DARB
void __stdcall LogGlCompressedTexSubImage2DARB(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glCompressedTexSubImage2DARB");
    g_pfn_LogGlCompressedTexSubImage2DARB(a0, a1, a2, a3, a4, a5, a6, a7, a8);
}

// 0x20066260: LogGlCompressedTexSubImage1DARB
void __stdcall LogGlCompressedTexSubImage1DARB(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glCompressedTexSubImage1DARB");
    g_pfn_LogGlCompressedTexSubImage1DARB(a0, a1, a2, a3, a4, a5, a6);
}

// 0x200662b0: LogGlGetCompressedTexImageARB
void __stdcall LogGlGetCompressedTexImageARB(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetCompressedTexImageARB");
    g_pfn_LogGlGetCompressedTexImageARB(a0, a1, a2);
}

// 0x200662e0: LogGlLockArraysEXT
void __stdcall LogGlLockArraysEXT(int first, int count) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%d, %d)\n", "glLockArraysEXT", first, count);
    g_pfn_LogGlLockArraysEXT(first, count);
}

// 0x20066320: LogGlUnlockArraysEXT
void __stdcall LogGlUnlockArraysEXT() {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glUnlockArraysEXT");
    g_pfn_LogGlUnlockArraysEXT();
}

// 0x20066340: LogWglSwapIntervalEXT
int __stdcall LogWglSwapIntervalEXT(int interval) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%d)\n", "wglSwapIntervalEXT", interval);
    return g_pfn_LogWglSwapIntervalEXT(interval);
}

// 0x20066370: LogGlMultiTexCoord1fARB
void __stdcall LogGlMultiTexCoord1fARB(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glMultiTexCoord1fARB");
    g_pfn_LogGlMultiTexCoord1fARB(a0, a1);
}

// 0x200663a0: LogGlMultiTexCoord2fARB
void __stdcall LogGlMultiTexCoord2fARB(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glMultiTexCoord2fARB");
    g_pfn_LogGlMultiTexCoord2fARB(a0, a1, a2);
}

// 0x200663d0: LogGlMultiTexCoord3fARB
void __stdcall LogGlMultiTexCoord3fARB(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glMultiTexCoord3fARB");
    g_pfn_LogGlMultiTexCoord3fARB(a0, a1, a2, a3);
}

// 0x20066410: LogGlMultiTexCoord4fARB
void __stdcall LogGlMultiTexCoord4fARB(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glMultiTexCoord4fARB");
    g_pfn_LogGlMultiTexCoord4fARB(a0, a1, a2, a3, a4);
}

// 0x20066450: LogGlMultiTexCoord1fvARB
void __stdcall LogGlMultiTexCoord1fvARB(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glMultiTexCoord1fvARB");
    g_pfn_LogGlMultiTexCoord1fvARB(a0, a1);
}

// 0x20066480: LogGlMultiTexCoord2fvARB
void __stdcall LogGlMultiTexCoord2fvARB(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glMultiTexCoord2fvARB");
    g_pfn_LogGlMultiTexCoord2fvARB(a0, a1, a2);
}

// 0x200664b0: LogGlMultiTexCoord3fvARB
void __stdcall LogGlMultiTexCoord3fvARB(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glMultiTexCoord3fvARB");
    g_pfn_LogGlMultiTexCoord3fvARB(a0, a1, a2, a3);
}

// 0x200664f0: LogGlMultiTexCoord4fvARB
void __stdcall LogGlMultiTexCoord4fvARB(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glMultiTexCoord4fvARB");
    g_pfn_LogGlMultiTexCoord4fvARB(a0, a1, a2, a3, a4);
}

// 0x20066530: LogGlActiveTextureARB
void __stdcall LogGlActiveTextureARB(unsigned int texture) {
    const char* sTex;
    switch (texture) {
    case 0x84c0: sTex = "GL_TEXTURE0_ARB"; break;
    case 0x84c1: sTex = "GL_TEXTURE1_ARB"; break;
    case 0x84c2: sTex = "GL_TEXTURE2_ARB"; break;
    case 0x84c3: sTex = "GL_TEXTURE3_ARB"; break;
    default:     sTex = "Unknown"; break;
    }
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%s)\n", "glActiveTextureARB", sTex);
    g_pfn_LogGlActiveTextureARB(texture);
}

// 0x200665a0: LogGlClientActiveTextureARB
void __stdcall LogGlClientActiveTextureARB(unsigned int texture) {
    const char* sTex;
    switch (texture) {
    case 0x84c0: sTex = "GL_TEXTURE0_ARB"; break;
    case 0x84c1: sTex = "GL_TEXTURE1_ARB"; break;
    case 0x84c2: sTex = "GL_TEXTURE2_ARB"; break;
    case 0x84c3: sTex = "GL_TEXTURE3_ARB"; break;
    default:     sTex = "Unknown"; break;
    }
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%s)\n", "glClientActiveTextureARB", sTex);
    g_pfn_LogGlClientActiveTextureARB(texture);
}

// 0x20066610: LogGlPointParameterfEXT
void __stdcall LogGlPointParameterfEXT(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glPointParameterfEXT");
    g_pfn_LogGlPointParameterfEXT(a0, a1);
}

// 0x20066640: LogGlPointParameterfvEXT
void __stdcall LogGlPointParameterfvEXT(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glPointParameterfvEXT");
    g_pfn_LogGlPointParameterfvEXT(a0, a1);
}

// 0x20066670: LogWglGetDeviceGammaRamp3DFX
int __stdcall LogWglGetDeviceGammaRamp3DFX(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglGetDeviceGammaRamp3DFX");
    return g_pfn_LogWglGetDeviceGammaRamp3DFX(a0, a1);
}

// 0x200666a0: LogWglSetDeviceGammaRamp3DFX
int __stdcall LogWglSetDeviceGammaRamp3DFX(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglSetDeviceGammaRamp3DFX");
    return g_pfn_LogWglSetDeviceGammaRamp3DFX(a0, a1);
}

// 0x200666d0: LogGlCullParameterdvSGI
void __stdcall LogGlCullParameterdvSGI(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glCullParameterdvSGI");
    g_pfn_LogGlCullParameterdvSGI(a0, a1);
}

// 0x20066700: LogGlCullParameterfvSGI
void __stdcall LogGlCullParameterfvSGI(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glCullParameterfvSGI");
    g_pfn_LogGlCullParameterfvSGI(a0, a1);
}

// 0x20066730: LogGlVertexArrayRangeNV
void __stdcall LogGlVertexArrayRangeNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexArrayRangeNV");
    g_pfn_LogGlVertexArrayRangeNV(a0, a1);
}

// 0x20066760: LogGlFlushVertexArrayRangeNV
void __stdcall LogGlFlushVertexArrayRangeNV() {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glFlushVertexArrayRangeNV");
    g_pfn_LogGlFlushVertexArrayRangeNV();
}

// 0x20066780: LogWglAllocateMemoryNV
void* __stdcall LogWglAllocateMemoryNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglAllocateMemoryNV");
    return g_pfn_LogWglAllocateMemoryNV(a0, a1, a2, a3);
}

// 0x200667c0: LogWglFreeMemoryNV
void __stdcall LogWglFreeMemoryNV(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglFreeMemoryNV");
    g_pfn_LogWglFreeMemoryNV(a0);
}

// 0x200667f0: LogGlDeleteFencesNV
void __stdcall LogGlDeleteFencesNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glDeleteFencesNV");
    g_pfn_LogGlDeleteFencesNV(a0, a1);
}

// 0x20066820: LogGlGenFencesNV
void __stdcall LogGlGenFencesNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGenFencesNV");
    g_pfn_LogGlGenFencesNV(a0, a1);
}

// 0x20066850: LogGlIsFenceNV
unsigned char __stdcall LogGlIsFenceNV(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glIsFenceNV");
    return g_pfn_LogGlIsFenceNV(a0);
}

// 0x20066880: LogGlTestFenceNV
unsigned char __stdcall LogGlTestFenceNV(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTestFenceNV");
    return g_pfn_LogGlTestFenceNV(a0);
}

// 0x200668b0: LogGlGetFenceivNV
void __stdcall LogGlGetFenceivNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetFenceivNV");
    g_pfn_LogGlGetFenceivNV(a0, a1, a2);
}

// 0x200668e0: LogGlFinishFenceNV
void __stdcall LogGlFinishFenceNV(unsigned int fence) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%d)\n", "glFinishFenceNV", fence);
    g_pfn_LogGlFinishFenceNV(fence);
}

// 0x20066910: FormatGlFenceConditionName
void __stdcall FormatGlFenceConditionName(unsigned int fence, int condition) {
    const char* sCond = "Unknown";
    if (condition == 0x84f2) sCond = "GL_ALL_COMPLETED_NV";
    WriteRendererLogIfEnabled(g_pRenderer, "%s (%d, %s)\n", "glSetFenceNV", fence, sCond);
    g_pfn_FormatGlFenceConditionName(fence, condition);
}

// 0x20066960: LogGlSecondaryColor3bEXT
void __stdcall LogGlSecondaryColor3bEXT(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glSecondaryColor3bEXT");
    g_pfn_LogGlSecondaryColor3bEXT(a0, a1, a2);
}

// 0x20066990: LogGlSecondaryColor3bvEXT
void __stdcall LogGlSecondaryColor3bvEXT(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glSecondaryColor3bvEXT");
    g_pfn_LogGlSecondaryColor3bvEXT(a0);
}

// 0x200669c0: LogGlSecondaryColor3dEXT
void __stdcall LogGlSecondaryColor3dEXT(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glSecondaryColor3dEXT");
    g_pfn_LogGlSecondaryColor3dEXT(a0, a1, a2, a3, a4, a5);
}

// 0x20066a00: LogGlSecondaryColor3dvEXT
void __stdcall LogGlSecondaryColor3dvEXT(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glSecondaryColor3dvEXT");
    g_pfn_LogGlSecondaryColor3dvEXT(a0);
}

// 0x20066a30: LogGlSecondaryColor3fEXT
void __stdcall LogGlSecondaryColor3fEXT(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glSecondaryColor3fEXT");
    g_pfn_LogGlSecondaryColor3fEXT(a0, a1, a2);
}

// 0x20066a60: LogGlSecondaryColor3fvEXT
void __stdcall LogGlSecondaryColor3fvEXT(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glSecondaryColor3fvEXT");
    g_pfn_LogGlSecondaryColor3fvEXT(a0);
}

// 0x20066a90: LogGlSecondaryColor3iEXT
void __stdcall LogGlSecondaryColor3iEXT(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glSecondaryColor3iEXT");
    g_pfn_LogGlSecondaryColor3iEXT(a0, a1, a2);
}

// 0x20066ac0: LogGlSecondaryColor3ivEXT
void __stdcall LogGlSecondaryColor3ivEXT(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glSecondaryColor3ivEXT");
    g_pfn_LogGlSecondaryColor3ivEXT(a0);
}

// 0x20066af0: LogGlSecondaryColor3sEXT
void __stdcall LogGlSecondaryColor3sEXT(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glSecondaryColor3sEXT");
    g_pfn_LogGlSecondaryColor3sEXT(a0, a1, a2);
}

// 0x20066b20: LogGlSecondaryColor3svEXT
void __stdcall LogGlSecondaryColor3svEXT(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glSecondaryColor3svEXT");
    g_pfn_LogGlSecondaryColor3svEXT(a0);
}

// 0x20066b50: LogGlSecondaryColor3ubEXT
void __stdcall LogGlSecondaryColor3ubEXT(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glSecondaryColor3ubEXT");
    g_pfn_LogGlSecondaryColor3ubEXT(a0, a1, a2);
}

// 0x20066b80: LogGlSecondaryColor3ubvEXT
void __stdcall LogGlSecondaryColor3ubvEXT(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glSecondaryColor3ubvEXT");
    g_pfn_LogGlSecondaryColor3ubvEXT(a0);
}

// 0x20066bb0: LogGlSecondaryColor3uiEXT
void __stdcall LogGlSecondaryColor3uiEXT(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glSecondaryColor3uiEXT");
    g_pfn_LogGlSecondaryColor3uiEXT(a0, a1, a2);
}

// 0x20066be0: LogGlSecondaryColor3uivEXT
void __stdcall LogGlSecondaryColor3uivEXT(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glSecondaryColor3uivEXT");
    g_pfn_LogGlSecondaryColor3uivEXT(a0);
}

// 0x20066c10: LogGlSecondaryColor3usEXT
void __stdcall LogGlSecondaryColor3usEXT(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glSecondaryColor3usEXT");
    g_pfn_LogGlSecondaryColor3usEXT(a0, a1, a2);
}

// 0x20066c40: LogGlSecondaryColor3usvEXT
void __stdcall LogGlSecondaryColor3usvEXT(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glSecondaryColor3usvEXT");
    g_pfn_LogGlSecondaryColor3usvEXT(a0);
}

// 0x20066c70: LogGlSecondaryColorPointerEXT
void __stdcall LogGlSecondaryColorPointerEXT(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glSecondaryColorPointerEXT");
    g_pfn_LogGlSecondaryColorPointerEXT(a0, a1, a2, a3);
}

// 0x20066cb0: LogGlCombinerParameterfvNV
void __stdcall LogGlCombinerParameterfvNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glCombinerParameterfvNV");
    g_pfn_LogGlCombinerParameterfvNV(a0, a1);
}

// 0x20066ce0: LogGlCombinerStageParameterfvNV
void __stdcall LogGlCombinerStageParameterfvNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glCombinerStageParameterfvNV");
    g_pfn_LogGlCombinerStageParameterfvNV(a0, a1, a2);
}

// 0x20066d10: LogGlCombinerParameterfNV
void __stdcall LogGlCombinerParameterfNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glCombinerParameterfNV");
    g_pfn_LogGlCombinerParameterfNV(a0, a1);
}

// 0x20066d40: LogGlCombinerParameterivNV
void __stdcall LogGlCombinerParameterivNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glCombinerParameterivNV");
    g_pfn_LogGlCombinerParameterivNV(a0, a1);
}

// 0x20066d70: LogGlCombinerParameteriNV
void __stdcall LogGlCombinerParameteriNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glCombinerParameteriNV");
    g_pfn_LogGlCombinerParameteriNV(a0, a1);
}

// 0x20066da0: LogGlCombinerInputNV
void __stdcall LogGlCombinerInputNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glCombinerInputNV");
    g_pfn_LogGlCombinerInputNV(a0, a1, a2, a3, a4, a5);
}

// 0x20066de0: LogGlCombinerOutputNV
void __stdcall LogGlCombinerOutputNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8, unsigned int a9) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glCombinerOutputNV");
    g_pfn_LogGlCombinerOutputNV(a0, a1, a2, a3, a4, a5, a6, a7, a8, a9);
}

// 0x20066e40: LogGlFinalCombinerInputNV
void __stdcall LogGlFinalCombinerInputNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glFinalCombinerInputNV");
    g_pfn_LogGlFinalCombinerInputNV(a0, a1, a2, a3);
}

// 0x20066e80: LogGlGetCombinerInputParameterfvNV
void __stdcall LogGlGetCombinerInputParameterfvNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetCombinerInputParameterfvNV");
    g_pfn_LogGlGetCombinerInputParameterfvNV(a0, a1, a2, a3, a4);
}

// 0x20066ec0: LogGlGetCombinerStageParameterfvNV
void __stdcall LogGlGetCombinerStageParameterfvNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetCombinerStageParameterfvNV");
    g_pfn_LogGlGetCombinerStageParameterfvNV(a0, a1, a2);
}

// 0x20066ef0: LogGlGetCombinerInputParameterivNV
void __stdcall LogGlGetCombinerInputParameterivNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetCombinerInputParameterivNV");
    g_pfn_LogGlGetCombinerInputParameterivNV(a0, a1, a2, a3, a4);
}

// 0x20066f30: LogGlGetCombinerOutputParameterfvNV
void __stdcall LogGlGetCombinerOutputParameterfvNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetCombinerOutputParameterfvNV");
    g_pfn_LogGlGetCombinerOutputParameterfvNV(a0, a1, a2, a3);
}

// 0x20066f70: LogGlGetCombinerOutputParameterivNV
void __stdcall LogGlGetCombinerOutputParameterivNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetCombinerOutputParameterivNV");
    g_pfn_LogGlGetCombinerOutputParameterivNV(a0, a1, a2, a3);
}

// 0x20066fb0: LogGlGetFinalCombinerInputParameterfvNV
void __stdcall LogGlGetFinalCombinerInputParameterfvNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetFinalCombinerInputParameterfvNV");
    g_pfn_LogGlGetFinalCombinerInputParameterfvNV(a0, a1, a2);
}

// 0x20066fe0: LogGlGetFinalCombinerInputParameterivNV
void __stdcall LogGlGetFinalCombinerInputParameterivNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetFinalCombinerInputParameterivNV");
    g_pfn_LogGlGetFinalCombinerInputParameterivNV(a0, a1, a2);
}

// 0x20067010: LogGlAreProgramsResidentNV
unsigned char __stdcall LogGlAreProgramsResidentNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glAreProgramsResidentNV");
    return g_pfn_LogGlAreProgramsResidentNV(a0, a1, a2);
}

// 0x20067040: LogGlBindProgramNV
void __stdcall LogGlBindProgramNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glBindProgramNV");
    g_pfn_LogGlBindProgramNV(a0, a1);
}

// 0x20067070: LogGlDeleteProgramsNV
void __stdcall LogGlDeleteProgramsNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glDeleteProgramsNV");
    g_pfn_LogGlDeleteProgramsNV(a0, a1);
}

// 0x200670a0: LogGlExecuteProgramNV
void __stdcall LogGlExecuteProgramNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glExecuteProgramNV");
    g_pfn_LogGlExecuteProgramNV(a0, a1, a2);
}

// 0x200670d0: LogGlGenProgramsNV
void __stdcall LogGlGenProgramsNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGenProgramsNV");
    g_pfn_LogGlGenProgramsNV(a0, a1);
}

// 0x20067100: LogGlGetProgramParameterdvNV
void __stdcall LogGlGetProgramParameterdvNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetProgramParameterdvNV");
    g_pfn_LogGlGetProgramParameterdvNV(a0, a1, a2, a3);
}

// 0x20067140: LogGlGetProgramParameterfvNV
void __stdcall LogGlGetProgramParameterfvNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetProgramParameterfvNV");
    g_pfn_LogGlGetProgramParameterfvNV(a0, a1, a2, a3);
}

// 0x20067180: LogGlGetProgramivNV
void __stdcall LogGlGetProgramivNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetProgramivNV");
    g_pfn_LogGlGetProgramivNV(a0, a1, a2);
}

// 0x200671b0: LogGlGetProgramStringNV
void __stdcall LogGlGetProgramStringNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetProgramStringNV");
    g_pfn_LogGlGetProgramStringNV(a0, a1, a2);
}

// 0x200671e0: LogGlGetTrackMatrixivNV
void __stdcall LogGlGetTrackMatrixivNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetTrackMatrixivNV");
    g_pfn_LogGlGetTrackMatrixivNV(a0, a1, a2, a3);
}

// 0x20067220: LogGlGetVertexAttribdvNV
void __stdcall LogGlGetVertexAttribdvNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetVertexAttribdvNV");
    g_pfn_LogGlGetVertexAttribdvNV(a0, a1, a2);
}

// 0x20067250: LogGlGetVertexAttribfvNV
void __stdcall LogGlGetVertexAttribfvNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetVertexAttribfvNV");
    g_pfn_LogGlGetVertexAttribfvNV(a0, a1, a2);
}

// 0x20067280: LogGlGetVertexAttribivNV
void __stdcall LogGlGetVertexAttribivNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glGetVertexAttribivNV");
    g_pfn_LogGlGetVertexAttribivNV(a0, a1, a2);
}

// 0x200672b0: LogGlIsProgramNV
unsigned char __stdcall LogGlIsProgramNV(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glIsProgramNV");
    return g_pfn_LogGlIsProgramNV(a0);
}

// 0x200672e0: LogGlLoadProgramNV
void __stdcall LogGlLoadProgramNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glLoadProgramNV");
    g_pfn_LogGlLoadProgramNV(a0, a1, a2, a3);
}

// 0x20067320: LogGlProgramParameter4dNV
void __stdcall LogGlProgramParameter4dNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8, unsigned int a9) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glProgramParameter4dNV");
    g_pfn_LogGlProgramParameter4dNV(a0, a1, a2, a3, a4, a5, a6, a7, a8, a9);
}

// 0x20067380: LogGlProgramParameter4dvNV
void __stdcall LogGlProgramParameter4dvNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glProgramParameter4dvNV");
    g_pfn_LogGlProgramParameter4dvNV(a0, a1, a2);
}

// 0x200673b0: LogGlProgramParameter4fNV
void __stdcall LogGlProgramParameter4fNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glProgramParameter4fNV");
    g_pfn_LogGlProgramParameter4fNV(a0, a1, a2, a3, a4, a5);
}

// 0x200673f0: LogGlProgramParameter4fvNV
void __stdcall LogGlProgramParameter4fvNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glProgramParameter4fvNV");
    g_pfn_LogGlProgramParameter4fvNV(a0, a1, a2);
}

// 0x20067420: LogGlProgramParameters4dvNV
void __stdcall LogGlProgramParameters4dvNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glProgramParameters4dvNV");
    g_pfn_LogGlProgramParameters4dvNV(a0, a1, a2, a3);
}

// 0x20067460: LogGlProgramParameters4fvNV
void __stdcall LogGlProgramParameters4fvNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glProgramParameters4fvNV");
    g_pfn_LogGlProgramParameters4fvNV(a0, a1, a2, a3);
}

// 0x200674a0: LogGlRequestResidentProgramsNV
void __stdcall LogGlRequestResidentProgramsNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glRequestResidentProgramsNV");
    g_pfn_LogGlRequestResidentProgramsNV(a0, a1);
}

// 0x200674d0: LogGlTrackMatrixNV
void __stdcall LogGlTrackMatrixNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glTrackMatrixNV");
    g_pfn_LogGlTrackMatrixNV(a0, a1, a2, a3);
}

// 0x20067510: LogGlVertexAttribPointerNV
void __stdcall LogGlVertexAttribPointerNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttribPointerNV");
    g_pfn_LogGlVertexAttribPointerNV(a0, a1, a2, a3, a4);
}

// 0x20067550: LogGlVertexAttrib1dNV
void __stdcall LogGlVertexAttrib1dNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib1dNV");
    g_pfn_LogGlVertexAttrib1dNV(a0, a1, a2);
}

// 0x20067580: LogGlVertexAttrib1dvNV
void __stdcall LogGlVertexAttrib1dvNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib1dvNV");
    g_pfn_LogGlVertexAttrib1dvNV(a0, a1);
}

// 0x200675b0: LogGlVertexAttrib1fNV
void __stdcall LogGlVertexAttrib1fNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib1fNV");
    g_pfn_LogGlVertexAttrib1fNV(a0, a1);
}

// 0x200675e0: LogGlVertexAttrib1fvNV
void __stdcall LogGlVertexAttrib1fvNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib1fvNV");
    g_pfn_LogGlVertexAttrib1fvNV(a0, a1);
}

// 0x20067610: LogGlVertexAttrib1sNV
void __stdcall LogGlVertexAttrib1sNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib1sNV");
    g_pfn_LogGlVertexAttrib1sNV(a0, a1);
}

// 0x20067640: LogGlVertexAttrib1svNV
void __stdcall LogGlVertexAttrib1svNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib1svNV");
    g_pfn_LogGlVertexAttrib1svNV(a0, a1);
}

// 0x20067670: LogGlVertexAttrib2dNV
void __stdcall LogGlVertexAttrib2dNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib2dNV");
    g_pfn_LogGlVertexAttrib2dNV(a0, a1, a2, a3, a4);
}

// 0x200676b0: LogGlVertexAttrib2dvNV
void __stdcall LogGlVertexAttrib2dvNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib2dvNV");
    g_pfn_LogGlVertexAttrib2dvNV(a0, a1);
}

// 0x200676e0: LogGlVertexAttrib2fNV
void __stdcall LogGlVertexAttrib2fNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib2fNV");
    g_pfn_LogGlVertexAttrib2fNV(a0, a1, a2);
}

// 0x20067710: LogGlVertexAttrib2fvNV
void __stdcall LogGlVertexAttrib2fvNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib2fvNV");
    g_pfn_LogGlVertexAttrib2fvNV(a0, a1);
}

// 0x20067740: LogGlVertexAttrib2sNV
void __stdcall LogGlVertexAttrib2sNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib2sNV");
    g_pfn_LogGlVertexAttrib2sNV(a0, a1, a2);
}

// 0x20067770: LogGlVertexAttrib2svNV
void __stdcall LogGlVertexAttrib2svNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib2svNV");
    g_pfn_LogGlVertexAttrib2svNV(a0, a1);
}

// 0x200677a0: LogGlVertexAttrib3dNV
void __stdcall LogGlVertexAttrib3dNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib3dNV");
    g_pfn_LogGlVertexAttrib3dNV(a0, a1, a2, a3, a4, a5, a6);
}

// 0x200677f0: LogGlVertexAttrib3dvNV
void __stdcall LogGlVertexAttrib3dvNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib3dvNV");
    g_pfn_LogGlVertexAttrib3dvNV(a0, a1);
}

// 0x20067820: LogGlVertexAttrib3fNV
void __stdcall LogGlVertexAttrib3fNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib3fNV");
    g_pfn_LogGlVertexAttrib3fNV(a0, a1, a2, a3);
}

// 0x20067860: LogGlVertexAttrib3fvNV
void __stdcall LogGlVertexAttrib3fvNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib3fvNV");
    g_pfn_LogGlVertexAttrib3fvNV(a0, a1);
}

// 0x20067890: LogGlVertexAttrib3sNV
void __stdcall LogGlVertexAttrib3sNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib3sNV");
    g_pfn_LogGlVertexAttrib3sNV(a0, a1, a2, a3);
}

// 0x200678d0: LogGlVertexAttrib3svNV
void __stdcall LogGlVertexAttrib3svNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib3svNV");
    g_pfn_LogGlVertexAttrib3svNV(a0, a1);
}

// 0x20067900: LogGlVertexAttrib4dNV
void __stdcall LogGlVertexAttrib4dNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5, unsigned int a6, unsigned int a7, unsigned int a8) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib4dNV");
    g_pfn_LogGlVertexAttrib4dNV(a0, a1, a2, a3, a4, a5, a6, a7, a8);
}

// 0x20067950: LogGlVertexAttrib4dvNV
void __stdcall LogGlVertexAttrib4dvNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib4dvNV");
    g_pfn_LogGlVertexAttrib4dvNV(a0, a1);
}

// 0x20067980: LogGlVertexAttrib4fNV
void __stdcall LogGlVertexAttrib4fNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib4fNV");
    g_pfn_LogGlVertexAttrib4fNV(a0, a1, a2, a3, a4);
}

// 0x200679c0: LogGlVertexAttrib4fvNV
void __stdcall LogGlVertexAttrib4fvNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib4fvNV");
    g_pfn_LogGlVertexAttrib4fvNV(a0, a1);
}

// 0x200679f0: LogGlVertexAttrib4sNV
void __stdcall LogGlVertexAttrib4sNV(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib4sNV");
    g_pfn_LogGlVertexAttrib4sNV(a0, a1, a2, a3, a4);
}

// 0x20067a30: LogGlVertexAttrib4svNV
void __stdcall LogGlVertexAttrib4svNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib4svNV");
    g_pfn_LogGlVertexAttrib4svNV(a0, a1);
}

// 0x20067a60: LogGlVertexAttrib4ubvNV
void __stdcall LogGlVertexAttrib4ubvNV(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttrib4ubvNV");
    g_pfn_LogGlVertexAttrib4ubvNV(a0, a1);
}

// 0x20067a90: LogGlVertexAttribs1dvNV
void __stdcall LogGlVertexAttribs1dvNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttribs1dvNV");
    g_pfn_LogGlVertexAttribs1dvNV(a0, a1, a2);
}

// 0x20067ac0: LogGlVertexAttribs1fvNV
void __stdcall LogGlVertexAttribs1fvNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttribs1fvNV");
    g_pfn_LogGlVertexAttribs1fvNV(a0, a1, a2);
}

// 0x20067af0: LogGlVertexAttribs1svNV
void __stdcall LogGlVertexAttribs1svNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttribs1svNV");
    g_pfn_LogGlVertexAttribs1svNV(a0, a1, a2);
}

// 0x20067b20: LogGlVertexAttribs2dvNV
void __stdcall LogGlVertexAttribs2dvNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttribs2dvNV");
    g_pfn_LogGlVertexAttribs2dvNV(a0, a1, a2);
}

// 0x20067b50: LogGlVertexAttribs2fvNV
void __stdcall LogGlVertexAttribs2fvNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttribs2fvNV");
    g_pfn_LogGlVertexAttribs2fvNV(a0, a1, a2);
}

// 0x20067b80: LogGlVertexAttribs2svNV
void __stdcall LogGlVertexAttribs2svNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttribs2svNV");
    g_pfn_LogGlVertexAttribs2svNV(a0, a1, a2);
}

// 0x20067bb0: LogGlVertexAttribs3dvNV
void __stdcall LogGlVertexAttribs3dvNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttribs3dvNV");
    g_pfn_LogGlVertexAttribs3dvNV(a0, a1, a2);
}

// 0x20067be0: LogGlVertexAttribs3fvNV
void __stdcall LogGlVertexAttribs3fvNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttribs3fvNV");
    g_pfn_LogGlVertexAttribs3fvNV(a0, a1, a2);
}

// 0x20067c10: LogGlVertexAttribs3svNV
void __stdcall LogGlVertexAttribs3svNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttribs3svNV");
    g_pfn_LogGlVertexAttribs3svNV(a0, a1, a2);
}

// 0x20067c40: LogGlVertexAttribs4dvNV
void __stdcall LogGlVertexAttribs4dvNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttribs4dvNV");
    g_pfn_LogGlVertexAttribs4dvNV(a0, a1, a2);
}

// 0x20067c70: LogGlVertexAttribs4fvNV
void __stdcall LogGlVertexAttribs4fvNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttribs4fvNV");
    g_pfn_LogGlVertexAttribs4fvNV(a0, a1, a2);
}

// 0x20067ca0: LogGlVertexAttribs4svNV
void __stdcall LogGlVertexAttribs4svNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttribs4svNV");
    g_pfn_LogGlVertexAttribs4svNV(a0, a1, a2);
}

// 0x20067cd0: LogGlVertexAttribs4ubvNV
void __stdcall LogGlVertexAttribs4ubvNV(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "glVertexAttribs4ubvNV");
    g_pfn_LogGlVertexAttribs4ubvNV(a0, a1, a2);
}

// 0x20067d00: LogWglGetPixelFormatAttribivARB
int __stdcall LogWglGetPixelFormatAttribivARB(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglGetPixelFormatAttribivARB");
    return g_pfn_LogWglGetPixelFormatAttribivARB(a0, a1, a2, a3, a4, a5);
}

// 0x20067d40: LogWglGetPixelFormatAttribfvARB
int __stdcall LogWglGetPixelFormatAttribfvARB(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglGetPixelFormatAttribfvARB");
    return g_pfn_LogWglGetPixelFormatAttribfvARB(a0, a1, a2, a3, a4, a5);
}

// 0x20067d80: LogWglChoosePixelFormatARB
int __stdcall LogWglChoosePixelFormatARB(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4, unsigned int a5) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglChoosePixelFormatARB");
    return g_pfn_LogWglChoosePixelFormatARB(a0, a1, a2, a3, a4, a5);
}

// 0x20067dc0: LogWglMakeContextCurrentARB
int __stdcall LogWglMakeContextCurrentARB(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglMakeContextCurrentARB");
    return g_pfn_LogWglMakeContextCurrentARB(a0, a1, a2);
}

// 0x20067df0: LogWglGetCurrentReadDCARB
void* __stdcall LogWglGetCurrentReadDCARB() {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglGetCurrentReadDCARB");
    return g_pfn_LogWglGetCurrentReadDCARB();
}

// 0x20067e10: LogWglCreatePbufferARB
void* __stdcall LogWglCreatePbufferARB(unsigned int a0, unsigned int a1, unsigned int a2, unsigned int a3, unsigned int a4) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglCreatePbufferARB");
    return g_pfn_LogWglCreatePbufferARB(a0, a1, a2, a3, a4);
}

// 0x20067e50: LogWglGetPbufferDCARB
void* __stdcall LogWglGetPbufferDCARB(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglGetPbufferDCARB");
    return g_pfn_LogWglGetPbufferDCARB(a0);
}

// 0x20067e80: LogWglReleasePbufferDCARB
int __stdcall LogWglReleasePbufferDCARB(unsigned int a0, unsigned int a1) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglReleasePbufferDCARB");
    return g_pfn_LogWglReleasePbufferDCARB(a0, a1);
}

// 0x20067eb0: LogWglDestroyPbufferARB
int __stdcall LogWglDestroyPbufferARB(unsigned int a0) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglDestroyPbufferARB");
    return g_pfn_LogWglDestroyPbufferARB(a0);
}

// 0x20067ee0: LogWglQueryPbufferARB
int __stdcall LogWglQueryPbufferARB(unsigned int a0, unsigned int a1, unsigned int a2) {
    WriteRendererLogIfEnabled(g_pRenderer, "%s\n", "wglQueryPbufferARB");
    return g_pfn_LogWglQueryPbufferARB(a0, a1, a2);
}

// 0x20067f10: SetOpenGLCallLoggingEnabled
void __stdcall SetOpenGLCallLoggingEnabled(int bEnabled) {
    if (bEnabled != g_bOpenGL_call_logging_enabled) {
        g_bOpenGL_call_logging_enabled = bEnabled;
        if (bEnabled != 0) {
            *(void**)&g_pfn_LogGlAccum = *(void**)&g_pfnActive_LogGlAccum;
            *(void**)&g_pfn_LogGlAlphaFunc = *(void**)&g_pfnActive_LogGlAlphaFunc;
            *(void**)&g_pfn_LogGlAreTexturesResident = *(void**)&g_pfnActive_LogGlAreTexturesResident;
            *(void**)&g_pfn_LogGlArrayElement = *(void**)&g_pfnActive_LogGlArrayElement;
            *(void**)&g_pfn_LogGlBegin = *(void**)&g_pfnActive_LogGlBegin;
            *(void**)&g_pfn_LogGlBindTexture = *(void**)&g_pfnActive_LogGlBindTexture;
            *(void**)&g_pfn_LogGlBitmap = *(void**)&g_pfnActive_LogGlBitmap;
            *(void**)&g_pfn_LogGlBlendFunc = *(void**)&g_pfnActive_LogGlBlendFunc;
            *(void**)&g_pfn_LogGlCallList = *(void**)&g_pfnActive_LogGlCallList;
            *(void**)&g_pfn_LogGlCallLists = *(void**)&g_pfnActive_LogGlCallLists;
            *(void**)&g_pfn_LogGlClear = *(void**)&g_pfnActive_LogGlClear;
            *(void**)&g_pfn_LogGlClearAccum = *(void**)&g_pfnActive_LogGlClearAccum;
            *(void**)&g_pfn_LogGlClearColor = *(void**)&g_pfnActive_LogGlClearColor;
            *(void**)&g_pfn_LogGlClearDepth = *(void**)&g_pfnActive_LogGlClearDepth;
            *(void**)&g_pfn_LogGlClearIndex = *(void**)&g_pfnActive_LogGlClearIndex;
            *(void**)&g_pfn_LogGlClearStencil = *(void**)&g_pfnActive_LogGlClearStencil;
            *(void**)&g_pfn_LogGlClipPlane = *(void**)&g_pfnActive_LogGlClipPlane;
            *(void**)&g_pfn_LogGlColor3b = *(void**)&g_pfnActive_LogGlColor3b;
            *(void**)&g_pfn_LogGlColor3bv = *(void**)&g_pfnActive_LogGlColor3bv;
            *(void**)&g_pfn_LogGlColor3d = *(void**)&g_pfnActive_LogGlColor3d;
            *(void**)&g_pfn_LogGlColor3dv = *(void**)&g_pfnActive_LogGlColor3dv;
            *(void**)&g_pfn_LogGlColor3f = *(void**)&g_pfnActive_LogGlColor3f;
            *(void**)&g_pfn_LogGlColor3fv = *(void**)&g_pfnActive_LogGlColor3fv;
            *(void**)&g_pfn_LogGlColor3i = *(void**)&g_pfnActive_LogGlColor3i;
            *(void**)&g_pfnActive_LogGlAccum = (void*)LogGlAccum;
            *(void**)&g_pfnActive_LogGlAlphaFunc = (void*)LogGlAlphaFunc;
            *(void**)&g_pfnActive_LogGlAreTexturesResident = (void*)LogGlAreTexturesResident;
            *(void**)&g_pfnActive_LogGlArrayElement = (void*)LogGlArrayElement;
            *(void**)&g_pfnActive_LogGlBegin = (void*)LogGlBegin;
            *(void**)&g_pfnActive_LogGlBindTexture = (void*)LogGlBindTexture;
            *(void**)&g_pfnActive_LogGlBitmap = (void*)LogGlBitmap;
            *(void**)&g_pfnActive_LogGlBlendFunc = (void*)LogGlBlendFunc;
            *(void**)&g_pfnActive_LogGlCallList = (void*)LogGlCallList;
            *(void**)&g_pfnActive_LogGlCallLists = (void*)LogGlCallLists;
            *(void**)&g_pfnActive_LogGlClear = (void*)LogGlClear;
            *(void**)&g_pfnActive_LogGlClearAccum = (void*)LogGlClearAccum;
            *(void**)&g_pfnActive_LogGlClearColor = (void*)LogGlClearColor;
            *(void**)&g_pfnActive_LogGlClearDepth = (void*)LogGlClearDepth;
            *(void**)&g_pfnActive_LogGlClearIndex = (void*)LogGlClearIndex;
            *(void**)&g_pfnActive_LogGlClearStencil = (void*)LogGlClearStencil;
            *(void**)&g_pfnActive_LogGlClipPlane = (void*)LogGlClipPlane;
            *(void**)&g_pfnActive_LogGlColor3b = (void*)LogGlColor3b;
            *(void**)&g_pfnActive_LogGlColor3bv = (void*)LogGlColor3bv;
            *(void**)&g_pfnActive_LogGlColor3d = (void*)LogGlColor3d;
            *(void**)&g_pfnActive_LogGlColor3dv = (void*)LogGlColor3dv;
            *(void**)&g_pfnActive_LogGlColor3f = (void*)LogGlColor3f;
            *(void**)&g_pfnActive_LogGlColor3fv = (void*)LogGlColor3fv;
            *(void**)&g_pfnActive_LogGlColor3i = (void*)LogGlColor3i;
            *(void**)&g_pfn_LogGlColor3iv = *(void**)&g_pfnActive_LogGlColor3iv;
            *(void**)&g_pfnActive_LogGlColor3iv = (void*)LogGlColor3iv;
            *(void**)&g_pfn_LogGlColor3s = *(void**)&g_pfnActive_LogGlColor3s;
            *(void**)&g_pfnActive_LogGlColor3s = (void*)LogGlColor3s;
            *(void**)&g_pfn_LogGlColor3sv = *(void**)&g_pfnActive_LogGlColor3sv;
            *(void**)&g_pfnActive_LogGlColor3sv = (void*)LogGlColor3sv;
            *(void**)&g_pfn_LogGlColor3ub = *(void**)&g_pfnActive_LogGlColor3ub;
            *(void**)&g_pfn_LogGlColor3ubv = *(void**)&g_pfnActive_LogGlColor3ubv;
            *(void**)&g_pfn_LogGlColor3ui = *(void**)&g_pfnActive_LogGlColor3ui;
            *(void**)&g_pfn_LogGlColor3uiv = *(void**)&g_pfnActive_LogGlColor3uiv;
            *(void**)&g_pfn_LogGlColor3us = *(void**)&g_pfnActive_LogGlColor3us;
            *(void**)&g_pfn_LogGlColor3usv = *(void**)&g_pfnActive_LogGlColor3usv;
            *(void**)&g_pfn_LogGlColor4b = *(void**)&g_pfnActive_LogGlColor4b;
            *(void**)&g_pfn_LogGlColor4bv = *(void**)&g_pfnActive_LogGlColor4bv;
            *(void**)&g_pfn_LogGlColor4d = *(void**)&g_pfnActive_LogGlColor4d;
            *(void**)&g_pfn_LogGlColor4dv = *(void**)&g_pfnActive_LogGlColor4dv;
            *(void**)&g_pfn_LogGlColor4f = *(void**)&g_pfnActive_LogGlColor4f;
            *(void**)&g_pfn_LogGlColor4fv = *(void**)&g_pfnActive_LogGlColor4fv;
            *(void**)&g_pfn_LogGlColor4i = *(void**)&g_pfnActive_LogGlColor4i;
            *(void**)&g_pfn_LogGlColor4iv = *(void**)&g_pfnActive_LogGlColor4iv;
            *(void**)&g_pfn_LogGlColor4s = *(void**)&g_pfnActive_LogGlColor4s;
            *(void**)&g_pfn_LogGlColor4sv = *(void**)&g_pfnActive_LogGlColor4sv;
            *(void**)&g_pfn_LogGlColor4ub = *(void**)&g_pfnActive_LogGlColor4ub;
            *(void**)&g_pfn_LogGlColor4ubv = *(void**)&g_pfnActive_LogGlColor4ubv;
            *(void**)&g_pfn_LogGlColor4ui = *(void**)&g_pfnActive_LogGlColor4ui;
            *(void**)&g_pfn_LogGlColor4uiv = *(void**)&g_pfnActive_LogGlColor4uiv;
            *(void**)&g_pfn_LogGlColor4us = *(void**)&g_pfnActive_LogGlColor4us;
            *(void**)&g_pfn_LogGlColor4usv = *(void**)&g_pfnActive_LogGlColor4usv;
            *(void**)&g_pfn_LogGlColorMask = *(void**)&g_pfnActive_LogGlColorMask;
            *(void**)&g_pfn_LogGlColorMaterial = *(void**)&g_pfnActive_LogGlColorMaterial;
            *(void**)&g_pfnActive_LogGlColor3ub = (void*)LogGlColor3ub;
            *(void**)&g_pfnActive_LogGlColor3ubv = (void*)LogGlColor3ubv;
            *(void**)&g_pfnActive_LogGlColor3ui = (void*)LogGlColor3ui;
            *(void**)&g_pfnActive_LogGlColor3uiv = (void*)LogGlColor3uiv;
            *(void**)&g_pfnActive_LogGlColor3us = (void*)LogGlColor3us;
            *(void**)&g_pfnActive_LogGlColor3usv = (void*)LogGlColor3usv;
            *(void**)&g_pfnActive_LogGlColor4b = (void*)LogGlColor4b;
            *(void**)&g_pfnActive_LogGlColor4bv = (void*)LogGlColor4bv;
            *(void**)&g_pfnActive_LogGlColor4d = (void*)LogGlColor4d;
            *(void**)&g_pfnActive_LogGlColor4dv = (void*)LogGlColor4dv;
            *(void**)&g_pfnActive_LogGlColor4f = (void*)LogGlColor4f;
            *(void**)&g_pfnActive_LogGlColor4fv = (void*)LogGlColor4fv;
            *(void**)&g_pfnActive_LogGlColor4i = (void*)LogGlColor4i;
            *(void**)&g_pfnActive_LogGlColor4iv = (void*)LogGlColor4iv;
            *(void**)&g_pfnActive_LogGlColor4s = (void*)LogGlColor4s;
            *(void**)&g_pfnActive_LogGlColor4sv = (void*)LogGlColor4sv;
            *(void**)&g_pfnActive_LogGlColor4ub = (void*)LogGlColor4ub;
            *(void**)&g_pfnActive_LogGlColor4ubv = (void*)LogGlColor4ubv;
            *(void**)&g_pfnActive_LogGlColor4ui = (void*)LogGlColor4ui;
            *(void**)&g_pfnActive_LogGlColor4uiv = (void*)LogGlColor4uiv;
            *(void**)&g_pfnActive_LogGlColor4us = (void*)LogGlColor4us;
            *(void**)&g_pfnActive_LogGlColor4usv = (void*)LogGlColor4usv;
            *(void**)&g_pfnActive_LogGlColorMask = (void*)LogGlColorMask;
            *(void**)&g_pfnActive_LogGlColorMaterial = (void*)LogGlColorMaterial;
            *(void**)&g_pfn_LogGlColorPointer = *(void**)&g_pfnActive_LogGlColorPointer;
            *(void**)&g_pfnActive_LogGlColorPointer = (void*)LogGlColorPointer;
            *(void**)&g_pfn_LogGlCopyPixels = *(void**)&g_pfnActive_LogGlCopyPixels;
            *(void**)&g_pfnActive_LogGlCopyPixels = (void*)LogGlCopyPixels;
            *(void**)&g_pfn_LogGlCopyTexImage1D = *(void**)&g_pfnActive_LogGlCopyTexImage1D;
            *(void**)&g_pfnActive_LogGlCopyTexImage1D = (void*)LogGlCopyTexImage1D;
            *(void**)&g_pfn_LogGlCopyTexImage2D = *(void**)&g_pfnActive_LogGlCopyTexImage2D;
            *(void**)&g_pfn_LogGlCopyTexSubImage1D = *(void**)&g_pfnActive_LogGlCopyTexSubImage1D;
            *(void**)&g_pfn_LogGlCopyTexSubImage2D = *(void**)&g_pfnActive_LogGlCopyTexSubImage2D;
            *(void**)&g_pfn_LogGlCullFace = *(void**)&g_pfnActive_LogGlCullFace;
            *(void**)&g_pfn_LogGlDeleteLists = *(void**)&g_pfnActive_LogGlDeleteLists;
            *(void**)&g_pfn_LogGlDeleteTextures = *(void**)&g_pfnActive_LogGlDeleteTextures;
            *(void**)&g_pfn_LogGlDepthFunc = *(void**)&g_pfnActive_LogGlDepthFunc;
            *(void**)&g_pfn_LogGlDepthMask = *(void**)&g_pfnActive_LogGlDepthMask;
            *(void**)&g_pfn_LogGlDepthRange = *(void**)&g_pfnActive_LogGlDepthRange;
            *(void**)&g_pfn_LogGlDisable = *(void**)&g_pfnActive_LogGlDisable;
            *(void**)&g_pfn_LogGlDisableClientState = *(void**)&g_pfnActive_LogGlDisableClientState;
            *(void**)&g_pfn_LogGlDrawArrays = *(void**)&g_pfnActive_LogGlDrawArrays;
            *(void**)&g_pfn_LogGlDrawBuffer = *(void**)&g_pfnActive_LogGlDrawBuffer;
            *(void**)&g_pfn_LogGlDrawElements = *(void**)&g_pfnActive_LogGlDrawElements;
            *(void**)&g_pfn_LogGlDrawPixels = *(void**)&g_pfnActive_LogGlDrawPixels;
            *(void**)&g_pfn_LogGlEdgeFlag = *(void**)&g_pfnActive_LogGlEdgeFlag;
            *(void**)&g_pfn_LogGlEdgeFlagPointer = *(void**)&g_pfnActive_LogGlEdgeFlagPointer;
            *(void**)&g_pfn_LogGlEdgeFlagv = *(void**)&g_pfnActive_LogGlEdgeFlagv;
            *(void**)&g_pfn_LogGlEnable = *(void**)&g_pfnActive_LogGlEnable;
            *(void**)&g_pfn_LogGlEnableClientState = *(void**)&g_pfnActive_LogGlEnableClientState;
            *(void**)&g_pfn_LogGlEnd = *(void**)&g_pfnActive_LogGlEnd;
            *(void**)&g_pfn_LogGlEndList = *(void**)&g_pfnActive_LogGlEndList;
            *(void**)&g_pfn_LogGlEvalCoord1d = *(void**)&g_pfnActive_LogGlEvalCoord1d;
            *(void**)&g_pfn_LogGlEvalCoord1dv = *(void**)&g_pfnActive_LogGlEvalCoord1dv;
            *(void**)&g_pfnActive_LogGlCopyTexImage2D = (void*)LogGlCopyTexImage2D;
            *(void**)&g_pfnActive_LogGlCopyTexSubImage1D = (void*)LogGlCopyTexSubImage1D;
            *(void**)&g_pfnActive_LogGlCopyTexSubImage2D = (void*)LogGlCopyTexSubImage2D;
            *(void**)&g_pfnActive_LogGlCullFace = (void*)LogGlCullFace;
            *(void**)&g_pfnActive_LogGlDeleteLists = (void*)LogGlDeleteLists;
            *(void**)&g_pfnActive_LogGlDeleteTextures = (void*)LogGlDeleteTextures;
            *(void**)&g_pfnActive_LogGlDepthFunc = (void*)LogGlDepthFunc;
            *(void**)&g_pfnActive_LogGlDepthMask = (void*)LogGlDepthMask;
            *(void**)&g_pfnActive_LogGlDepthRange = (void*)LogGlDepthRange;
            *(void**)&g_pfnActive_LogGlDisable = (void*)LogGlDisable;
            *(void**)&g_pfnActive_LogGlDisableClientState = (void*)LogGlDisableClientState;
            *(void**)&g_pfnActive_LogGlDrawArrays = (void*)LogGlDrawArrays;
            *(void**)&g_pfnActive_LogGlDrawBuffer = (void*)LogGlDrawBuffer;
            *(void**)&g_pfnActive_LogGlDrawElements = (void*)LogGlDrawElements;
            *(void**)&g_pfnActive_LogGlDrawPixels = (void*)LogGlDrawPixels;
            *(void**)&g_pfnActive_LogGlEdgeFlag = (void*)LogGlEdgeFlag;
            *(void**)&g_pfnActive_LogGlEdgeFlagPointer = (void*)LogGlEdgeFlagPointer;
            *(void**)&g_pfnActive_LogGlEdgeFlagv = (void*)LogGlEdgeFlagv;
            *(void**)&g_pfnActive_LogGlEnable = (void*)LogGlEnable;
            *(void**)&g_pfnActive_LogGlEnableClientState = (void*)LogGlEnableClientState;
            *(void**)&g_pfnActive_LogGlEnd = (void*)LogGlEnd;
            *(void**)&g_pfnActive_LogGlEndList = (void*)LogGlEndList;
            *(void**)&g_pfnActive_LogGlEvalCoord1d = (void*)LogGlEvalCoord1d;
            *(void**)&g_pfnActive_LogGlEvalCoord1dv = (void*)LogGlEvalCoord1dv;
            *(void**)&g_pfn_LogGlEvalCoord1f = *(void**)&g_pfnActive_LogGlEvalCoord1f;
            *(void**)&g_pfnActive_LogGlEvalCoord1f = (void*)LogGlEvalCoord1f;
            *(void**)&g_pfn_LogGlEvalCoord1fv = *(void**)&g_pfnActive_LogGlEvalCoord1fv;
            *(void**)&g_pfnActive_LogGlEvalCoord1fv = (void*)LogGlEvalCoord1fv;
            *(void**)&g_pfn_LogGlEvalCoord2d = *(void**)&g_pfnActive_LogGlEvalCoord2d;
            *(void**)&g_pfnActive_LogGlEvalCoord2d = (void*)LogGlEvalCoord2d;
            *(void**)&g_pfn_LogGlEvalCoord2dv = *(void**)&g_pfnActive_LogGlEvalCoord2dv;
            *(void**)&g_pfn_LogGlEvalCoord2f = *(void**)&g_pfnActive_LogGlEvalCoord2f;
            *(void**)&g_pfn_LogGlEvalCoord2fv = *(void**)&g_pfnActive_LogGlEvalCoord2fv;
            *(void**)&g_pfn_LogGlEvalMesh1 = *(void**)&g_pfnActive_LogGlEvalMesh1;
            *(void**)&g_pfn_LogGlEvalMesh2 = *(void**)&g_pfnActive_LogGlEvalMesh2;
            *(void**)&g_pfn_LogGlEvalPoint1 = *(void**)&g_pfnActive_LogGlEvalPoint1;
            *(void**)&g_pfn_LogGlEvalPoint2 = *(void**)&g_pfnActive_LogGlEvalPoint2;
            *(void**)&g_pfn_LogGlFeedbackBuffer = *(void**)&g_pfnActive_LogGlFeedbackBuffer;
            *(void**)&g_pfn_LogGlFinish = *(void**)&g_pfnActive_LogGlFinish;
            *(void**)&g_pfn_LogGlFlush = *(void**)&g_pfnActive_LogGlFlush;
            *(void**)&g_pfn_LogGlFogf = *(void**)&g_pfnActive_LogGlFogf;
            *(void**)&g_pfn_LogGlFogfv = *(void**)&g_pfnActive_LogGlFogfv;
            *(void**)&g_pfn_LogGlFogi = *(void**)&g_pfnActive_LogGlFogi;
            *(void**)&g_pfn_LogGlFogiv = *(void**)&g_pfnActive_LogGlFogiv;
            *(void**)&g_pfn_LogGlFrontFace = *(void**)&g_pfnActive_LogGlFrontFace;
            *(void**)&g_pfn_LogGlFrustum = *(void**)&g_pfnActive_LogGlFrustum;
            *(void**)&g_pfn_LogGlGenLists = *(void**)&g_pfnActive_LogGlGenLists;
            *(void**)&g_pfn_LogGlGenTextures = *(void**)&g_pfnActive_LogGlGenTextures;
            *(void**)&g_pfn_LogGlGetBooleanv = *(void**)&g_pfnActive_LogGlGetBooleanv;
            *(void**)&g_pfn_LogGlGetClipPlane = *(void**)&g_pfnActive_LogGlGetClipPlane;
            *(void**)&g_pfn_LogGlGetDoublev = *(void**)&g_pfnActive_LogGlGetDoublev;
            *(void**)&g_pfn_LogGlGetError = *(void**)&g_pfnActive_LogGlGetError;
            *(void**)&g_pfn_LogGlGetFloatv = *(void**)&g_pfnActive_LogGlGetFloatv;
            *(void**)&g_pfn_LogGlGetIntegerv = *(void**)&g_pfnActive_LogGlGetIntegerv;
            *(void**)&g_pfnActive_LogGlEvalCoord2dv = (void*)LogGlEvalCoord2dv;
            *(void**)&g_pfnActive_LogGlEvalCoord2f = (void*)LogGlEvalCoord2f;
            *(void**)&g_pfnActive_LogGlEvalCoord2fv = (void*)LogGlEvalCoord2fv;
            *(void**)&g_pfnActive_LogGlEvalMesh1 = (void*)LogGlEvalMesh1;
            *(void**)&g_pfnActive_LogGlEvalMesh2 = (void*)LogGlEvalMesh2;
            *(void**)&g_pfnActive_LogGlEvalPoint1 = (void*)LogGlEvalPoint1;
            *(void**)&g_pfnActive_LogGlEvalPoint2 = (void*)LogGlEvalPoint2;
            *(void**)&g_pfnActive_LogGlFeedbackBuffer = (void*)LogGlFeedbackBuffer;
            *(void**)&g_pfnActive_LogGlFinish = (void*)LogGlFinish;
            *(void**)&g_pfnActive_LogGlFlush = (void*)LogGlFlush;
            *(void**)&g_pfnActive_LogGlFogf = (void*)LogGlFogf;
            *(void**)&g_pfnActive_LogGlFogfv = (void*)LogGlFogfv;
            *(void**)&g_pfnActive_LogGlFogi = (void*)LogGlFogi;
            *(void**)&g_pfnActive_LogGlFogiv = (void*)LogGlFogiv;
            *(void**)&g_pfnActive_LogGlFrontFace = (void*)LogGlFrontFace;
            *(void**)&g_pfnActive_LogGlFrustum = (void*)LogGlFrustum;
            *(void**)&g_pfnActive_LogGlGenLists = (void*)LogGlGenLists;
            *(void**)&g_pfnActive_LogGlGenTextures = (void*)LogGlGenTextures;
            *(void**)&g_pfnActive_LogGlGetBooleanv = (void*)LogGlGetBooleanv;
            *(void**)&g_pfnActive_LogGlGetClipPlane = (void*)LogGlGetClipPlane;
            *(void**)&g_pfnActive_LogGlGetDoublev = (void*)LogGlGetDoublev;
            *(void**)&g_pfnActive_LogGlGetError = (void*)LogGlGetError;
            *(void**)&g_pfnActive_LogGlGetFloatv = (void*)LogGlGetFloatv;
            *(void**)&g_pfnActive_LogGlGetIntegerv = (void*)LogGlGetIntegerv;
            *(void**)&g_pfn_LogGlGetLightfv = *(void**)&g_pfnActive_LogGlGetLightfv;
            *(void**)&g_pfnActive_LogGlGetLightfv = (void*)LogGlGetLightfv;
            *(void**)&g_pfn_LogGlGetLightiv = *(void**)&g_pfnActive_LogGlGetLightiv;
            *(void**)&g_pfnActive_LogGlGetLightiv = (void*)LogGlGetLightiv;
            *(void**)&g_pfn_LogGlGetMapdv = *(void**)&g_pfnActive_LogGlGetMapdv;
            *(void**)&g_pfnActive_LogGlGetMapdv = (void*)LogGlGetMapdv;
            *(void**)&g_pfn_LogGlGetMapfv = *(void**)&g_pfnActive_LogGlGetMapfv;
            *(void**)&g_pfn_LogGlGetMapiv = *(void**)&g_pfnActive_LogGlGetMapiv;
            *(void**)&g_pfn_LogGlGetMaterialfv = *(void**)&g_pfnActive_LogGlGetMaterialfv;
            *(void**)&g_pfn_LogGlGetMaterialiv = *(void**)&g_pfnActive_LogGlGetMaterialiv;
            *(void**)&g_pfn_LogGlGetPixelMapfv = *(void**)&g_pfnActive_LogGlGetPixelMapfv;
            *(void**)&g_pfn_LogGlGetPixelMapuiv = *(void**)&g_pfnActive_LogGlGetPixelMapuiv;
            *(void**)&g_pfn_LogGlGetPixelMapusv = *(void**)&g_pfnActive_LogGlGetPixelMapusv;
            *(void**)&g_pfn_LogGlGetPointerv = *(void**)&g_pfnActive_LogGlGetPointerv;
            *(void**)&g_pfn_LogGlGetPolygonStipple = *(void**)&g_pfnActive_LogGlGetPolygonStipple;
            *(void**)&g_pfn_LogGlGetString = *(void**)&g_pfnActive_LogGlGetString;
            *(void**)&g_pfn_LogGlGetTexEnvfv = *(void**)&g_pfnActive_LogGlGetTexEnvfv;
            *(void**)&g_pfn_LogGlGetTexEnviv = *(void**)&g_pfnActive_LogGlGetTexEnviv;
            *(void**)&g_pfn_LogGlGetTexGendv = *(void**)&g_pfnActive_LogGlGetTexGendv;
            *(void**)&g_pfn_LogGlGetTexGenfv = *(void**)&g_pfnActive_LogGlGetTexGenfv;
            *(void**)&g_pfn_LogGlGetTexGeniv = *(void**)&g_pfnActive_LogGlGetTexGeniv;
            *(void**)&g_pfn_LogGlGetTexImage = *(void**)&g_pfnActive_LogGlGetTexImage;
            *(void**)&g_pfn_LogGlGetTexLevelParameterfv = *(void**)&g_pfnActive_LogGlGetTexLevelParameterfv;
            *(void**)&g_pfn_LogGlGetTexLevelParameteriv = *(void**)&g_pfnActive_LogGlGetTexLevelParameteriv;
            *(void**)&g_pfn_LogGlGetTexParameterfv = *(void**)&g_pfnActive_LogGlGetTexParameterfv;
            *(void**)&g_pfn_LogGlGetTexParameteriv = *(void**)&g_pfnActive_LogGlGetTexParameteriv;
            *(void**)&g_pfn_LogGlHint = *(void**)&g_pfnActive_LogGlHint;
            *(void**)&g_pfn_LogGlIndexMask = *(void**)&g_pfnActive_LogGlIndexMask;
            *(void**)&g_pfn_LogGlIndexPointer = *(void**)&g_pfnActive_LogGlIndexPointer;
            *(void**)&g_pfn_LogGlIndexd = *(void**)&g_pfnActive_LogGlIndexd;
            *(void**)&g_pfnActive_LogGlGetMapfv = (void*)LogGlGetMapfv;
            *(void**)&g_pfnActive_LogGlGetMapiv = (void*)LogGlGetMapiv;
            *(void**)&g_pfnActive_LogGlGetMaterialfv = (void*)LogGlGetMaterialfv;
            *(void**)&g_pfnActive_LogGlGetMaterialiv = (void*)LogGlGetMaterialiv;
            *(void**)&g_pfnActive_LogGlGetPixelMapfv = (void*)LogGlGetPixelMapfv;
            *(void**)&g_pfnActive_LogGlGetPixelMapuiv = (void*)LogGlGetPixelMapuiv;
            *(void**)&g_pfnActive_LogGlGetPixelMapusv = (void*)LogGlGetPixelMapusv;
            *(void**)&g_pfnActive_LogGlGetPointerv = (void*)LogGlGetPointerv;
            *(void**)&g_pfnActive_LogGlGetPolygonStipple = (void*)LogGlGetPolygonStipple;
            *(void**)&g_pfnActive_LogGlGetString = (void*)LogGlGetString;
            *(void**)&g_pfnActive_LogGlGetTexEnvfv = (void*)LogGlGetTexEnvfv;
            *(void**)&g_pfnActive_LogGlGetTexEnviv = (void*)LogGlGetTexEnviv;
            *(void**)&g_pfnActive_LogGlGetTexGendv = (void*)LogGlGetTexGendv;
            *(void**)&g_pfnActive_LogGlGetTexGenfv = (void*)LogGlGetTexGenfv;
            *(void**)&g_pfnActive_LogGlGetTexGeniv = (void*)LogGlGetTexGeniv;
            *(void**)&g_pfnActive_LogGlGetTexImage = (void*)LogGlGetTexImage;
            *(void**)&g_pfnActive_LogGlGetTexLevelParameterfv = (void*)LogGlGetTexLevelParameterfv;
            *(void**)&g_pfnActive_LogGlGetTexLevelParameteriv = (void*)LogGlGetTexLevelParameteriv;
            *(void**)&g_pfnActive_LogGlGetTexParameterfv = (void*)LogGlGetTexParameterfv;
            *(void**)&g_pfnActive_LogGlGetTexParameteriv = (void*)LogGlGetTexParameteriv;
            *(void**)&g_pfnActive_LogGlHint = (void*)LogGlHint;
            *(void**)&g_pfnActive_LogGlIndexMask = (void*)LogGlIndexMask;
            *(void**)&g_pfnActive_LogGlIndexPointer = (void*)LogGlIndexPointer;
            *(void**)&g_pfnActive_LogGlIndexd = (void*)LogGlIndexd;
            *(void**)&g_pfn_LogGlIndexdv = *(void**)&g_pfnActive_LogGlIndexdv;
            *(void**)&g_pfnActive_LogGlIndexdv = (void*)LogGlIndexdv;
            *(void**)&g_pfn_LogGlIndexf = *(void**)&g_pfnActive_LogGlIndexf;
            *(void**)&g_pfnActive_LogGlIndexf = (void*)LogGlIndexf;
            *(void**)&g_pfn_LogGlIndexfv = *(void**)&g_pfnActive_LogGlIndexfv;
            *(void**)&g_pfnActive_LogGlIndexfv = (void*)LogGlIndexfv;
            *(void**)&g_pfn_LogGlIndexi = *(void**)&g_pfnActive_LogGlIndexi;
            *(void**)&g_pfn_LogGlIndexiv = *(void**)&g_pfnActive_LogGlIndexiv;
            *(void**)&g_pfn_LogGlIndexs = *(void**)&g_pfnActive_LogGlIndexs;
            *(void**)&g_pfn_LogGlIndexsv = *(void**)&g_pfnActive_LogGlIndexsv;
            *(void**)&g_pfn_LogGlIndexub = *(void**)&g_pfnActive_LogGlIndexub;
            *(void**)&g_pfn_LogGlIndexubv = *(void**)&g_pfnActive_LogGlIndexubv;
            *(void**)&g_pfn_LogGlInitNames = *(void**)&g_pfnActive_LogGlInitNames;
            *(void**)&g_pfn_LogGlInterleavedArrays = *(void**)&g_pfnActive_LogGlInterleavedArrays;
            *(void**)&g_pfn_LogGlIsEnabled = *(void**)&g_pfnActive_LogGlIsEnabled;
            *(void**)&g_pfn_LogGlIsList = *(void**)&g_pfnActive_LogGlIsList;
            *(void**)&g_pfn_LogGlIsTexture = *(void**)&g_pfnActive_LogGlIsTexture;
            *(void**)&g_pfn_LogGlLightModelf = *(void**)&g_pfnActive_LogGlLightModelf;
            *(void**)&g_pfn_LogGlLightModelfv = *(void**)&g_pfnActive_LogGlLightModelfv;
            *(void**)&g_pfn_LogGlLightModeli = *(void**)&g_pfnActive_LogGlLightModeli;
            *(void**)&g_pfn_LogGlLightModeliv = *(void**)&g_pfnActive_LogGlLightModeliv;
            *(void**)&g_pfn_LogGlLightf = *(void**)&g_pfnActive_LogGlLightf;
            *(void**)&g_pfn_LogGlLightfv = *(void**)&g_pfnActive_LogGlLightfv;
            *(void**)&g_pfn_LogGlLighti = *(void**)&g_pfnActive_LogGlLighti;
            *(void**)&g_pfn_LogGlLightiv = *(void**)&g_pfnActive_LogGlLightiv;
            *(void**)&g_pfn_LogGlLineStipple = *(void**)&g_pfnActive_LogGlLineStipple;
            *(void**)&g_pfn_LogGlLineWidth = *(void**)&g_pfnActive_LogGlLineWidth;
            *(void**)&g_pfn_LogGlListBase = *(void**)&g_pfnActive_LogGlListBase;
            *(void**)&g_pfn_LogGlLoadIdentity = *(void**)&g_pfnActive_LogGlLoadIdentity;
            *(void**)&g_pfn_LogGlLoadMatrixd = *(void**)&g_pfnActive_LogGlLoadMatrixd;
            *(void**)&g_pfnActive_LogGlIndexi = (void*)LogGlIndexi;
            *(void**)&g_pfnActive_LogGlIndexiv = (void*)LogGlIndexiv;
            *(void**)&g_pfnActive_LogGlIndexs = (void*)LogGlIndexs;
            *(void**)&g_pfnActive_LogGlIndexsv = (void*)LogGlIndexsv;
            *(void**)&g_pfnActive_LogGlIndexub = (void*)LogGlIndexub;
            *(void**)&g_pfnActive_LogGlIndexubv = (void*)LogGlIndexubv;
            *(void**)&g_pfnActive_LogGlInitNames = (void*)LogGlInitNames;
            *(void**)&g_pfnActive_LogGlInterleavedArrays = (void*)LogGlInterleavedArrays;
            *(void**)&g_pfnActive_LogGlIsEnabled = (void*)LogGlIsEnabled;
            *(void**)&g_pfnActive_LogGlIsList = (void*)LogGlIsList;
            *(void**)&g_pfnActive_LogGlIsTexture = (void*)LogGlIsTexture;
            *(void**)&g_pfnActive_LogGlLightModelf = (void*)LogGlLightModelf;
            *(void**)&g_pfnActive_LogGlLightModelfv = (void*)LogGlLightModelfv;
            *(void**)&g_pfnActive_LogGlLightModeli = (void*)LogGlLightModeli;
            *(void**)&g_pfnActive_LogGlLightModeliv = (void*)LogGlLightModeliv;
            *(void**)&g_pfnActive_LogGlLightf = (void*)LogGlLightf;
            *(void**)&g_pfnActive_LogGlLightfv = (void*)LogGlLightfv;
            *(void**)&g_pfnActive_LogGlLighti = (void*)LogGlLighti;
            *(void**)&g_pfnActive_LogGlLightiv = (void*)LogGlLightiv;
            *(void**)&g_pfnActive_LogGlLineStipple = (void*)LogGlLineStipple;
            *(void**)&g_pfnActive_LogGlLineWidth = (void*)LogGlLineWidth;
            *(void**)&g_pfnActive_LogGlListBase = (void*)LogGlListBase;
            *(void**)&g_pfnActive_LogGlLoadIdentity = (void*)LogGlLoadIdentity;
            *(void**)&g_pfnActive_LogGlLoadMatrixd = (void*)LogGlLoadMatrixd;
            *(void**)&g_pfn_LogGlLoadMatrixf = *(void**)&g_pfnActive_LogGlLoadMatrixf;
            *(void**)&g_pfnActive_LogGlLoadMatrixf = (void*)LogGlLoadMatrixf;
            *(void**)&g_pfn_LogGlLoadName = *(void**)&g_pfnActive_LogGlLoadName;
            *(void**)&g_pfnActive_LogGlLoadName = (void*)LogGlLoadName;
            *(void**)&g_pfn_LogGlLogicOp = *(void**)&g_pfnActive_LogGlLogicOp;
            *(void**)&g_pfnActive_LogGlLogicOp = (void*)LogGlLogicOp;
            *(void**)&g_pfn_LogGlMap1d = *(void**)&g_pfnActive_LogGlMap1d;
            *(void**)&g_pfn_LogGlMap1f = *(void**)&g_pfnActive_LogGlMap1f;
            *(void**)&g_pfn_LogGlMap2d = *(void**)&g_pfnActive_LogGlMap2d;
            *(void**)&g_pfn_LogGlMap2f = *(void**)&g_pfnActive_LogGlMap2f;
            *(void**)&g_pfn_LogGlMapGrid1d = *(void**)&g_pfnActive_LogGlMapGrid1d;
            *(void**)&g_pfn_LogGlMapGrid1f = *(void**)&g_pfnActive_LogGlMapGrid1f;
            *(void**)&g_pfn_LogGlMapGrid2d = *(void**)&g_pfnActive_LogGlMapGrid2d;
            *(void**)&g_pfn_LogGlMapGrid2f = *(void**)&g_pfnActive_LogGlMapGrid2f;
            *(void**)&g_pfn_LogGlMaterialf = *(void**)&g_pfnActive_LogGlMaterialf;
            *(void**)&g_pfn_LogGlMaterialfv = *(void**)&g_pfnActive_LogGlMaterialfv;
            *(void**)&g_pfn_LogGlMateriali = *(void**)&g_pfnActive_LogGlMateriali;
            *(void**)&g_pfn_LogGlMaterialiv = *(void**)&g_pfnActive_LogGlMaterialiv;
            *(void**)&g_pfn_LogGlMatrixMode = *(void**)&g_pfnActive_LogGlMatrixMode;
            *(void**)&g_pfn_LogGlMultMatrixd = *(void**)&g_pfnActive_LogGlMultMatrixd;
            *(void**)&g_pfn_LogGlMultMatrixf = *(void**)&g_pfnActive_LogGlMultMatrixf;
            *(void**)&g_pfn_FormatGlListModeName = *(void**)&g_pfnActive_FormatGlListModeName;
            *(void**)&g_pfn_LogGlNormal3b = *(void**)&g_pfnActive_LogGlNormal3b;
            *(void**)&g_pfn_LogGlNormal3bv = *(void**)&g_pfnActive_LogGlNormal3bv;
            *(void**)&g_pfn_LogGlNormal3d = *(void**)&g_pfnActive_LogGlNormal3d;
            *(void**)&g_pfn_LogGlNormal3dv = *(void**)&g_pfnActive_LogGlNormal3dv;
            *(void**)&g_pfn_LogGlNormal3f = *(void**)&g_pfnActive_LogGlNormal3f;
            *(void**)&g_pfn_LogGlNormal3fv = *(void**)&g_pfnActive_LogGlNormal3fv;
            *(void**)&g_pfn_LogGlNormal3i = *(void**)&g_pfnActive_LogGlNormal3i;
            *(void**)&g_pfn_LogGlNormal3iv = *(void**)&g_pfnActive_LogGlNormal3iv;
            *(void**)&g_pfnActive_LogGlMap1d = (void*)LogGlMap1d;
            *(void**)&g_pfnActive_LogGlMap1f = (void*)LogGlMap1f;
            *(void**)&g_pfnActive_LogGlMap2d = (void*)LogGlMap2d;
            *(void**)&g_pfnActive_LogGlMap2f = (void*)LogGlMap2f;
            *(void**)&g_pfnActive_LogGlMapGrid1d = (void*)LogGlMapGrid1d;
            *(void**)&g_pfnActive_LogGlMapGrid1f = (void*)LogGlMapGrid1f;
            *(void**)&g_pfnActive_LogGlMapGrid2d = (void*)LogGlMapGrid2d;
            *(void**)&g_pfnActive_LogGlMapGrid2f = (void*)LogGlMapGrid2f;
            *(void**)&g_pfnActive_LogGlMaterialf = (void*)LogGlMaterialf;
            *(void**)&g_pfnActive_LogGlMaterialfv = (void*)LogGlMaterialfv;
            *(void**)&g_pfnActive_LogGlMateriali = (void*)LogGlMateriali;
            *(void**)&g_pfnActive_LogGlMaterialiv = (void*)LogGlMaterialiv;
            *(void**)&g_pfnActive_LogGlMatrixMode = (void*)LogGlMatrixMode;
            *(void**)&g_pfnActive_LogGlMultMatrixd = (void*)LogGlMultMatrixd;
            *(void**)&g_pfnActive_LogGlMultMatrixf = (void*)LogGlMultMatrixf;
            *(void**)&g_pfnActive_FormatGlListModeName = (void*)FormatGlListModeName;
            *(void**)&g_pfnActive_LogGlNormal3b = (void*)LogGlNormal3b;
            *(void**)&g_pfnActive_LogGlNormal3bv = (void*)LogGlNormal3bv;
            *(void**)&g_pfnActive_LogGlNormal3d = (void*)LogGlNormal3d;
            *(void**)&g_pfnActive_LogGlNormal3dv = (void*)LogGlNormal3dv;
            *(void**)&g_pfnActive_LogGlNormal3f = (void*)LogGlNormal3f;
            *(void**)&g_pfnActive_LogGlNormal3fv = (void*)LogGlNormal3fv;
            *(void**)&g_pfnActive_LogGlNormal3i = (void*)LogGlNormal3i;
            *(void**)&g_pfnActive_LogGlNormal3iv = (void*)LogGlNormal3iv;
            *(void**)&g_pfn_LogGlNormal3s = *(void**)&g_pfnActive_LogGlNormal3s;
            *(void**)&g_pfnActive_LogGlNormal3s = (void*)LogGlNormal3s;
            *(void**)&g_pfn_LogGlNormal3sv = *(void**)&g_pfnActive_LogGlNormal3sv;
            *(void**)&g_pfnActive_LogGlNormal3sv = (void*)LogGlNormal3sv;
            *(void**)&g_pfn_FormatGlPixelTypeName = *(void**)&g_pfnActive_FormatGlPixelTypeName;
            *(void**)&g_pfnActive_FormatGlPixelTypeName = (void*)FormatGlPixelTypeName;
            *(void**)&g_pfn_LogGlOrtho = *(void**)&g_pfnActive_LogGlOrtho;
            *(void**)&g_pfn_LogGlPassThrough = *(void**)&g_pfnActive_LogGlPassThrough;
            *(void**)&g_pfn_LogGlPixelMapfv = *(void**)&g_pfnActive_LogGlPixelMapfv;
            *(void**)&g_pfn_LogGlPixelMapuiv = *(void**)&g_pfnActive_LogGlPixelMapuiv;
            *(void**)&g_pfn_LogGlPixelMapusv = *(void**)&g_pfnActive_LogGlPixelMapusv;
            *(void**)&g_pfn_LogGlPixelStoref = *(void**)&g_pfnActive_LogGlPixelStoref;
            *(void**)&g_pfn_LogGlPixelStorei = *(void**)&g_pfnActive_LogGlPixelStorei;
            *(void**)&g_pfn_LogGlPixelTransferf = *(void**)&g_pfnActive_LogGlPixelTransferf;
            *(void**)&g_pfn_LogGlPixelTransferi = *(void**)&g_pfnActive_LogGlPixelTransferi;
            *(void**)&g_pfn_LogGlPixelZoom = *(void**)&g_pfnActive_LogGlPixelZoom;
            *(void**)&g_pfn_LogGlPointSize = *(void**)&g_pfnActive_LogGlPointSize;
            *(void**)&g_pfn_LogGlPolygonMode = *(void**)&g_pfnActive_LogGlPolygonMode;
            *(void**)&g_pfn_LogGlPolygonOffset = *(void**)&g_pfnActive_LogGlPolygonOffset;
            *(void**)&g_pfn_LogGlPolygonStipple = *(void**)&g_pfnActive_LogGlPolygonStipple;
            *(void**)&g_pfn_LogGlPopAttrib = *(void**)&g_pfnActive_LogGlPopAttrib;
            *(void**)&g_pfn_LogGlPopClientAttrib = *(void**)&g_pfnActive_LogGlPopClientAttrib;
            *(void**)&g_pfn_LogGlPopMatrix = *(void**)&g_pfnActive_LogGlPopMatrix;
            *(void**)&g_pfn_LogGlPopName = *(void**)&g_pfnActive_LogGlPopName;
            *(void**)&g_pfn_LogGlPrioritizeTextures = *(void**)&g_pfnActive_LogGlPrioritizeTextures;
            *(void**)&g_pfn_LogGlPushAttrib = *(void**)&g_pfnActive_LogGlPushAttrib;
            *(void**)&g_pfn_LogGlPushClientAttrib = *(void**)&g_pfnActive_LogGlPushClientAttrib;
            *(void**)&g_pfn_LogGlPushMatrix = *(void**)&g_pfnActive_LogGlPushMatrix;
            *(void**)&g_pfn_LogGlPushName = *(void**)&g_pfnActive_LogGlPushName;
            *(void**)&g_pfn_LogGlRasterPos2d = *(void**)&g_pfnActive_LogGlRasterPos2d;
            *(void**)&g_pfnActive_LogGlOrtho = (void*)LogGlOrtho;
            *(void**)&g_pfnActive_LogGlPassThrough = (void*)LogGlPassThrough;
            *(void**)&g_pfnActive_LogGlPixelMapfv = (void*)LogGlPixelMapfv;
            *(void**)&g_pfnActive_LogGlPixelMapuiv = (void*)LogGlPixelMapuiv;
            *(void**)&g_pfnActive_LogGlPixelMapusv = (void*)LogGlPixelMapusv;
            *(void**)&g_pfnActive_LogGlPixelStoref = (void*)LogGlPixelStoref;
            *(void**)&g_pfnActive_LogGlPixelStorei = (void*)LogGlPixelStorei;
            *(void**)&g_pfnActive_LogGlPixelTransferf = (void*)LogGlPixelTransferf;
            *(void**)&g_pfnActive_LogGlPixelTransferi = (void*)LogGlPixelTransferi;
            *(void**)&g_pfnActive_LogGlPixelZoom = (void*)LogGlPixelZoom;
            *(void**)&g_pfnActive_LogGlPointSize = (void*)LogGlPointSize;
            *(void**)&g_pfnActive_LogGlPolygonMode = (void*)LogGlPolygonMode;
            *(void**)&g_pfnActive_LogGlPolygonOffset = (void*)LogGlPolygonOffset;
            *(void**)&g_pfnActive_LogGlPolygonStipple = (void*)LogGlPolygonStipple;
            *(void**)&g_pfnActive_LogGlPopAttrib = (void*)LogGlPopAttrib;
            *(void**)&g_pfnActive_LogGlPopClientAttrib = (void*)LogGlPopClientAttrib;
            *(void**)&g_pfnActive_LogGlPopMatrix = (void*)LogGlPopMatrix;
            *(void**)&g_pfnActive_LogGlPopName = (void*)LogGlPopName;
            *(void**)&g_pfnActive_LogGlPrioritizeTextures = (void*)LogGlPrioritizeTextures;
            *(void**)&g_pfnActive_LogGlPushAttrib = (void*)LogGlPushAttrib;
            *(void**)&g_pfnActive_LogGlPushClientAttrib = (void*)LogGlPushClientAttrib;
            *(void**)&g_pfnActive_LogGlPushMatrix = (void*)LogGlPushMatrix;
            *(void**)&g_pfnActive_LogGlPushName = (void*)LogGlPushName;
            *(void**)&g_pfnActive_LogGlRasterPos2d = (void*)LogGlRasterPos2d;
            *(void**)&g_pfn_LogGlRasterPos2dv = *(void**)&g_pfnActive_LogGlRasterPos2dv;
            *(void**)&g_pfnActive_LogGlRasterPos2dv = (void*)LogGlRasterPos2dv;
            *(void**)&g_pfn_LogGlRasterPos2f = *(void**)&g_pfnActive_LogGlRasterPos2f;
            *(void**)&g_pfnActive_LogGlRasterPos2f = (void*)LogGlRasterPos2f;
            *(void**)&g_pfn_LogGlRasterPos2fv = *(void**)&g_pfnActive_LogGlRasterPos2fv;
            *(void**)&g_pfnActive_LogGlRasterPos2fv = (void*)LogGlRasterPos2fv;
            *(void**)&g_pfn_LogGlRasterPos2i = *(void**)&g_pfnActive_LogGlRasterPos2i;
            *(void**)&g_pfn_LogGlRasterPos2iv = *(void**)&g_pfnActive_LogGlRasterPos2iv;
            *(void**)&g_pfn_LogGlRasterPos2s = *(void**)&g_pfnActive_LogGlRasterPos2s;
            *(void**)&g_pfn_LogGlRasterPos2sv = *(void**)&g_pfnActive_LogGlRasterPos2sv;
            *(void**)&g_pfn_LogGlRasterPos3d = *(void**)&g_pfnActive_LogGlRasterPos3d;
            *(void**)&g_pfn_LogGlRasterPos3dv = *(void**)&g_pfnActive_LogGlRasterPos3dv;
            *(void**)&g_pfn_LogGlRasterPos3f = *(void**)&g_pfnActive_LogGlRasterPos3f;
            *(void**)&g_pfn_LogGlRasterPos3fv = *(void**)&g_pfnActive_LogGlRasterPos3fv;
            *(void**)&g_pfn_LogGlRasterPos3i = *(void**)&g_pfnActive_LogGlRasterPos3i;
            *(void**)&g_pfn_LogGlRasterPos3iv = *(void**)&g_pfnActive_LogGlRasterPos3iv;
            *(void**)&g_pfn_LogGlRasterPos3s = *(void**)&g_pfnActive_LogGlRasterPos3s;
            *(void**)&g_pfn_LogGlRasterPos3sv = *(void**)&g_pfnActive_LogGlRasterPos3sv;
            *(void**)&g_pfn_LogGlRasterPos4d = *(void**)&g_pfnActive_LogGlRasterPos4d;
            *(void**)&g_pfn_LogGlRasterPos4dv = *(void**)&g_pfnActive_LogGlRasterPos4dv;
            *(void**)&g_pfn_LogGlRasterPos4f = *(void**)&g_pfnActive_LogGlRasterPos4f;
            *(void**)&g_pfn_LogGlRasterPos4fv = *(void**)&g_pfnActive_LogGlRasterPos4fv;
            *(void**)&g_pfn_LogGlRasterPos4i = *(void**)&g_pfnActive_LogGlRasterPos4i;
            *(void**)&g_pfn_LogGlRasterPos4iv = *(void**)&g_pfnActive_LogGlRasterPos4iv;
            *(void**)&g_pfn_LogGlRasterPos4s = *(void**)&g_pfnActive_LogGlRasterPos4s;
            *(void**)&g_pfn_LogGlRasterPos4sv = *(void**)&g_pfnActive_LogGlRasterPos4sv;
            *(void**)&g_pfn_LogGlReadBuffer = *(void**)&g_pfnActive_LogGlReadBuffer;
            *(void**)&g_pfn_LogGlReadPixels = *(void**)&g_pfnActive_LogGlReadPixels;
            *(void**)&g_pfn_LogGlRectd = *(void**)&g_pfnActive_LogGlRectd;
            *(void**)&g_pfn_LogGlRectdv = *(void**)&g_pfnActive_LogGlRectdv;
            *(void**)&g_pfnActive_LogGlRasterPos2i = (void*)LogGlRasterPos2i;
            *(void**)&g_pfnActive_LogGlRasterPos2iv = (void*)LogGlRasterPos2iv;
            *(void**)&g_pfnActive_LogGlRasterPos2s = (void*)LogGlRasterPos2s;
            *(void**)&g_pfnActive_LogGlRasterPos2sv = (void*)LogGlRasterPos2sv;
            *(void**)&g_pfnActive_LogGlRasterPos3d = (void*)LogGlRasterPos3d;
            *(void**)&g_pfnActive_LogGlRasterPos3dv = (void*)LogGlRasterPos3dv;
            *(void**)&g_pfnActive_LogGlRasterPos3f = (void*)LogGlRasterPos3f;
            *(void**)&g_pfnActive_LogGlRasterPos3fv = (void*)LogGlRasterPos3fv;
            *(void**)&g_pfnActive_LogGlRasterPos3i = (void*)LogGlRasterPos3i;
            *(void**)&g_pfnActive_LogGlRasterPos3iv = (void*)LogGlRasterPos3iv;
            *(void**)&g_pfnActive_LogGlRasterPos3s = (void*)LogGlRasterPos3s;
            *(void**)&g_pfnActive_LogGlRasterPos3sv = (void*)LogGlRasterPos3sv;
            *(void**)&g_pfnActive_LogGlRasterPos4d = (void*)LogGlRasterPos4d;
            *(void**)&g_pfnActive_LogGlRasterPos4dv = (void*)LogGlRasterPos4dv;
            *(void**)&g_pfnActive_LogGlRasterPos4f = (void*)LogGlRasterPos4f;
            *(void**)&g_pfnActive_LogGlRasterPos4fv = (void*)LogGlRasterPos4fv;
            *(void**)&g_pfnActive_LogGlRasterPos4i = (void*)LogGlRasterPos4i;
            *(void**)&g_pfnActive_LogGlRasterPos4iv = (void*)LogGlRasterPos4iv;
            *(void**)&g_pfnActive_LogGlRasterPos4s = (void*)LogGlRasterPos4s;
            *(void**)&g_pfnActive_LogGlRasterPos4sv = (void*)LogGlRasterPos4sv;
            *(void**)&g_pfnActive_LogGlReadBuffer = (void*)LogGlReadBuffer;
            *(void**)&g_pfnActive_LogGlReadPixels = (void*)LogGlReadPixels;
            *(void**)&g_pfnActive_LogGlRectd = (void*)LogGlRectd;
            *(void**)&g_pfnActive_LogGlRectdv = (void*)LogGlRectdv;
            *(void**)&g_pfn_LogGlRectf = *(void**)&g_pfnActive_LogGlRectf;
            *(void**)&g_pfnActive_LogGlRectf = (void*)LogGlRectf;
            *(void**)&g_pfn_LogGlRectfv = *(void**)&g_pfnActive_LogGlRectfv;
            *(void**)&g_pfnActive_LogGlRectfv = (void*)LogGlRectfv;
            *(void**)&g_pfn_LogGlRecti = *(void**)&g_pfnActive_LogGlRecti;
            *(void**)&g_pfnActive_LogGlRecti = (void*)LogGlRecti;
            *(void**)&g_pfn_LogGlRectiv = *(void**)&g_pfnActive_LogGlRectiv;
            *(void**)&g_pfn_LogGlRects = *(void**)&g_pfnActive_LogGlRects;
            *(void**)&g_pfn_LogGlRectsv = *(void**)&g_pfnActive_LogGlRectsv;
            *(void**)&g_pfn_LogGlRenderMode = *(void**)&g_pfnActive_LogGlRenderMode;
            *(void**)&g_pfn_LogGlRotated = *(void**)&g_pfnActive_LogGlRotated;
            *(void**)&g_pfn_LogGlRotatef = *(void**)&g_pfnActive_LogGlRotatef;
            *(void**)&g_pfn_LogGlScaled = *(void**)&g_pfnActive_LogGlScaled;
            *(void**)&g_pfn_LogGlScalef = *(void**)&g_pfnActive_LogGlScalef;
            *(void**)&g_pfn_LogGlScissor = *(void**)&g_pfnActive_LogGlScissor;
            *(void**)&g_pfn_LogGlSelectBuffer = *(void**)&g_pfnActive_LogGlSelectBuffer;
            *(void**)&g_pfn_LogGlShadeModel = *(void**)&g_pfnActive_LogGlShadeModel;
            *(void**)&g_pfn_LogGlStencilFunc = *(void**)&g_pfnActive_LogGlStencilFunc;
            *(void**)&g_pfn_LogGlStencilMask = *(void**)&g_pfnActive_LogGlStencilMask;
            *(void**)&g_pfn_LogGlStencilOp = *(void**)&g_pfnActive_LogGlStencilOp;
            *(void**)&g_pfn_LogGlTexCoord1d = *(void**)&g_pfnActive_LogGlTexCoord1d;
            *(void**)&g_pfn_LogGlTexCoord1dv = *(void**)&g_pfnActive_LogGlTexCoord1dv;
            *(void**)&g_pfn_LogGlTexCoord1f = *(void**)&g_pfnActive_LogGlTexCoord1f;
            *(void**)&g_pfn_LogGlTexCoord1fv = *(void**)&g_pfnActive_LogGlTexCoord1fv;
            *(void**)&g_pfn_LogGlTexCoord1i = *(void**)&g_pfnActive_LogGlTexCoord1i;
            *(void**)&g_pfn_LogGlTexCoord1iv = *(void**)&g_pfnActive_LogGlTexCoord1iv;
            *(void**)&g_pfn_LogGlTexCoord1s = *(void**)&g_pfnActive_LogGlTexCoord1s;
            *(void**)&g_pfn_LogGlTexCoord1sv = *(void**)&g_pfnActive_LogGlTexCoord1sv;
            *(void**)&g_pfn_LogGlTexCoord2d = *(void**)&g_pfnActive_LogGlTexCoord2d;
            *(void**)&g_pfn_LogGlTexCoord2dv = *(void**)&g_pfnActive_LogGlTexCoord2dv;
            *(void**)&g_pfnActive_LogGlRectiv = (void*)LogGlRectiv;
            *(void**)&g_pfnActive_LogGlRects = (void*)LogGlRects;
            *(void**)&g_pfnActive_LogGlRectsv = (void*)LogGlRectsv;
            *(void**)&g_pfnActive_LogGlRenderMode = (void*)LogGlRenderMode;
            *(void**)&g_pfnActive_LogGlRotated = (void*)LogGlRotated;
            *(void**)&g_pfnActive_LogGlRotatef = (void*)LogGlRotatef;
            *(void**)&g_pfnActive_LogGlScaled = (void*)LogGlScaled;
            *(void**)&g_pfnActive_LogGlScalef = (void*)LogGlScalef;
            *(void**)&g_pfnActive_LogGlScissor = (void*)LogGlScissor;
            *(void**)&g_pfnActive_LogGlSelectBuffer = (void*)LogGlSelectBuffer;
            *(void**)&g_pfnActive_LogGlShadeModel = (void*)LogGlShadeModel;
            *(void**)&g_pfnActive_LogGlStencilFunc = (void*)LogGlStencilFunc;
            *(void**)&g_pfnActive_LogGlStencilMask = (void*)LogGlStencilMask;
            *(void**)&g_pfnActive_LogGlStencilOp = (void*)LogGlStencilOp;
            *(void**)&g_pfnActive_LogGlTexCoord1d = (void*)LogGlTexCoord1d;
            *(void**)&g_pfnActive_LogGlTexCoord1dv = (void*)LogGlTexCoord1dv;
            *(void**)&g_pfnActive_LogGlTexCoord1f = (void*)LogGlTexCoord1f;
            *(void**)&g_pfnActive_LogGlTexCoord1fv = (void*)LogGlTexCoord1fv;
            *(void**)&g_pfnActive_LogGlTexCoord1i = (void*)LogGlTexCoord1i;
            *(void**)&g_pfnActive_LogGlTexCoord1iv = (void*)LogGlTexCoord1iv;
            *(void**)&g_pfnActive_LogGlTexCoord1s = (void*)LogGlTexCoord1s;
            *(void**)&g_pfnActive_LogGlTexCoord1sv = (void*)LogGlTexCoord1sv;
            *(void**)&g_pfnActive_LogGlTexCoord2d = (void*)LogGlTexCoord2d;
            *(void**)&g_pfnActive_LogGlTexCoord2dv = (void*)LogGlTexCoord2dv;
            *(void**)&g_pfn_LogGlTexCoord2f = *(void**)&g_pfnActive_LogGlTexCoord2f;
            *(void**)&g_pfnActive_LogGlTexCoord2f = (void*)LogGlTexCoord2f;
            *(void**)&g_pfn_LogGlTexCoord2fv = *(void**)&g_pfnActive_LogGlTexCoord2fv;
            *(void**)&g_pfnActive_LogGlTexCoord2fv = (void*)LogGlTexCoord2fv;
            *(void**)&g_pfn_LogGlTexCoord2i = *(void**)&g_pfnActive_LogGlTexCoord2i;
            *(void**)&g_pfnActive_LogGlTexCoord2i = (void*)LogGlTexCoord2i;
            *(void**)&g_pfn_LogGlTexCoord2iv = *(void**)&g_pfnActive_LogGlTexCoord2iv;
            *(void**)&g_pfn_LogGlTexCoord2s = *(void**)&g_pfnActive_LogGlTexCoord2s;
            *(void**)&g_pfn_LogGlTexCoord2sv = *(void**)&g_pfnActive_LogGlTexCoord2sv;
            *(void**)&g_pfn_LogGlTexCoord3d = *(void**)&g_pfnActive_LogGlTexCoord3d;
            *(void**)&g_pfn_LogGlTexCoord3dv = *(void**)&g_pfnActive_LogGlTexCoord3dv;
            *(void**)&g_pfn_LogGlTexCoord3f = *(void**)&g_pfnActive_LogGlTexCoord3f;
            *(void**)&g_pfn_LogGlTexCoord3fv = *(void**)&g_pfnActive_LogGlTexCoord3fv;
            *(void**)&g_pfn_LogGlTexCoord3i = *(void**)&g_pfnActive_LogGlTexCoord3i;
            *(void**)&g_pfn_LogGlTexCoord3iv = *(void**)&g_pfnActive_LogGlTexCoord3iv;
            *(void**)&g_pfn_LogGlTexCoord3s = *(void**)&g_pfnActive_LogGlTexCoord3s;
            *(void**)&g_pfn_LogGlTexCoord3sv = *(void**)&g_pfnActive_LogGlTexCoord3sv;
            *(void**)&g_pfn_LogGlTexCoord4d = *(void**)&g_pfnActive_LogGlTexCoord4d;
            *(void**)&g_pfn_LogGlTexCoord4dv = *(void**)&g_pfnActive_LogGlTexCoord4dv;
            *(void**)&g_pfn_LogGlTexCoord4f = *(void**)&g_pfnActive_LogGlTexCoord4f;
            *(void**)&g_pfn_LogGlTexCoord4fv = *(void**)&g_pfnActive_LogGlTexCoord4fv;
            *(void**)&g_pfn_LogGlTexCoord4i = *(void**)&g_pfnActive_LogGlTexCoord4i;
            *(void**)&g_pfn_LogGlTexCoord4iv = *(void**)&g_pfnActive_LogGlTexCoord4iv;
            *(void**)&g_pfn_LogGlTexCoord4s = *(void**)&g_pfnActive_LogGlTexCoord4s;
            *(void**)&g_pfn_LogGlTexCoord4sv = *(void**)&g_pfnActive_LogGlTexCoord4sv;
            *(void**)&g_pfn_LogGlTexCoordPointer = *(void**)&g_pfnActive_LogGlTexCoordPointer;
            *(void**)&g_pfn_LogGlTexEnvf = *(void**)&g_pfnActive_LogGlTexEnvf;
            *(void**)&g_pfn_LogGlTexEnvfv = *(void**)&g_pfnActive_LogGlTexEnvfv;
            *(void**)&g_pfn_LogGlTexEnvi = *(void**)&g_pfnActive_LogGlTexEnvi;
            *(void**)&g_pfn_LogGlTexEnviv = *(void**)&g_pfnActive_LogGlTexEnviv;
            *(void**)&g_pfnActive_LogGlTexCoord2iv = (void*)LogGlTexCoord2iv;
            *(void**)&g_pfnActive_LogGlTexCoord2s = (void*)LogGlTexCoord2s;
            *(void**)&g_pfnActive_LogGlTexCoord2sv = (void*)LogGlTexCoord2sv;
            *(void**)&g_pfnActive_LogGlTexCoord3d = (void*)LogGlTexCoord3d;
            *(void**)&g_pfnActive_LogGlTexCoord3dv = (void*)LogGlTexCoord3dv;
            *(void**)&g_pfnActive_LogGlTexCoord3f = (void*)LogGlTexCoord3f;
            *(void**)&g_pfnActive_LogGlTexCoord3fv = (void*)LogGlTexCoord3fv;
            *(void**)&g_pfnActive_LogGlTexCoord3i = (void*)LogGlTexCoord3i;
            *(void**)&g_pfnActive_LogGlTexCoord3iv = (void*)LogGlTexCoord3iv;
            *(void**)&g_pfnActive_LogGlTexCoord3s = (void*)LogGlTexCoord3s;
            *(void**)&g_pfnActive_LogGlTexCoord3sv = (void*)LogGlTexCoord3sv;
            *(void**)&g_pfnActive_LogGlTexCoord4d = (void*)LogGlTexCoord4d;
            *(void**)&g_pfnActive_LogGlTexCoord4dv = (void*)LogGlTexCoord4dv;
            *(void**)&g_pfnActive_LogGlTexCoord4f = (void*)LogGlTexCoord4f;
            *(void**)&g_pfnActive_LogGlTexCoord4fv = (void*)LogGlTexCoord4fv;
            *(void**)&g_pfnActive_LogGlTexCoord4i = (void*)LogGlTexCoord4i;
            *(void**)&g_pfnActive_LogGlTexCoord4iv = (void*)LogGlTexCoord4iv;
            *(void**)&g_pfnActive_LogGlTexCoord4s = (void*)LogGlTexCoord4s;
            *(void**)&g_pfnActive_LogGlTexCoord4sv = (void*)LogGlTexCoord4sv;
            *(void**)&g_pfnActive_LogGlTexCoordPointer = (void*)LogGlTexCoordPointer;
            *(void**)&g_pfnActive_LogGlTexEnvf = (void*)LogGlTexEnvf;
            *(void**)&g_pfnActive_LogGlTexEnvfv = (void*)LogGlTexEnvfv;
            *(void**)&g_pfnActive_LogGlTexEnvi = (void*)LogGlTexEnvi;
            *(void**)&g_pfnActive_LogGlTexEnviv = (void*)LogGlTexEnviv;
            *(void**)&g_pfn_LogGlTexGend = *(void**)&g_pfnActive_LogGlTexGend;
            *(void**)&g_pfnActive_LogGlTexGend = (void*)LogGlTexGend;
            *(void**)&g_pfn_LogGlTexGendv = *(void**)&g_pfnActive_LogGlTexGendv;
            *(void**)&g_pfnActive_LogGlTexGendv = (void*)LogGlTexGendv;
            *(void**)&g_pfn_LogGlTexGenf = *(void**)&g_pfnActive_LogGlTexGenf;
            *(void**)&g_pfnActive_LogGlTexGenf = (void*)LogGlTexGenf;
            *(void**)&g_pfn_LogGlTexGenfv = *(void**)&g_pfnActive_LogGlTexGenfv;
            *(void**)&g_pfn_LogGlTexGeni = *(void**)&g_pfnActive_LogGlTexGeni;
            *(void**)&g_pfn_LogGlTexGeniv = *(void**)&g_pfnActive_LogGlTexGeniv;
            *(void**)&g_pfn_LogGlTexImage1D = *(void**)&g_pfnActive_LogGlTexImage1D;
            *(void**)&g_pfn_LogGlTexImage2D = *(void**)&g_pfnActive_LogGlTexImage2D;
            *(void**)&g_pfn_LogGlTexParameterf = *(void**)&g_pfnActive_LogGlTexParameterf;
            *(void**)&g_pfn_LogGlTexParameterfv = *(void**)&g_pfnActive_LogGlTexParameterfv;
            *(void**)&g_pfn_LogGlTexParameteri = *(void**)&g_pfnActive_LogGlTexParameteri;
            *(void**)&g_pfn_LogGlTexParameteriv = *(void**)&g_pfnActive_LogGlTexParameteriv;
            *(void**)&g_pfn_LogGlTexSubImage1D = *(void**)&g_pfnActive_LogGlTexSubImage1D;
            *(void**)&g_pfn_LogGlTexSubImage2D = *(void**)&g_pfnActive_LogGlTexSubImage2D;
            *(void**)&g_pfn_LogGlTranslated = *(void**)&g_pfnActive_LogGlTranslated;
            *(void**)&g_pfn_LogGlTranslatef = *(void**)&g_pfnActive_LogGlTranslatef;
            *(void**)&g_pfn_LogGlVertex2d = *(void**)&g_pfnActive_LogGlVertex2d;
            *(void**)&g_pfn_LogGlVertex2dv = *(void**)&g_pfnActive_LogGlVertex2dv;
            *(void**)&g_pfn_LogGlVertex2f = *(void**)&g_pfnActive_LogGlVertex2f;
            *(void**)&g_pfn_LogGlVertex2fv = *(void**)&g_pfnActive_LogGlVertex2fv;
            *(void**)&g_pfn_LogGlVertex2i = *(void**)&g_pfnActive_LogGlVertex2i;
            *(void**)&g_pfn_LogGlVertex2iv = *(void**)&g_pfnActive_LogGlVertex2iv;
            *(void**)&g_pfn_LogGlVertex2s = *(void**)&g_pfnActive_LogGlVertex2s;
            *(void**)&g_pfn_LogGlVertex2sv = *(void**)&g_pfnActive_LogGlVertex2sv;
            *(void**)&g_pfn_LogGlVertex3d = *(void**)&g_pfnActive_LogGlVertex3d;
            *(void**)&g_pfn_LogGlVertex3dv = *(void**)&g_pfnActive_LogGlVertex3dv;
            *(void**)&g_pfn_LogGlVertex3f = *(void**)&g_pfnActive_LogGlVertex3f;
            *(void**)&g_pfnActive_LogGlTexGenfv = (void*)LogGlTexGenfv;
            *(void**)&g_pfnActive_LogGlTexGeni = (void*)LogGlTexGeni;
            *(void**)&g_pfnActive_LogGlTexGeniv = (void*)LogGlTexGeniv;
            *(void**)&g_pfnActive_LogGlTexImage1D = (void*)LogGlTexImage1D;
            *(void**)&g_pfnActive_LogGlTexImage2D = (void*)LogGlTexImage2D;
            *(void**)&g_pfnActive_LogGlTexParameterf = (void*)LogGlTexParameterf;
            *(void**)&g_pfnActive_LogGlTexParameterfv = (void*)LogGlTexParameterfv;
            *(void**)&g_pfnActive_LogGlTexParameteri = (void*)LogGlTexParameteri;
            *(void**)&g_pfnActive_LogGlTexParameteriv = (void*)LogGlTexParameteriv;
            *(void**)&g_pfnActive_LogGlTexSubImage1D = (void*)LogGlTexSubImage1D;
            *(void**)&g_pfnActive_LogGlTexSubImage2D = (void*)LogGlTexSubImage2D;
            *(void**)&g_pfnActive_LogGlTranslated = (void*)LogGlTranslated;
            *(void**)&g_pfnActive_LogGlTranslatef = (void*)LogGlTranslatef;
            *(void**)&g_pfnActive_LogGlVertex2d = (void*)LogGlVertex2d;
            *(void**)&g_pfnActive_LogGlVertex2dv = (void*)LogGlVertex2dv;
            *(void**)&g_pfnActive_LogGlVertex2f = (void*)LogGlVertex2f;
            *(void**)&g_pfnActive_LogGlVertex2fv = (void*)LogGlVertex2fv;
            *(void**)&g_pfnActive_LogGlVertex2i = (void*)LogGlVertex2i;
            *(void**)&g_pfnActive_LogGlVertex2iv = (void*)LogGlVertex2iv;
            *(void**)&g_pfnActive_LogGlVertex2s = (void*)LogGlVertex2s;
            *(void**)&g_pfnActive_LogGlVertex2sv = (void*)LogGlVertex2sv;
            *(void**)&g_pfnActive_LogGlVertex3d = (void*)LogGlVertex3d;
            *(void**)&g_pfnActive_LogGlVertex3dv = (void*)LogGlVertex3dv;
            *(void**)&g_pfnActive_LogGlVertex3f = (void*)LogGlVertex3f;
            *(void**)&g_pfn_LogGlVertex3fv = *(void**)&g_pfnActive_LogGlVertex3fv;
            *(void**)&g_pfnActive_LogGlVertex3fv = (void*)LogGlVertex3fv;
            *(void**)&g_pfn_LogGlVertex3i = *(void**)&g_pfnActive_LogGlVertex3i;
            *(void**)&g_pfnActive_LogGlVertex3i = (void*)LogGlVertex3i;
            *(void**)&g_pfn_LogGlVertex3iv = *(void**)&g_pfnActive_LogGlVertex3iv;
            *(void**)&g_pfnActive_LogGlVertex3iv = (void*)LogGlVertex3iv;
            *(void**)&g_pfn_LogGlVertex3s = *(void**)&g_pfnActive_LogGlVertex3s;
            *(void**)&g_pfn_LogGlVertex3sv = *(void**)&g_pfnActive_LogGlVertex3sv;
            *(void**)&g_pfn_LogGlVertex4d = *(void**)&g_pfnActive_LogGlVertex4d;
            *(void**)&g_pfn_LogGlVertex4dv = *(void**)&g_pfnActive_LogGlVertex4dv;
            *(void**)&g_pfn_LogGlVertex4f = *(void**)&g_pfnActive_LogGlVertex4f;
            *(void**)&g_pfn_LogGlVertex4fv = *(void**)&g_pfnActive_LogGlVertex4fv;
            *(void**)&g_pfn_LogGlVertex4i = *(void**)&g_pfnActive_LogGlVertex4i;
            *(void**)&g_pfn_LogGlVertex4iv = *(void**)&g_pfnActive_LogGlVertex4iv;
            *(void**)&g_pfn_LogGlVertex4s = *(void**)&g_pfnActive_LogGlVertex4s;
            *(void**)&g_pfn_LogGlVertex4sv = *(void**)&g_pfnActive_LogGlVertex4sv;
            *(void**)&g_pfn_LogGlVertexPointer = *(void**)&g_pfnActive_LogGlVertexPointer;
            *(void**)&g_pfn_LogGlViewport = *(void**)&g_pfnActive_LogGlViewport;
            *(void**)&g_pfn_LogWglCopyContext = *(void**)&g_pfnActive_LogWglCopyContext;
            *(void**)&g_pfn_LogWglCreateContext = *(void**)&g_pfnActive_LogWglCreateContext;
            *(void**)&g_pfn_LogWglCreateLayerContext = *(void**)&g_pfnActive_LogWglCreateLayerContext;
            *(void**)&g_pfn_LogWglDeleteContext = *(void**)&g_pfnActive_LogWglDeleteContext;
            *(void**)&g_pfn_LogWglGetCurrentContext = *(void**)&g_pfnActive_LogWglGetCurrentContext;
            *(void**)&g_pfn_LogWglGetCurrentDC = *(void**)&g_pfnActive_LogWglGetCurrentDC;
            *(void**)&g_pfn_LogWglGetProcAddress = *(void**)&g_pfnActive_LogWglGetProcAddress;
            *(void**)&g_pfn_LogWglMakeCurrent = *(void**)&g_pfnActive_LogWglMakeCurrent;
            *(void**)&g_pfn_LogWglShareLists = *(void**)&g_pfnActive_LogWglShareLists;
            *(void**)&g_pfn_LogWglChoosePixelFormat = *(void**)&g_pfnActive_LogWglChoosePixelFormat;
            *(void**)&g_pfn_LogWglDescribePixelFormat = *(void**)&g_pfnActive_LogWglDescribePixelFormat;
            *(void**)&g_pfn_LogWglSetPixelFormat = *(void**)&g_pfnActive_LogWglSetPixelFormat;
            *(void**)&g_pfnActive_LogGlVertex3s = (void*)LogGlVertex3s;
            *(void**)&g_pfnActive_LogGlVertex3sv = (void*)LogGlVertex3sv;
            *(void**)&g_pfnActive_LogGlVertex4d = (void*)LogGlVertex4d;
            *(void**)&g_pfnActive_LogGlVertex4dv = (void*)LogGlVertex4dv;
            *(void**)&g_pfnActive_LogGlVertex4f = (void*)LogGlVertex4f;
            *(void**)&g_pfnActive_LogGlVertex4fv = (void*)LogGlVertex4fv;
            *(void**)&g_pfnActive_LogGlVertex4i = (void*)LogGlVertex4i;
            *(void**)&g_pfnActive_LogGlVertex4iv = (void*)LogGlVertex4iv;
            *(void**)&g_pfnActive_LogGlVertex4s = (void*)LogGlVertex4s;
            *(void**)&g_pfnActive_LogGlVertex4sv = (void*)LogGlVertex4sv;
            *(void**)&g_pfnActive_LogGlVertexPointer = (void*)LogGlVertexPointer;
            *(void**)&g_pfnActive_LogGlViewport = (void*)LogGlViewport;
            *(void**)&g_pfnActive_LogWglCopyContext = (void*)LogWglCopyContext;
            *(void**)&g_pfnActive_LogWglCreateContext = (void*)LogWglCreateContext;
            *(void**)&g_pfnActive_LogWglCreateLayerContext = (void*)LogWglCreateLayerContext;
            *(void**)&g_pfnActive_LogWglDeleteContext = (void*)LogWglDeleteContext;
            *(void**)&g_pfnActive_LogWglGetCurrentContext = (void*)LogWglGetCurrentContext;
            *(void**)&g_pfnActive_LogWglGetCurrentDC = (void*)LogWglGetCurrentDC;
            *(void**)&g_pfnActive_LogWglGetProcAddress = (void*)LogWglGetProcAddress;
            *(void**)&g_pfnActive_LogWglMakeCurrent = (void*)LogWglMakeCurrent;
            *(void**)&g_pfnActive_LogWglShareLists = (void*)LogWglShareLists;
            *(void**)&g_pfnActive_LogWglChoosePixelFormat = (void*)LogWglChoosePixelFormat;
            *(void**)&g_pfnActive_LogWglDescribePixelFormat = (void*)LogWglDescribePixelFormat;
            *(void**)&g_pfnActive_LogWglSetPixelFormat = (void*)LogWglSetPixelFormat;
            *(void**)&g_pfn_LogWglSwapBuffers = *(void**)&g_pfnActive_LogWglSwapBuffers;
            *(void**)&g_pfnActive_LogWglSwapBuffers = (void*)LogWglSwapBuffers;
            *(void**)&g_pfn_LogWglChoosePixelFormat_20065ea0 = *(void**)&g_pfnActive_LogWglChoosePixelFormat_20065ea0;
            *(void**)&g_pfnActive_LogWglChoosePixelFormat_20065ea0 = (void*)LogWglChoosePixelFormat_20065ea0;
            *(void**)&g_pfn_LogWglDescribePixelFormat_20065ed0 = *(void**)&g_pfnActive_LogWglDescribePixelFormat_20065ed0;
            *(void**)&g_pfnActive_LogWglDescribePixelFormat_20065ed0 = (void*)LogWglDescribePixelFormat_20065ed0;
            *(void**)&g_pfn_LogWglGetPixelFormat = *(void**)&g_pfnActive_LogWglGetPixelFormat;
            *(void**)&g_pfn_LogWglSetPixelFormat_20065f40 = *(void**)&g_pfnActive_LogWglSetPixelFormat_20065f40;
            *(void**)&g_pfn_LogWglSwapBuffers_20065f70 = *(void**)&g_pfnActive_LogWglSwapBuffers_20065f70;
            *(void**)&g_pfn_LogGlColorTableEXT = *(void**)&g_pfnActive_LogGlColorTableEXT;
            *(void**)&g_pfn_LogGlColorSubTableEXT = *(void**)&g_pfnActive_LogGlColorSubTableEXT;
            *(void**)&g_pfn_LogGlGetColorTableEXT = *(void**)&g_pfnActive_LogGlGetColorTableEXT;
            *(void**)&g_pfn_LogGlGetColorTableParameterivEXT = *(void**)&g_pfnActive_LogGlGetColorTableParameterivEXT;
            *(void**)&g_pfn_LogGlGetColorTableParameterfvEXT = *(void**)&g_pfnActive_LogGlGetColorTableParameterfvEXT;
            *(void**)&g_pfn_LogGlCompressedTexImage3DARB = *(void**)&g_pfnActive_LogGlCompressedTexImage3DARB;
            *(void**)&g_pfn_LogGlCompressedTexImage2DARB = *(void**)&g_pfnActive_LogGlCompressedTexImage2DARB;
            *(void**)&g_pfn_LogGlCompressedTexImage1DARB = *(void**)&g_pfnActive_LogGlCompressedTexImage1DARB;
            *(void**)&g_pfn_LogGlCompressedTexSubImage3DARB = *(void**)&g_pfnActive_LogGlCompressedTexSubImage3DARB;
            *(void**)&g_pfn_LogGlCompressedTexSubImage2DARB = *(void**)&g_pfnActive_LogGlCompressedTexSubImage2DARB;
            *(void**)&g_pfn_LogGlCompressedTexSubImage1DARB = *(void**)&g_pfnActive_LogGlCompressedTexSubImage1DARB;
            *(void**)&g_pfn_LogGlGetCompressedTexImageARB = *(void**)&g_pfnActive_LogGlGetCompressedTexImageARB;
            *(void**)&g_pfn_LogGlLockArraysEXT = *(void**)&g_pfnActive_LogGlLockArraysEXT;
            *(void**)&g_pfn_LogGlUnlockArraysEXT = *(void**)&g_pfnActive_LogGlUnlockArraysEXT;
            *(void**)&g_pfn_LogWglSwapIntervalEXT = *(void**)&g_pfnActive_LogWglSwapIntervalEXT;
            *(void**)&g_pfn_LogWglGetPixelFormatAttribivARB = *(void**)&g_pfnActive_LogWglGetPixelFormatAttribivARB;
            *(void**)&g_pfn_LogWglGetPixelFormatAttribfvARB = *(void**)&g_pfnActive_LogWglGetPixelFormatAttribfvARB;
            *(void**)&g_pfn_LogWglChoosePixelFormatARB = *(void**)&g_pfnActive_LogWglChoosePixelFormatARB;
            *(void**)&g_pfn_LogWglMakeContextCurrentARB = *(void**)&g_pfnActive_LogWglMakeContextCurrentARB;
            *(void**)&g_pfn_LogWglGetCurrentReadDCARB = *(void**)&g_pfnActive_LogWglGetCurrentReadDCARB;
            *(void**)&g_pfn_LogWglCreatePbufferARB = *(void**)&g_pfnActive_LogWglCreatePbufferARB;
            *(void**)&g_pfnActive_LogWglGetPixelFormat = (void*)LogWglGetPixelFormat;
            *(void**)&g_pfnActive_LogWglSetPixelFormat_20065f40 = (void*)LogWglSetPixelFormat_20065f40;
            *(void**)&g_pfnActive_LogWglSwapBuffers_20065f70 = (void*)LogWglSwapBuffers_20065f70;
            *(void**)&g_pfnActive_LogGlColorTableEXT = (void*)LogGlColorTableEXT;
            *(void**)&g_pfnActive_LogGlColorSubTableEXT = (void*)LogGlColorSubTableEXT;
            *(void**)&g_pfnActive_LogGlGetColorTableEXT = (void*)LogGlGetColorTableEXT;
            *(void**)&g_pfnActive_LogGlGetColorTableParameterivEXT = (void*)LogGlGetColorTableParameterivEXT;
            *(void**)&g_pfnActive_LogGlGetColorTableParameterfvEXT = (void*)LogGlGetColorTableParameterfvEXT;
            *(void**)&g_pfnActive_LogGlCompressedTexImage3DARB = (void*)LogGlCompressedTexImage3DARB;
            *(void**)&g_pfnActive_LogGlCompressedTexImage2DARB = (void*)LogGlCompressedTexImage2DARB;
            *(void**)&g_pfnActive_LogGlCompressedTexImage1DARB = (void*)LogGlCompressedTexImage1DARB;
            *(void**)&g_pfnActive_LogGlCompressedTexSubImage3DARB = (void*)LogGlCompressedTexSubImage3DARB;
            *(void**)&g_pfnActive_LogGlCompressedTexSubImage2DARB = (void*)LogGlCompressedTexSubImage2DARB;
            *(void**)&g_pfnActive_LogGlCompressedTexSubImage1DARB = (void*)LogGlCompressedTexSubImage1DARB;
            *(void**)&g_pfnActive_LogGlGetCompressedTexImageARB = (void*)LogGlGetCompressedTexImageARB;
            *(void**)&g_pfnActive_LogGlLockArraysEXT = (void*)LogGlLockArraysEXT;
            *(void**)&g_pfnActive_LogGlUnlockArraysEXT = (void*)LogGlUnlockArraysEXT;
            *(void**)&g_pfnActive_LogWglSwapIntervalEXT = (void*)LogWglSwapIntervalEXT;
            *(void**)&g_pfnActive_LogWglGetPixelFormatAttribivARB = (void*)LogWglGetPixelFormatAttribivARB;
            *(void**)&g_pfnActive_LogWglGetPixelFormatAttribfvARB = (void*)LogWglGetPixelFormatAttribfvARB;
            *(void**)&g_pfnActive_LogWglChoosePixelFormatARB = (void*)LogWglChoosePixelFormatARB;
            *(void**)&g_pfnActive_LogWglMakeContextCurrentARB = (void*)LogWglMakeContextCurrentARB;
            *(void**)&g_pfnActive_LogWglGetCurrentReadDCARB = (void*)LogWglGetCurrentReadDCARB;
            *(void**)&g_pfnActive_LogWglCreatePbufferARB = (void*)LogWglCreatePbufferARB;
            *(void**)&g_pfn_LogWglGetPbufferDCARB = *(void**)&g_pfnActive_LogWglGetPbufferDCARB;
            *(void**)&g_pfnActive_LogWglGetPbufferDCARB = (void*)LogWglGetPbufferDCARB;
            *(void**)&g_pfn_LogWglReleasePbufferDCARB = *(void**)&g_pfnActive_LogWglReleasePbufferDCARB;
            *(void**)&g_pfnActive_LogWglReleasePbufferDCARB = (void*)LogWglReleasePbufferDCARB;
            *(void**)&g_pfn_LogWglDestroyPbufferARB = *(void**)&g_pfnActive_LogWglDestroyPbufferARB;
            *(void**)&g_pfnActive_LogWglDestroyPbufferARB = (void*)LogWglDestroyPbufferARB;
            *(void**)&g_pfn_LogWglQueryPbufferARB = *(void**)&g_pfnActive_LogWglQueryPbufferARB;
            *(void**)&g_pfn_LogWglGetDeviceGammaRamp3DFX = *(void**)&g_pfnActive_LogWglGetDeviceGammaRamp3DFX;
            *(void**)&g_pfn_LogWglSetDeviceGammaRamp3DFX = *(void**)&g_pfnActive_LogWglSetDeviceGammaRamp3DFX;
            *(void**)&g_pfn_LogGlMultiTexCoord1fARB = *(void**)&g_pfnActive_LogGlMultiTexCoord1fARB;
            *(void**)&g_pfn_LogGlMultiTexCoord2fARB = *(void**)&g_pfnActive_LogGlMultiTexCoord2fARB;
            *(void**)&g_pfn_LogGlMultiTexCoord3fARB = *(void**)&g_pfnActive_LogGlMultiTexCoord3fARB;
            *(void**)&g_pfn_LogGlMultiTexCoord4fARB = *(void**)&g_pfnActive_LogGlMultiTexCoord4fARB;
            *(void**)&g_pfn_LogGlMultiTexCoord1fvARB = *(void**)&g_pfnActive_LogGlMultiTexCoord1fvARB;
            *(void**)&g_pfn_LogGlMultiTexCoord2fvARB = *(void**)&g_pfnActive_LogGlMultiTexCoord2fvARB;
            *(void**)&g_pfn_LogGlMultiTexCoord3fvARB = *(void**)&g_pfnActive_LogGlMultiTexCoord3fvARB;
            *(void**)&g_pfn_LogGlMultiTexCoord4fvARB = *(void**)&g_pfnActive_LogGlMultiTexCoord4fvARB;
            *(void**)&g_pfn_LogGlActiveTextureARB = *(void**)&g_pfnActive_LogGlActiveTextureARB;
            *(void**)&g_pfn_LogGlClientActiveTextureARB = *(void**)&g_pfnActive_LogGlClientActiveTextureARB;
            *(void**)&g_pfn_LogGlPointParameterfEXT = *(void**)&g_pfnActive_LogGlPointParameterfEXT;
            *(void**)&g_pfn_LogGlPointParameterfvEXT = *(void**)&g_pfnActive_LogGlPointParameterfvEXT;
            *(void**)&g_pfn_LogGlCullParameterdvSGI = *(void**)&g_pfnActive_LogGlCullParameterdvSGI;
            *(void**)&g_pfn_LogGlCullParameterfvSGI = *(void**)&g_pfnActive_LogGlCullParameterfvSGI;
            *(void**)&g_pfn_LogGlVertexArrayRangeNV = *(void**)&g_pfnActive_LogGlVertexArrayRangeNV;
            *(void**)&g_pfn_LogGlFlushVertexArrayRangeNV = *(void**)&g_pfnActive_LogGlFlushVertexArrayRangeNV;
            *(void**)&g_pfn_LogWglAllocateMemoryNV = *(void**)&g_pfnActive_LogWglAllocateMemoryNV;
            *(void**)&g_pfn_LogWglFreeMemoryNV = *(void**)&g_pfnActive_LogWglFreeMemoryNV;
            *(void**)&g_pfn_LogGlDeleteFencesNV = *(void**)&g_pfnActive_LogGlDeleteFencesNV;
            *(void**)&g_pfn_LogGlGenFencesNV = *(void**)&g_pfnActive_LogGlGenFencesNV;
            *(void**)&g_pfn_LogGlIsFenceNV = *(void**)&g_pfnActive_LogGlIsFenceNV;
            *(void**)&g_pfnActive_LogWglQueryPbufferARB = (void*)LogWglQueryPbufferARB;
            *(void**)&g_pfnActive_LogWglGetDeviceGammaRamp3DFX = (void*)LogWglGetDeviceGammaRamp3DFX;
            *(void**)&g_pfnActive_LogWglSetDeviceGammaRamp3DFX = (void*)LogWglSetDeviceGammaRamp3DFX;
            *(void**)&g_pfnActive_LogGlMultiTexCoord1fARB = (void*)LogGlMultiTexCoord1fARB;
            *(void**)&g_pfnActive_LogGlMultiTexCoord2fARB = (void*)LogGlMultiTexCoord2fARB;
            *(void**)&g_pfnActive_LogGlMultiTexCoord3fARB = (void*)LogGlMultiTexCoord3fARB;
            *(void**)&g_pfnActive_LogGlMultiTexCoord4fARB = (void*)LogGlMultiTexCoord4fARB;
            *(void**)&g_pfnActive_LogGlMultiTexCoord1fvARB = (void*)LogGlMultiTexCoord1fvARB;
            *(void**)&g_pfnActive_LogGlMultiTexCoord2fvARB = (void*)LogGlMultiTexCoord2fvARB;
            *(void**)&g_pfnActive_LogGlMultiTexCoord3fvARB = (void*)LogGlMultiTexCoord3fvARB;
            *(void**)&g_pfnActive_LogGlMultiTexCoord4fvARB = (void*)LogGlMultiTexCoord4fvARB;
            *(void**)&g_pfnActive_LogGlActiveTextureARB = (void*)LogGlActiveTextureARB;
            *(void**)&g_pfnActive_LogGlClientActiveTextureARB = (void*)LogGlClientActiveTextureARB;
            *(void**)&g_pfnActive_LogGlPointParameterfEXT = (void*)LogGlPointParameterfEXT;
            *(void**)&g_pfnActive_LogGlPointParameterfvEXT = (void*)LogGlPointParameterfvEXT;
            *(void**)&g_pfnActive_LogGlCullParameterdvSGI = (void*)LogGlCullParameterdvSGI;
            *(void**)&g_pfnActive_LogGlCullParameterfvSGI = (void*)LogGlCullParameterfvSGI;
            *(void**)&g_pfnActive_LogGlVertexArrayRangeNV = (void*)LogGlVertexArrayRangeNV;
            *(void**)&g_pfnActive_LogGlFlushVertexArrayRangeNV = (void*)LogGlFlushVertexArrayRangeNV;
            *(void**)&g_pfnActive_LogWglAllocateMemoryNV = (void*)LogWglAllocateMemoryNV;
            *(void**)&g_pfnActive_LogWglFreeMemoryNV = (void*)LogWglFreeMemoryNV;
            *(void**)&g_pfnActive_LogGlDeleteFencesNV = (void*)LogGlDeleteFencesNV;
            *(void**)&g_pfnActive_LogGlGenFencesNV = (void*)LogGlGenFencesNV;
            *(void**)&g_pfnActive_LogGlIsFenceNV = (void*)LogGlIsFenceNV;
            *(void**)&g_pfn_LogGlTestFenceNV = *(void**)&g_pfnActive_LogGlTestFenceNV;
            *(void**)&g_pfnActive_LogGlTestFenceNV = (void*)LogGlTestFenceNV;
            *(void**)&g_pfn_LogGlGetFenceivNV = *(void**)&g_pfnActive_LogGlGetFenceivNV;
            *(void**)&g_pfnActive_LogGlGetFenceivNV = (void*)LogGlGetFenceivNV;
            *(void**)&g_pfn_LogGlFinishFenceNV = *(void**)&g_pfnActive_LogGlFinishFenceNV;
            *(void**)&g_pfnActive_LogGlFinishFenceNV = (void*)LogGlFinishFenceNV;
            *(void**)&g_pfn_FormatGlFenceConditionName = *(void**)&g_pfnActive_FormatGlFenceConditionName;
            *(void**)&g_pfn_LogGlSecondaryColor3bEXT = *(void**)&g_pfnActive_LogGlSecondaryColor3bEXT;
            *(void**)&g_pfn_LogGlSecondaryColor3bvEXT = *(void**)&g_pfnActive_LogGlSecondaryColor3bvEXT;
            *(void**)&g_pfn_LogGlSecondaryColor3dEXT = *(void**)&g_pfnActive_LogGlSecondaryColor3dEXT;
            *(void**)&g_pfn_LogGlSecondaryColor3dvEXT = *(void**)&g_pfnActive_LogGlSecondaryColor3dvEXT;
            *(void**)&g_pfn_LogGlSecondaryColor3fEXT = *(void**)&g_pfnActive_LogGlSecondaryColor3fEXT;
            *(void**)&g_pfn_LogGlSecondaryColor3fvEXT = *(void**)&g_pfnActive_LogGlSecondaryColor3fvEXT;
            *(void**)&g_pfn_LogGlSecondaryColor3iEXT = *(void**)&g_pfnActive_LogGlSecondaryColor3iEXT;
            *(void**)&g_pfn_LogGlSecondaryColor3ivEXT = *(void**)&g_pfnActive_LogGlSecondaryColor3ivEXT;
            *(void**)&g_pfn_LogGlSecondaryColor3sEXT = *(void**)&g_pfnActive_LogGlSecondaryColor3sEXT;
            *(void**)&g_pfn_LogGlSecondaryColor3svEXT = *(void**)&g_pfnActive_LogGlSecondaryColor3svEXT;
            *(void**)&g_pfn_LogGlSecondaryColor3ubEXT = *(void**)&g_pfnActive_LogGlSecondaryColor3ubEXT;
            *(void**)&g_pfn_LogGlSecondaryColor3ubvEXT = *(void**)&g_pfnActive_LogGlSecondaryColor3ubvEXT;
            *(void**)&g_pfn_LogGlSecondaryColor3uiEXT = *(void**)&g_pfnActive_LogGlSecondaryColor3uiEXT;
            *(void**)&g_pfn_LogGlSecondaryColor3uivEXT = *(void**)&g_pfnActive_LogGlSecondaryColor3uivEXT;
            *(void**)&g_pfn_LogGlSecondaryColor3usEXT = *(void**)&g_pfnActive_LogGlSecondaryColor3usEXT;
            *(void**)&g_pfn_LogGlSecondaryColor3usvEXT = *(void**)&g_pfnActive_LogGlSecondaryColor3usvEXT;
            *(void**)&g_pfn_LogGlSecondaryColorPointerEXT = *(void**)&g_pfnActive_LogGlSecondaryColorPointerEXT;
            *(void**)&g_pfn_LogGlCombinerParameterfvNV = *(void**)&g_pfnActive_LogGlCombinerParameterfvNV;
            *(void**)&g_pfn_LogGlCombinerParameterfNV = *(void**)&g_pfnActive_LogGlCombinerParameterfNV;
            *(void**)&g_pfn_LogGlCombinerParameterivNV = *(void**)&g_pfnActive_LogGlCombinerParameterivNV;
            *(void**)&g_pfn_LogGlCombinerParameteriNV = *(void**)&g_pfnActive_LogGlCombinerParameteriNV;
            *(void**)&g_pfn_LogGlCombinerInputNV = *(void**)&g_pfnActive_LogGlCombinerInputNV;
            *(void**)&g_pfn_LogGlCombinerOutputNV = *(void**)&g_pfnActive_LogGlCombinerOutputNV;
            *(void**)&g_pfnActive_FormatGlFenceConditionName = (void*)FormatGlFenceConditionName;
            *(void**)&g_pfnActive_LogGlSecondaryColor3bEXT = (void*)LogGlSecondaryColor3bEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3bvEXT = (void*)LogGlSecondaryColor3bvEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3dEXT = (void*)LogGlSecondaryColor3dEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3dvEXT = (void*)LogGlSecondaryColor3dvEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3fEXT = (void*)LogGlSecondaryColor3fEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3fvEXT = (void*)LogGlSecondaryColor3fvEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3iEXT = (void*)LogGlSecondaryColor3iEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3ivEXT = (void*)LogGlSecondaryColor3ivEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3sEXT = (void*)LogGlSecondaryColor3sEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3svEXT = (void*)LogGlSecondaryColor3svEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3ubEXT = (void*)LogGlSecondaryColor3ubEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3ubvEXT = (void*)LogGlSecondaryColor3ubvEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3uiEXT = (void*)LogGlSecondaryColor3uiEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3uivEXT = (void*)LogGlSecondaryColor3uivEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3usEXT = (void*)LogGlSecondaryColor3usEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3usvEXT = (void*)LogGlSecondaryColor3usvEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColorPointerEXT = (void*)LogGlSecondaryColorPointerEXT;
            *(void**)&g_pfnActive_LogGlCombinerParameterfvNV = (void*)LogGlCombinerParameterfvNV;
            *(void**)&g_pfnActive_LogGlCombinerParameterfNV = (void*)LogGlCombinerParameterfNV;
            *(void**)&g_pfnActive_LogGlCombinerParameterivNV = (void*)LogGlCombinerParameterivNV;
            *(void**)&g_pfnActive_LogGlCombinerParameteriNV = (void*)LogGlCombinerParameteriNV;
            *(void**)&g_pfnActive_LogGlCombinerInputNV = (void*)LogGlCombinerInputNV;
            *(void**)&g_pfnActive_LogGlCombinerOutputNV = (void*)LogGlCombinerOutputNV;
            *(void**)&g_pfn_LogGlFinalCombinerInputNV = *(void**)&g_pfnActive_LogGlFinalCombinerInputNV;
            *(void**)&g_pfnActive_LogGlFinalCombinerInputNV = (void*)LogGlFinalCombinerInputNV;
            *(void**)&g_pfn_LogGlGetCombinerInputParameterfvNV = *(void**)&g_pfnActive_LogGlGetCombinerInputParameterfvNV;
            *(void**)&g_pfnActive_LogGlGetCombinerInputParameterfvNV = (void*)LogGlGetCombinerInputParameterfvNV;
            *(void**)&g_pfn_LogGlGetCombinerInputParameterivNV = *(void**)&g_pfnActive_LogGlGetCombinerInputParameterivNV;
            *(void**)&g_pfnActive_LogGlGetCombinerInputParameterivNV = (void*)LogGlGetCombinerInputParameterivNV;
            *(void**)&g_pfn_LogGlGetCombinerOutputParameterfvNV = *(void**)&g_pfnActive_LogGlGetCombinerOutputParameterfvNV;
            *(void**)&g_pfn_LogGlGetCombinerOutputParameterivNV = *(void**)&g_pfnActive_LogGlGetCombinerOutputParameterivNV;
            *(void**)&g_pfn_LogGlGetFinalCombinerInputParameterfvNV = *(void**)&g_pfnActive_LogGlGetFinalCombinerInputParameterfvNV;
            *(void**)&g_pfn_LogGlGetFinalCombinerInputParameterivNV = *(void**)&g_pfnActive_LogGlGetFinalCombinerInputParameterivNV;
            *(void**)&g_pfn_LogGlCombinerStageParameterfvNV = *(void**)&g_pfnActive_LogGlCombinerStageParameterfvNV;
            *(void**)&g_pfn_LogGlGetCombinerStageParameterfvNV = *(void**)&g_pfnActive_LogGlGetCombinerStageParameterfvNV;
            *(void**)&g_pfn_LogGlAreProgramsResidentNV = *(void**)&g_pfnActive_LogGlAreProgramsResidentNV;
            *(void**)&g_pfn_LogGlBindProgramNV = *(void**)&g_pfnActive_LogGlBindProgramNV;
            *(void**)&g_pfn_LogGlDeleteProgramsNV = *(void**)&g_pfnActive_LogGlDeleteProgramsNV;
            *(void**)&g_pfn_LogGlExecuteProgramNV = *(void**)&g_pfnActive_LogGlExecuteProgramNV;
            *(void**)&g_pfn_LogGlGenProgramsNV = *(void**)&g_pfnActive_LogGlGenProgramsNV;
            *(void**)&g_pfn_LogGlGetProgramParameterdvNV = *(void**)&g_pfnActive_LogGlGetProgramParameterdvNV;
            *(void**)&g_pfn_LogGlGetProgramParameterfvNV = *(void**)&g_pfnActive_LogGlGetProgramParameterfvNV;
            *(void**)&g_pfn_LogGlGetProgramivNV = *(void**)&g_pfnActive_LogGlGetProgramivNV;
            *(void**)&g_pfn_LogGlGetProgramStringNV = *(void**)&g_pfnActive_LogGlGetProgramStringNV;
            *(void**)&g_pfn_LogGlGetTrackMatrixivNV = *(void**)&g_pfnActive_LogGlGetTrackMatrixivNV;
            *(void**)&g_pfn_LogGlGetVertexAttribdvNV = *(void**)&g_pfnActive_LogGlGetVertexAttribdvNV;
            *(void**)&g_pfn_LogGlGetVertexAttribfvNV = *(void**)&g_pfnActive_LogGlGetVertexAttribfvNV;
            *(void**)&g_pfn_LogGlGetVertexAttribivNV = *(void**)&g_pfnActive_LogGlGetVertexAttribivNV;
            *(void**)&g_pfn_LogGlIsProgramNV = *(void**)&g_pfnActive_LogGlIsProgramNV;
            *(void**)&g_pfn_LogGlLoadProgramNV = *(void**)&g_pfnActive_LogGlLoadProgramNV;
            *(void**)&g_pfn_LogGlProgramParameter4dNV = *(void**)&g_pfnActive_LogGlProgramParameter4dNV;
            *(void**)&g_pfn_LogGlProgramParameter4dvNV = *(void**)&g_pfnActive_LogGlProgramParameter4dvNV;
            *(void**)&g_pfn_LogGlProgramParameter4fNV = *(void**)&g_pfnActive_LogGlProgramParameter4fNV;
            *(void**)&g_pfnActive_LogGlGetCombinerOutputParameterfvNV = (void*)LogGlGetCombinerOutputParameterfvNV;
            *(void**)&g_pfnActive_LogGlGetCombinerOutputParameterivNV = (void*)LogGlGetCombinerOutputParameterivNV;
            *(void**)&g_pfnActive_LogGlGetFinalCombinerInputParameterfvNV = (void*)LogGlGetFinalCombinerInputParameterfvNV;
            *(void**)&g_pfnActive_LogGlGetFinalCombinerInputParameterivNV = (void*)LogGlGetFinalCombinerInputParameterivNV;
            *(void**)&g_pfnActive_LogGlCombinerStageParameterfvNV = (void*)LogGlCombinerStageParameterfvNV;
            *(void**)&g_pfnActive_LogGlGetCombinerStageParameterfvNV = (void*)LogGlGetCombinerStageParameterfvNV;
            *(void**)&g_pfnActive_LogGlAreProgramsResidentNV = (void*)LogGlAreProgramsResidentNV;
            *(void**)&g_pfnActive_LogGlBindProgramNV = (void*)LogGlBindProgramNV;
            *(void**)&g_pfnActive_LogGlDeleteProgramsNV = (void*)LogGlDeleteProgramsNV;
            *(void**)&g_pfnActive_LogGlExecuteProgramNV = (void*)LogGlExecuteProgramNV;
            *(void**)&g_pfnActive_LogGlGenProgramsNV = (void*)LogGlGenProgramsNV;
            *(void**)&g_pfnActive_LogGlGetProgramParameterdvNV = (void*)LogGlGetProgramParameterdvNV;
            *(void**)&g_pfnActive_LogGlGetProgramParameterfvNV = (void*)LogGlGetProgramParameterfvNV;
            *(void**)&g_pfnActive_LogGlGetProgramivNV = (void*)LogGlGetProgramivNV;
            *(void**)&g_pfnActive_LogGlGetProgramStringNV = (void*)LogGlGetProgramStringNV;
            *(void**)&g_pfnActive_LogGlGetTrackMatrixivNV = (void*)LogGlGetTrackMatrixivNV;
            *(void**)&g_pfnActive_LogGlGetVertexAttribdvNV = (void*)LogGlGetVertexAttribdvNV;
            *(void**)&g_pfnActive_LogGlGetVertexAttribfvNV = (void*)LogGlGetVertexAttribfvNV;
            *(void**)&g_pfnActive_LogGlGetVertexAttribivNV = (void*)LogGlGetVertexAttribivNV;
            *(void**)&g_pfnActive_LogGlIsProgramNV = (void*)LogGlIsProgramNV;
            *(void**)&g_pfnActive_LogGlLoadProgramNV = (void*)LogGlLoadProgramNV;
            *(void**)&g_pfnActive_LogGlProgramParameter4dNV = (void*)LogGlProgramParameter4dNV;
            *(void**)&g_pfnActive_LogGlProgramParameter4dvNV = (void*)LogGlProgramParameter4dvNV;
            *(void**)&g_pfnActive_LogGlProgramParameter4fNV = (void*)LogGlProgramParameter4fNV;
            *(void**)&g_pfn_LogGlProgramParameter4fvNV = *(void**)&g_pfnActive_LogGlProgramParameter4fvNV;
            *(void**)&g_pfnActive_LogGlProgramParameter4fvNV = (void*)LogGlProgramParameter4fvNV;
            *(void**)&g_pfn_LogGlProgramParameters4dvNV = *(void**)&g_pfnActive_LogGlProgramParameters4dvNV;
            *(void**)&g_pfnActive_LogGlProgramParameters4dvNV = (void*)LogGlProgramParameters4dvNV;
            *(void**)&g_pfn_LogGlProgramParameters4fvNV = *(void**)&g_pfnActive_LogGlProgramParameters4fvNV;
            *(void**)&g_pfnActive_LogGlProgramParameters4fvNV = (void*)LogGlProgramParameters4fvNV;
            *(void**)&g_pfn_LogGlRequestResidentProgramsNV = *(void**)&g_pfnActive_LogGlRequestResidentProgramsNV;
            *(void**)&g_pfn_LogGlTrackMatrixNV = *(void**)&g_pfnActive_LogGlTrackMatrixNV;
            *(void**)&g_pfn_LogGlVertexAttribPointerNV = *(void**)&g_pfnActive_LogGlVertexAttribPointerNV;
            *(void**)&g_pfn_LogGlVertexAttrib1dNV = *(void**)&g_pfnActive_LogGlVertexAttrib1dNV;
            *(void**)&g_pfn_LogGlVertexAttrib1dvNV = *(void**)&g_pfnActive_LogGlVertexAttrib1dvNV;
            *(void**)&g_pfn_LogGlVertexAttrib1fNV = *(void**)&g_pfnActive_LogGlVertexAttrib1fNV;
            *(void**)&g_pfn_LogGlVertexAttrib1fvNV = *(void**)&g_pfnActive_LogGlVertexAttrib1fvNV;
            *(void**)&g_pfn_LogGlVertexAttrib1sNV = *(void**)&g_pfnActive_LogGlVertexAttrib1sNV;
            *(void**)&g_pfn_LogGlVertexAttrib1svNV = *(void**)&g_pfnActive_LogGlVertexAttrib1svNV;
            *(void**)&g_pfn_LogGlVertexAttrib2dNV = *(void**)&g_pfnActive_LogGlVertexAttrib2dNV;
            *(void**)&g_pfn_LogGlVertexAttrib2dvNV = *(void**)&g_pfnActive_LogGlVertexAttrib2dvNV;
            *(void**)&g_pfn_LogGlVertexAttrib2fNV = *(void**)&g_pfnActive_LogGlVertexAttrib2fNV;
            *(void**)&g_pfn_LogGlVertexAttrib2fvNV = *(void**)&g_pfnActive_LogGlVertexAttrib2fvNV;
            *(void**)&g_pfn_LogGlVertexAttrib2sNV = *(void**)&g_pfnActive_LogGlVertexAttrib2sNV;
            *(void**)&g_pfn_LogGlVertexAttrib2svNV = *(void**)&g_pfnActive_LogGlVertexAttrib2svNV;
            *(void**)&g_pfn_LogGlVertexAttrib3dNV = *(void**)&g_pfnActive_LogGlVertexAttrib3dNV;
            *(void**)&g_pfn_LogGlVertexAttrib3dvNV = *(void**)&g_pfnActive_LogGlVertexAttrib3dvNV;
            *(void**)&g_pfn_LogGlVertexAttrib3fNV = *(void**)&g_pfnActive_LogGlVertexAttrib3fNV;
            *(void**)&g_pfn_LogGlVertexAttrib3fvNV = *(void**)&g_pfnActive_LogGlVertexAttrib3fvNV;
            *(void**)&g_pfn_LogGlVertexAttrib3sNV = *(void**)&g_pfnActive_LogGlVertexAttrib3sNV;
            *(void**)&g_pfn_LogGlVertexAttrib3svNV = *(void**)&g_pfnActive_LogGlVertexAttrib3svNV;
            *(void**)&g_pfn_LogGlVertexAttrib4dNV = *(void**)&g_pfnActive_LogGlVertexAttrib4dNV;
            *(void**)&g_pfn_LogGlVertexAttrib4dvNV = *(void**)&g_pfnActive_LogGlVertexAttrib4dvNV;
            *(void**)&g_pfn_LogGlVertexAttrib4fNV = *(void**)&g_pfnActive_LogGlVertexAttrib4fNV;
            *(void**)&g_pfnActive_LogGlRequestResidentProgramsNV = (void*)LogGlRequestResidentProgramsNV;
            *(void**)&g_pfnActive_LogGlTrackMatrixNV = (void*)LogGlTrackMatrixNV;
            *(void**)&g_pfnActive_LogGlVertexAttribPointerNV = (void*)LogGlVertexAttribPointerNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib1dNV = (void*)LogGlVertexAttrib1dNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib1dvNV = (void*)LogGlVertexAttrib1dvNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib1fNV = (void*)LogGlVertexAttrib1fNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib1fvNV = (void*)LogGlVertexAttrib1fvNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib1sNV = (void*)LogGlVertexAttrib1sNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib1svNV = (void*)LogGlVertexAttrib1svNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib2dNV = (void*)LogGlVertexAttrib2dNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib2dvNV = (void*)LogGlVertexAttrib2dvNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib2fNV = (void*)LogGlVertexAttrib2fNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib2fvNV = (void*)LogGlVertexAttrib2fvNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib2sNV = (void*)LogGlVertexAttrib2sNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib2svNV = (void*)LogGlVertexAttrib2svNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib3dNV = (void*)LogGlVertexAttrib3dNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib3dvNV = (void*)LogGlVertexAttrib3dvNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib3fNV = (void*)LogGlVertexAttrib3fNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib3fvNV = (void*)LogGlVertexAttrib3fvNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib3sNV = (void*)LogGlVertexAttrib3sNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib3svNV = (void*)LogGlVertexAttrib3svNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib4dNV = (void*)LogGlVertexAttrib4dNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib4dvNV = (void*)LogGlVertexAttrib4dvNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib4fNV = (void*)LogGlVertexAttrib4fNV;
            *(void**)&g_pfn_LogGlVertexAttrib4fvNV = *(void**)&g_pfnActive_LogGlVertexAttrib4fvNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib4fvNV = (void*)LogGlVertexAttrib4fvNV;
            *(void**)&g_pfn_LogGlVertexAttrib4sNV = *(void**)&g_pfnActive_LogGlVertexAttrib4sNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib4sNV = (void*)LogGlVertexAttrib4sNV;
            *(void**)&g_pfn_LogGlVertexAttrib4svNV = *(void**)&g_pfnActive_LogGlVertexAttrib4svNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib4svNV = (void*)LogGlVertexAttrib4svNV;
            *(void**)&g_pfn_LogGlVertexAttrib4ubvNV = *(void**)&g_pfnActive_LogGlVertexAttrib4ubvNV;
            *(void**)&g_pfn_LogGlVertexAttribs1dvNV = *(void**)&g_pfnActive_LogGlVertexAttribs1dvNV;
            *(void**)&g_pfn_LogGlVertexAttribs1fvNV = *(void**)&g_pfnActive_LogGlVertexAttribs1fvNV;
            *(void**)&g_pfn_LogGlVertexAttribs1svNV = *(void**)&g_pfnActive_LogGlVertexAttribs1svNV;
            *(void**)&g_pfn_LogGlVertexAttribs2dvNV = *(void**)&g_pfnActive_LogGlVertexAttribs2dvNV;
            *(void**)&g_pfn_LogGlVertexAttribs2fvNV = *(void**)&g_pfnActive_LogGlVertexAttribs2fvNV;
            *(void**)&g_pfn_LogGlVertexAttribs2svNV = *(void**)&g_pfnActive_LogGlVertexAttribs2svNV;
            *(void**)&g_pfn_LogGlVertexAttribs3dvNV = *(void**)&g_pfnActive_LogGlVertexAttribs3dvNV;
            *(void**)&g_pfn_LogGlVertexAttribs3fvNV = *(void**)&g_pfnActive_LogGlVertexAttribs3fvNV;
            *(void**)&g_pfn_LogGlVertexAttribs3svNV = *(void**)&g_pfnActive_LogGlVertexAttribs3svNV;
            *(void**)&g_pfn_LogGlVertexAttribs4dvNV = *(void**)&g_pfnActive_LogGlVertexAttribs4dvNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib4ubvNV = (void*)LogGlVertexAttrib4ubvNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs1dvNV = (void*)LogGlVertexAttribs1dvNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs1fvNV = (void*)LogGlVertexAttribs1fvNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs1svNV = (void*)LogGlVertexAttribs1svNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs2dvNV = (void*)LogGlVertexAttribs2dvNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs2fvNV = (void*)LogGlVertexAttribs2fvNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs2svNV = (void*)LogGlVertexAttribs2svNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs3dvNV = (void*)LogGlVertexAttribs3dvNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs3fvNV = (void*)LogGlVertexAttribs3fvNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs3svNV = (void*)LogGlVertexAttribs3svNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs4dvNV = (void*)LogGlVertexAttribs4dvNV;
            *(void**)&g_pfn_LogGlVertexAttribs4fvNV = *(void**)&g_pfnActive_LogGlVertexAttribs4fvNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs4fvNV = (void*)LogGlVertexAttribs4fvNV;
            *(void**)&g_pfn_LogGlVertexAttribs4svNV = *(void**)&g_pfnActive_LogGlVertexAttribs4svNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs4svNV = (void*)LogGlVertexAttribs4svNV;
            *(void**)&g_pfn_LogGlVertexAttribs4ubvNV = *(void**)&g_pfnActive_LogGlVertexAttribs4ubvNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs4ubvNV = (void*)LogGlVertexAttribs4ubvNV;
        } else {
            *(void**)&g_pfnActive_LogGlAccum = *(void**)&g_pfn_LogGlAccum;
            *(void**)&g_pfnActive_LogGlAlphaFunc = *(void**)&g_pfn_LogGlAlphaFunc;
            *(void**)&g_pfnActive_LogGlAreTexturesResident = *(void**)&g_pfn_LogGlAreTexturesResident;
            *(void**)&g_pfnActive_LogGlArrayElement = *(void**)&g_pfn_LogGlArrayElement;
            *(void**)&g_pfnActive_LogGlBegin = *(void**)&g_pfn_LogGlBegin;
            *(void**)&g_pfnActive_LogGlBindTexture = *(void**)&g_pfn_LogGlBindTexture;
            *(void**)&g_pfnActive_LogGlBitmap = *(void**)&g_pfn_LogGlBitmap;
            *(void**)&g_pfnActive_LogGlBlendFunc = *(void**)&g_pfn_LogGlBlendFunc;
            *(void**)&g_pfnActive_LogGlCallList = *(void**)&g_pfn_LogGlCallList;
            *(void**)&g_pfnActive_LogGlCallLists = *(void**)&g_pfn_LogGlCallLists;
            *(void**)&g_pfnActive_LogGlClear = *(void**)&g_pfn_LogGlClear;
            *(void**)&g_pfnActive_LogGlClearAccum = *(void**)&g_pfn_LogGlClearAccum;
            *(void**)&g_pfnActive_LogGlClearColor = *(void**)&g_pfn_LogGlClearColor;
            *(void**)&g_pfnActive_LogGlClearDepth = *(void**)&g_pfn_LogGlClearDepth;
            *(void**)&g_pfnActive_LogGlClearIndex = *(void**)&g_pfn_LogGlClearIndex;
            *(void**)&g_pfnActive_LogGlClearStencil = *(void**)&g_pfn_LogGlClearStencil;
            *(void**)&g_pfnActive_LogGlClipPlane = *(void**)&g_pfn_LogGlClipPlane;
            *(void**)&g_pfnActive_LogGlColor3b = *(void**)&g_pfn_LogGlColor3b;
            *(void**)&g_pfnActive_LogGlColor3bv = *(void**)&g_pfn_LogGlColor3bv;
            *(void**)&g_pfnActive_LogGlColor3d = *(void**)&g_pfn_LogGlColor3d;
            *(void**)&g_pfnActive_LogGlColor3dv = *(void**)&g_pfn_LogGlColor3dv;
            *(void**)&g_pfnActive_LogGlColor3f = *(void**)&g_pfn_LogGlColor3f;
            *(void**)&g_pfnActive_LogGlColor3fv = *(void**)&g_pfn_LogGlColor3fv;
            *(void**)&g_pfnActive_LogGlColor3i = *(void**)&g_pfn_LogGlColor3i;
            *(void**)&g_pfnActive_LogGlColor3iv = *(void**)&g_pfn_LogGlColor3iv;
            *(void**)&g_pfnActive_LogGlColor3s = *(void**)&g_pfn_LogGlColor3s;
            *(void**)&g_pfnActive_LogGlColor3sv = *(void**)&g_pfn_LogGlColor3sv;
            *(void**)&g_pfnActive_LogGlColor3ub = *(void**)&g_pfn_LogGlColor3ub;
            *(void**)&g_pfnActive_LogGlColor3ubv = *(void**)&g_pfn_LogGlColor3ubv;
            *(void**)&g_pfnActive_LogGlColor3ui = *(void**)&g_pfn_LogGlColor3ui;
            *(void**)&g_pfnActive_LogGlColor3uiv = *(void**)&g_pfn_LogGlColor3uiv;
            *(void**)&g_pfnActive_LogGlColor3us = *(void**)&g_pfn_LogGlColor3us;
            *(void**)&g_pfnActive_LogGlColor3usv = *(void**)&g_pfn_LogGlColor3usv;
            *(void**)&g_pfnActive_LogGlColor4b = *(void**)&g_pfn_LogGlColor4b;
            *(void**)&g_pfnActive_LogGlColor4bv = *(void**)&g_pfn_LogGlColor4bv;
            *(void**)&g_pfnActive_LogGlColor4d = *(void**)&g_pfn_LogGlColor4d;
            *(void**)&g_pfnActive_LogGlColor4dv = *(void**)&g_pfn_LogGlColor4dv;
            *(void**)&g_pfnActive_LogGlColor4f = *(void**)&g_pfn_LogGlColor4f;
            *(void**)&g_pfnActive_LogGlColor4fv = *(void**)&g_pfn_LogGlColor4fv;
            *(void**)&g_pfnActive_LogGlColor4i = *(void**)&g_pfn_LogGlColor4i;
            *(void**)&g_pfnActive_LogGlColor4iv = *(void**)&g_pfn_LogGlColor4iv;
            *(void**)&g_pfnActive_LogGlColor4s = *(void**)&g_pfn_LogGlColor4s;
            *(void**)&g_pfnActive_LogGlColor4sv = *(void**)&g_pfn_LogGlColor4sv;
            *(void**)&g_pfnActive_LogGlColor4ub = *(void**)&g_pfn_LogGlColor4ub;
            *(void**)&g_pfnActive_LogGlColor4ubv = *(void**)&g_pfn_LogGlColor4ubv;
            *(void**)&g_pfnActive_LogGlColor4ui = *(void**)&g_pfn_LogGlColor4ui;
            *(void**)&g_pfnActive_LogGlColor4uiv = *(void**)&g_pfn_LogGlColor4uiv;
            *(void**)&g_pfnActive_LogGlColor4us = *(void**)&g_pfn_LogGlColor4us;
            *(void**)&g_pfnActive_LogGlColor4usv = *(void**)&g_pfn_LogGlColor4usv;
            *(void**)&g_pfnActive_LogGlColorMask = *(void**)&g_pfn_LogGlColorMask;
            *(void**)&g_pfnActive_LogGlColorMaterial = *(void**)&g_pfn_LogGlColorMaterial;
            *(void**)&g_pfnActive_LogGlColorPointer = *(void**)&g_pfn_LogGlColorPointer;
            *(void**)&g_pfnActive_LogGlCopyPixels = *(void**)&g_pfn_LogGlCopyPixels;
            *(void**)&g_pfnActive_LogGlCopyTexImage1D = *(void**)&g_pfn_LogGlCopyTexImage1D;
            *(void**)&g_pfnActive_LogGlCopyTexImage2D = *(void**)&g_pfn_LogGlCopyTexImage2D;
            *(void**)&g_pfnActive_LogGlCopyTexSubImage1D = *(void**)&g_pfn_LogGlCopyTexSubImage1D;
            *(void**)&g_pfnActive_LogGlCopyTexSubImage2D = *(void**)&g_pfn_LogGlCopyTexSubImage2D;
            *(void**)&g_pfnActive_LogGlCullFace = *(void**)&g_pfn_LogGlCullFace;
            *(void**)&g_pfnActive_LogGlDeleteLists = *(void**)&g_pfn_LogGlDeleteLists;
            *(void**)&g_pfnActive_LogGlDeleteTextures = *(void**)&g_pfn_LogGlDeleteTextures;
            *(void**)&g_pfnActive_LogGlDepthFunc = *(void**)&g_pfn_LogGlDepthFunc;
            *(void**)&g_pfnActive_LogGlDepthMask = *(void**)&g_pfn_LogGlDepthMask;
            *(void**)&g_pfnActive_LogGlDepthRange = *(void**)&g_pfn_LogGlDepthRange;
            *(void**)&g_pfnActive_LogGlDisable = *(void**)&g_pfn_LogGlDisable;
            *(void**)&g_pfnActive_LogGlDisableClientState = *(void**)&g_pfn_LogGlDisableClientState;
            *(void**)&g_pfnActive_LogGlDrawArrays = *(void**)&g_pfn_LogGlDrawArrays;
            *(void**)&g_pfnActive_LogGlDrawBuffer = *(void**)&g_pfn_LogGlDrawBuffer;
            *(void**)&g_pfnActive_LogGlDrawElements = *(void**)&g_pfn_LogGlDrawElements;
            *(void**)&g_pfnActive_LogGlDrawPixels = *(void**)&g_pfn_LogGlDrawPixels;
            *(void**)&g_pfnActive_LogGlEdgeFlag = *(void**)&g_pfn_LogGlEdgeFlag;
            *(void**)&g_pfnActive_LogGlEdgeFlagPointer = *(void**)&g_pfn_LogGlEdgeFlagPointer;
            *(void**)&g_pfnActive_LogGlEdgeFlagv = *(void**)&g_pfn_LogGlEdgeFlagv;
            *(void**)&g_pfnActive_LogGlEnable = *(void**)&g_pfn_LogGlEnable;
            *(void**)&g_pfnActive_LogGlEnableClientState = *(void**)&g_pfn_LogGlEnableClientState;
            *(void**)&g_pfnActive_LogGlEnd = *(void**)&g_pfn_LogGlEnd;
            *(void**)&g_pfnActive_LogGlEndList = *(void**)&g_pfn_LogGlEndList;
            *(void**)&g_pfnActive_LogGlEvalCoord1d = *(void**)&g_pfn_LogGlEvalCoord1d;
            *(void**)&g_pfnActive_LogGlEvalCoord1dv = *(void**)&g_pfn_LogGlEvalCoord1dv;
            *(void**)&g_pfnActive_LogGlEvalCoord1f = *(void**)&g_pfn_LogGlEvalCoord1f;
            *(void**)&g_pfnActive_LogGlEvalCoord1fv = *(void**)&g_pfn_LogGlEvalCoord1fv;
            *(void**)&g_pfnActive_LogGlEvalCoord2d = *(void**)&g_pfn_LogGlEvalCoord2d;
            *(void**)&g_pfnActive_LogGlEvalCoord2dv = *(void**)&g_pfn_LogGlEvalCoord2dv;
            *(void**)&g_pfnActive_LogGlEvalCoord2f = *(void**)&g_pfn_LogGlEvalCoord2f;
            *(void**)&g_pfnActive_LogGlEvalCoord2fv = *(void**)&g_pfn_LogGlEvalCoord2fv;
            *(void**)&g_pfnActive_LogGlEvalMesh1 = *(void**)&g_pfn_LogGlEvalMesh1;
            *(void**)&g_pfnActive_LogGlEvalMesh2 = *(void**)&g_pfn_LogGlEvalMesh2;
            *(void**)&g_pfnActive_LogGlEvalPoint1 = *(void**)&g_pfn_LogGlEvalPoint1;
            *(void**)&g_pfnActive_LogGlEvalPoint2 = *(void**)&g_pfn_LogGlEvalPoint2;
            *(void**)&g_pfnActive_LogGlFeedbackBuffer = *(void**)&g_pfn_LogGlFeedbackBuffer;
            *(void**)&g_pfnActive_LogGlFinish = *(void**)&g_pfn_LogGlFinish;
            *(void**)&g_pfnActive_LogGlFlush = *(void**)&g_pfn_LogGlFlush;
            *(void**)&g_pfnActive_LogGlFogf = *(void**)&g_pfn_LogGlFogf;
            *(void**)&g_pfnActive_LogGlFogfv = *(void**)&g_pfn_LogGlFogfv;
            *(void**)&g_pfnActive_LogGlFogi = *(void**)&g_pfn_LogGlFogi;
            *(void**)&g_pfnActive_LogGlFogiv = *(void**)&g_pfn_LogGlFogiv;
            *(void**)&g_pfnActive_LogGlFrontFace = *(void**)&g_pfn_LogGlFrontFace;
            *(void**)&g_pfnActive_LogGlFrustum = *(void**)&g_pfn_LogGlFrustum;
            *(void**)&g_pfnActive_LogGlGenLists = *(void**)&g_pfn_LogGlGenLists;
            *(void**)&g_pfnActive_LogGlGenTextures = *(void**)&g_pfn_LogGlGenTextures;
            *(void**)&g_pfnActive_LogGlGetBooleanv = *(void**)&g_pfn_LogGlGetBooleanv;
            *(void**)&g_pfnActive_LogGlGetClipPlane = *(void**)&g_pfn_LogGlGetClipPlane;
            *(void**)&g_pfnActive_LogGlGetDoublev = *(void**)&g_pfn_LogGlGetDoublev;
            *(void**)&g_pfnActive_LogGlGetError = *(void**)&g_pfn_LogGlGetError;
            *(void**)&g_pfnActive_LogGlGetFloatv = *(void**)&g_pfn_LogGlGetFloatv;
            *(void**)&g_pfnActive_LogGlGetIntegerv = *(void**)&g_pfn_LogGlGetIntegerv;
            *(void**)&g_pfnActive_LogGlGetLightfv = *(void**)&g_pfn_LogGlGetLightfv;
            *(void**)&g_pfnActive_LogGlGetLightiv = *(void**)&g_pfn_LogGlGetLightiv;
            *(void**)&g_pfnActive_LogGlGetMapdv = *(void**)&g_pfn_LogGlGetMapdv;
            *(void**)&g_pfnActive_LogGlGetMapfv = *(void**)&g_pfn_LogGlGetMapfv;
            *(void**)&g_pfnActive_LogGlGetMapiv = *(void**)&g_pfn_LogGlGetMapiv;
            *(void**)&g_pfnActive_LogGlGetMaterialfv = *(void**)&g_pfn_LogGlGetMaterialfv;
            *(void**)&g_pfnActive_LogGlGetMaterialiv = *(void**)&g_pfn_LogGlGetMaterialiv;
            *(void**)&g_pfnActive_LogGlGetPixelMapfv = *(void**)&g_pfn_LogGlGetPixelMapfv;
            *(void**)&g_pfnActive_LogGlGetPixelMapuiv = *(void**)&g_pfn_LogGlGetPixelMapuiv;
            *(void**)&g_pfnActive_LogGlGetPixelMapusv = *(void**)&g_pfn_LogGlGetPixelMapusv;
            *(void**)&g_pfnActive_LogGlGetPointerv = *(void**)&g_pfn_LogGlGetPointerv;
            *(void**)&g_pfnActive_LogGlGetPolygonStipple = *(void**)&g_pfn_LogGlGetPolygonStipple;
            *(void**)&g_pfnActive_LogGlGetString = *(void**)&g_pfn_LogGlGetString;
            *(void**)&g_pfnActive_LogGlGetTexEnvfv = *(void**)&g_pfn_LogGlGetTexEnvfv;
            *(void**)&g_pfnActive_LogGlGetTexEnviv = *(void**)&g_pfn_LogGlGetTexEnviv;
            *(void**)&g_pfnActive_LogGlGetTexGendv = *(void**)&g_pfn_LogGlGetTexGendv;
            *(void**)&g_pfnActive_LogGlGetTexGenfv = *(void**)&g_pfn_LogGlGetTexGenfv;
            *(void**)&g_pfnActive_LogGlGetTexGeniv = *(void**)&g_pfn_LogGlGetTexGeniv;
            *(void**)&g_pfnActive_LogGlGetTexImage = *(void**)&g_pfn_LogGlGetTexImage;
            *(void**)&g_pfnActive_LogGlGetTexLevelParameterfv = *(void**)&g_pfn_LogGlGetTexLevelParameterfv;
            *(void**)&g_pfnActive_LogGlGetTexLevelParameteriv = *(void**)&g_pfn_LogGlGetTexLevelParameteriv;
            *(void**)&g_pfnActive_LogGlGetTexParameterfv = *(void**)&g_pfn_LogGlGetTexParameterfv;
            *(void**)&g_pfnActive_LogGlGetTexParameteriv = *(void**)&g_pfn_LogGlGetTexParameteriv;
            *(void**)&g_pfnActive_LogGlHint = *(void**)&g_pfn_LogGlHint;
            *(void**)&g_pfnActive_LogGlIndexMask = *(void**)&g_pfn_LogGlIndexMask;
            *(void**)&g_pfnActive_LogGlIndexPointer = *(void**)&g_pfn_LogGlIndexPointer;
            *(void**)&g_pfnActive_LogGlIndexd = *(void**)&g_pfn_LogGlIndexd;
            *(void**)&g_pfnActive_LogGlIndexdv = *(void**)&g_pfn_LogGlIndexdv;
            *(void**)&g_pfnActive_LogGlIndexf = *(void**)&g_pfn_LogGlIndexf;
            *(void**)&g_pfnActive_LogGlIndexfv = *(void**)&g_pfn_LogGlIndexfv;
            *(void**)&g_pfnActive_LogGlIndexi = *(void**)&g_pfn_LogGlIndexi;
            *(void**)&g_pfnActive_LogGlIndexiv = *(void**)&g_pfn_LogGlIndexiv;
            *(void**)&g_pfnActive_LogGlIndexs = *(void**)&g_pfn_LogGlIndexs;
            *(void**)&g_pfnActive_LogGlIndexsv = *(void**)&g_pfn_LogGlIndexsv;
            *(void**)&g_pfnActive_LogGlIndexub = *(void**)&g_pfn_LogGlIndexub;
            *(void**)&g_pfnActive_LogGlIndexubv = *(void**)&g_pfn_LogGlIndexubv;
            *(void**)&g_pfnActive_LogGlInitNames = *(void**)&g_pfn_LogGlInitNames;
            *(void**)&g_pfnActive_LogGlInterleavedArrays = *(void**)&g_pfn_LogGlInterleavedArrays;
            *(void**)&g_pfnActive_LogGlIsEnabled = *(void**)&g_pfn_LogGlIsEnabled;
            *(void**)&g_pfnActive_LogGlIsList = *(void**)&g_pfn_LogGlIsList;
            *(void**)&g_pfnActive_LogGlIsTexture = *(void**)&g_pfn_LogGlIsTexture;
            *(void**)&g_pfnActive_LogGlLightModelf = *(void**)&g_pfn_LogGlLightModelf;
            *(void**)&g_pfnActive_LogGlLightModelfv = *(void**)&g_pfn_LogGlLightModelfv;
            *(void**)&g_pfnActive_LogGlLightModeli = *(void**)&g_pfn_LogGlLightModeli;
            *(void**)&g_pfnActive_LogGlLightModeliv = *(void**)&g_pfn_LogGlLightModeliv;
            *(void**)&g_pfnActive_LogGlLightf = *(void**)&g_pfn_LogGlLightf;
            *(void**)&g_pfnActive_LogGlLightfv = *(void**)&g_pfn_LogGlLightfv;
            *(void**)&g_pfnActive_LogGlLighti = *(void**)&g_pfn_LogGlLighti;
            *(void**)&g_pfnActive_LogGlLightiv = *(void**)&g_pfn_LogGlLightiv;
            *(void**)&g_pfnActive_LogGlLineStipple = *(void**)&g_pfn_LogGlLineStipple;
            *(void**)&g_pfnActive_LogGlLineWidth = *(void**)&g_pfn_LogGlLineWidth;
            *(void**)&g_pfnActive_LogGlListBase = *(void**)&g_pfn_LogGlListBase;
            *(void**)&g_pfnActive_LogGlLoadIdentity = *(void**)&g_pfn_LogGlLoadIdentity;
            *(void**)&g_pfnActive_LogGlLoadMatrixd = *(void**)&g_pfn_LogGlLoadMatrixd;
            *(void**)&g_pfnActive_LogGlLoadMatrixf = *(void**)&g_pfn_LogGlLoadMatrixf;
            *(void**)&g_pfnActive_LogGlLoadName = *(void**)&g_pfn_LogGlLoadName;
            *(void**)&g_pfnActive_LogGlLogicOp = *(void**)&g_pfn_LogGlLogicOp;
            *(void**)&g_pfnActive_LogGlMap1d = *(void**)&g_pfn_LogGlMap1d;
            *(void**)&g_pfnActive_LogGlMap1f = *(void**)&g_pfn_LogGlMap1f;
            *(void**)&g_pfnActive_LogGlMap2d = *(void**)&g_pfn_LogGlMap2d;
            *(void**)&g_pfnActive_LogGlMap2f = *(void**)&g_pfn_LogGlMap2f;
            *(void**)&g_pfnActive_LogGlMapGrid1d = *(void**)&g_pfn_LogGlMapGrid1d;
            *(void**)&g_pfnActive_LogGlMapGrid1f = *(void**)&g_pfn_LogGlMapGrid1f;
            *(void**)&g_pfnActive_LogGlMapGrid2d = *(void**)&g_pfn_LogGlMapGrid2d;
            *(void**)&g_pfnActive_LogGlMapGrid2f = *(void**)&g_pfn_LogGlMapGrid2f;
            *(void**)&g_pfnActive_LogGlMaterialf = *(void**)&g_pfn_LogGlMaterialf;
            *(void**)&g_pfnActive_LogGlMaterialfv = *(void**)&g_pfn_LogGlMaterialfv;
            *(void**)&g_pfnActive_LogGlMateriali = *(void**)&g_pfn_LogGlMateriali;
            *(void**)&g_pfnActive_LogGlMaterialiv = *(void**)&g_pfn_LogGlMaterialiv;
            *(void**)&g_pfnActive_LogGlMatrixMode = *(void**)&g_pfn_LogGlMatrixMode;
            *(void**)&g_pfnActive_LogGlMultMatrixd = *(void**)&g_pfn_LogGlMultMatrixd;
            *(void**)&g_pfnActive_LogGlMultMatrixf = *(void**)&g_pfn_LogGlMultMatrixf;
            *(void**)&g_pfnActive_FormatGlListModeName = *(void**)&g_pfn_FormatGlListModeName;
            *(void**)&g_pfnActive_LogGlNormal3b = *(void**)&g_pfn_LogGlNormal3b;
            *(void**)&g_pfnActive_LogGlNormal3bv = *(void**)&g_pfn_LogGlNormal3bv;
            *(void**)&g_pfnActive_LogGlNormal3d = *(void**)&g_pfn_LogGlNormal3d;
            *(void**)&g_pfnActive_LogGlNormal3dv = *(void**)&g_pfn_LogGlNormal3dv;
            *(void**)&g_pfnActive_LogGlNormal3f = *(void**)&g_pfn_LogGlNormal3f;
            *(void**)&g_pfnActive_LogGlNormal3fv = *(void**)&g_pfn_LogGlNormal3fv;
            *(void**)&g_pfnActive_LogGlNormal3i = *(void**)&g_pfn_LogGlNormal3i;
            *(void**)&g_pfnActive_LogGlNormal3iv = *(void**)&g_pfn_LogGlNormal3iv;
            *(void**)&g_pfnActive_LogGlNormal3s = *(void**)&g_pfn_LogGlNormal3s;
            *(void**)&g_pfnActive_LogGlNormal3sv = *(void**)&g_pfn_LogGlNormal3sv;
            *(void**)&g_pfnActive_FormatGlPixelTypeName = *(void**)&g_pfn_FormatGlPixelTypeName;
            *(void**)&g_pfnActive_LogGlOrtho = *(void**)&g_pfn_LogGlOrtho;
            *(void**)&g_pfnActive_LogGlPassThrough = *(void**)&g_pfn_LogGlPassThrough;
            *(void**)&g_pfnActive_LogGlPixelMapfv = *(void**)&g_pfn_LogGlPixelMapfv;
            *(void**)&g_pfnActive_LogGlPixelMapuiv = *(void**)&g_pfn_LogGlPixelMapuiv;
            *(void**)&g_pfnActive_LogGlPixelMapusv = *(void**)&g_pfn_LogGlPixelMapusv;
            *(void**)&g_pfnActive_LogGlPixelStoref = *(void**)&g_pfn_LogGlPixelStoref;
            *(void**)&g_pfnActive_LogGlPixelStorei = *(void**)&g_pfn_LogGlPixelStorei;
            *(void**)&g_pfnActive_LogGlPixelTransferf = *(void**)&g_pfn_LogGlPixelTransferf;
            *(void**)&g_pfnActive_LogGlPixelTransferi = *(void**)&g_pfn_LogGlPixelTransferi;
            *(void**)&g_pfnActive_LogGlPixelZoom = *(void**)&g_pfn_LogGlPixelZoom;
            *(void**)&g_pfnActive_LogGlPointSize = *(void**)&g_pfn_LogGlPointSize;
            *(void**)&g_pfnActive_LogGlPolygonMode = *(void**)&g_pfn_LogGlPolygonMode;
            *(void**)&g_pfnActive_LogGlPolygonOffset = *(void**)&g_pfn_LogGlPolygonOffset;
            *(void**)&g_pfnActive_LogGlPolygonStipple = *(void**)&g_pfn_LogGlPolygonStipple;
            *(void**)&g_pfnActive_LogGlPopAttrib = *(void**)&g_pfn_LogGlPopAttrib;
            *(void**)&g_pfnActive_LogGlPopClientAttrib = *(void**)&g_pfn_LogGlPopClientAttrib;
            *(void**)&g_pfnActive_LogGlPopMatrix = *(void**)&g_pfn_LogGlPopMatrix;
            *(void**)&g_pfnActive_LogGlPopName = *(void**)&g_pfn_LogGlPopName;
            *(void**)&g_pfnActive_LogGlPrioritizeTextures = *(void**)&g_pfn_LogGlPrioritizeTextures;
            *(void**)&g_pfnActive_LogGlPushAttrib = *(void**)&g_pfn_LogGlPushAttrib;
            *(void**)&g_pfnActive_LogGlPushClientAttrib = *(void**)&g_pfn_LogGlPushClientAttrib;
            *(void**)&g_pfnActive_LogGlPushMatrix = *(void**)&g_pfn_LogGlPushMatrix;
            *(void**)&g_pfnActive_LogGlPushName = *(void**)&g_pfn_LogGlPushName;
            *(void**)&g_pfnActive_LogGlRasterPos2d = *(void**)&g_pfn_LogGlRasterPos2d;
            *(void**)&g_pfnActive_LogGlRasterPos2dv = *(void**)&g_pfn_LogGlRasterPos2dv;
            *(void**)&g_pfnActive_LogGlRasterPos2f = *(void**)&g_pfn_LogGlRasterPos2f;
            *(void**)&g_pfnActive_LogGlRasterPos2fv = *(void**)&g_pfn_LogGlRasterPos2fv;
            *(void**)&g_pfnActive_LogGlRasterPos2i = *(void**)&g_pfn_LogGlRasterPos2i;
            *(void**)&g_pfnActive_LogGlRasterPos2iv = *(void**)&g_pfn_LogGlRasterPos2iv;
            *(void**)&g_pfnActive_LogGlRasterPos2s = *(void**)&g_pfn_LogGlRasterPos2s;
            *(void**)&g_pfnActive_LogGlRasterPos2sv = *(void**)&g_pfn_LogGlRasterPos2sv;
            *(void**)&g_pfnActive_LogGlRasterPos3d = *(void**)&g_pfn_LogGlRasterPos3d;
            *(void**)&g_pfnActive_LogGlRasterPos3dv = *(void**)&g_pfn_LogGlRasterPos3dv;
            *(void**)&g_pfnActive_LogGlRasterPos3f = *(void**)&g_pfn_LogGlRasterPos3f;
            *(void**)&g_pfnActive_LogGlRasterPos3fv = *(void**)&g_pfn_LogGlRasterPos3fv;
            *(void**)&g_pfnActive_LogGlRasterPos3i = *(void**)&g_pfn_LogGlRasterPos3i;
            *(void**)&g_pfnActive_LogGlRasterPos3iv = *(void**)&g_pfn_LogGlRasterPos3iv;
            *(void**)&g_pfnActive_LogGlRasterPos3s = *(void**)&g_pfn_LogGlRasterPos3s;
            *(void**)&g_pfnActive_LogGlRasterPos3sv = *(void**)&g_pfn_LogGlRasterPos3sv;
            *(void**)&g_pfnActive_LogGlRasterPos4d = *(void**)&g_pfn_LogGlRasterPos4d;
            *(void**)&g_pfnActive_LogGlRasterPos4dv = *(void**)&g_pfn_LogGlRasterPos4dv;
            *(void**)&g_pfnActive_LogGlRasterPos4f = *(void**)&g_pfn_LogGlRasterPos4f;
            *(void**)&g_pfnActive_LogGlRasterPos4fv = *(void**)&g_pfn_LogGlRasterPos4fv;
            *(void**)&g_pfnActive_LogGlRasterPos4i = *(void**)&g_pfn_LogGlRasterPos4i;
            *(void**)&g_pfnActive_LogGlRasterPos4iv = *(void**)&g_pfn_LogGlRasterPos4iv;
            *(void**)&g_pfnActive_LogGlRasterPos4s = *(void**)&g_pfn_LogGlRasterPos4s;
            *(void**)&g_pfnActive_LogGlRasterPos4sv = *(void**)&g_pfn_LogGlRasterPos4sv;
            *(void**)&g_pfnActive_LogGlReadBuffer = *(void**)&g_pfn_LogGlReadBuffer;
            *(void**)&g_pfnActive_LogGlReadPixels = *(void**)&g_pfn_LogGlReadPixels;
            *(void**)&g_pfnActive_LogGlRectd = *(void**)&g_pfn_LogGlRectd;
            *(void**)&g_pfnActive_LogGlRectdv = *(void**)&g_pfn_LogGlRectdv;
            *(void**)&g_pfnActive_LogGlRectf = *(void**)&g_pfn_LogGlRectf;
            *(void**)&g_pfnActive_LogGlRectfv = *(void**)&g_pfn_LogGlRectfv;
            *(void**)&g_pfnActive_LogGlRecti = *(void**)&g_pfn_LogGlRecti;
            *(void**)&g_pfnActive_LogGlRectiv = *(void**)&g_pfn_LogGlRectiv;
            *(void**)&g_pfnActive_LogGlRects = *(void**)&g_pfn_LogGlRects;
            *(void**)&g_pfnActive_LogGlRectsv = *(void**)&g_pfn_LogGlRectsv;
            *(void**)&g_pfnActive_LogGlRenderMode = *(void**)&g_pfn_LogGlRenderMode;
            *(void**)&g_pfnActive_LogGlRotated = *(void**)&g_pfn_LogGlRotated;
            *(void**)&g_pfnActive_LogGlRotatef = *(void**)&g_pfn_LogGlRotatef;
            *(void**)&g_pfnActive_LogGlScaled = *(void**)&g_pfn_LogGlScaled;
            *(void**)&g_pfnActive_LogGlScalef = *(void**)&g_pfn_LogGlScalef;
            *(void**)&g_pfnActive_LogGlScissor = *(void**)&g_pfn_LogGlScissor;
            *(void**)&g_pfnActive_LogGlSelectBuffer = *(void**)&g_pfn_LogGlSelectBuffer;
            *(void**)&g_pfnActive_LogGlShadeModel = *(void**)&g_pfn_LogGlShadeModel;
            *(void**)&g_pfnActive_LogGlStencilFunc = *(void**)&g_pfn_LogGlStencilFunc;
            *(void**)&g_pfnActive_LogGlStencilMask = *(void**)&g_pfn_LogGlStencilMask;
            *(void**)&g_pfnActive_LogGlStencilOp = *(void**)&g_pfn_LogGlStencilOp;
            *(void**)&g_pfnActive_LogGlTexCoord1d = *(void**)&g_pfn_LogGlTexCoord1d;
            *(void**)&g_pfnActive_LogGlTexCoord1dv = *(void**)&g_pfn_LogGlTexCoord1dv;
            *(void**)&g_pfnActive_LogGlTexCoord1f = *(void**)&g_pfn_LogGlTexCoord1f;
            *(void**)&g_pfnActive_LogGlTexCoord1fv = *(void**)&g_pfn_LogGlTexCoord1fv;
            *(void**)&g_pfnActive_LogGlTexCoord1i = *(void**)&g_pfn_LogGlTexCoord1i;
            *(void**)&g_pfnActive_LogGlTexCoord1iv = *(void**)&g_pfn_LogGlTexCoord1iv;
            *(void**)&g_pfnActive_LogGlTexCoord1s = *(void**)&g_pfn_LogGlTexCoord1s;
            *(void**)&g_pfnActive_LogGlTexCoord1sv = *(void**)&g_pfn_LogGlTexCoord1sv;
            *(void**)&g_pfnActive_LogGlTexCoord2d = *(void**)&g_pfn_LogGlTexCoord2d;
            *(void**)&g_pfnActive_LogGlTexCoord2dv = *(void**)&g_pfn_LogGlTexCoord2dv;
            *(void**)&g_pfnActive_LogGlTexCoord2f = *(void**)&g_pfn_LogGlTexCoord2f;
            *(void**)&g_pfnActive_LogGlTexCoord2fv = *(void**)&g_pfn_LogGlTexCoord2fv;
            *(void**)&g_pfnActive_LogGlTexCoord2i = *(void**)&g_pfn_LogGlTexCoord2i;
            *(void**)&g_pfnActive_LogGlTexCoord2iv = *(void**)&g_pfn_LogGlTexCoord2iv;
            *(void**)&g_pfnActive_LogGlTexCoord2s = *(void**)&g_pfn_LogGlTexCoord2s;
            *(void**)&g_pfnActive_LogGlTexCoord2sv = *(void**)&g_pfn_LogGlTexCoord2sv;
            *(void**)&g_pfnActive_LogGlTexCoord3d = *(void**)&g_pfn_LogGlTexCoord3d;
            *(void**)&g_pfnActive_LogGlTexCoord3dv = *(void**)&g_pfn_LogGlTexCoord3dv;
            *(void**)&g_pfnActive_LogGlTexCoord3f = *(void**)&g_pfn_LogGlTexCoord3f;
            *(void**)&g_pfnActive_LogGlTexCoord3fv = *(void**)&g_pfn_LogGlTexCoord3fv;
            *(void**)&g_pfnActive_LogGlTexCoord3i = *(void**)&g_pfn_LogGlTexCoord3i;
            *(void**)&g_pfnActive_LogGlTexCoord3iv = *(void**)&g_pfn_LogGlTexCoord3iv;
            *(void**)&g_pfnActive_LogGlTexCoord3s = *(void**)&g_pfn_LogGlTexCoord3s;
            *(void**)&g_pfnActive_LogGlTexCoord3sv = *(void**)&g_pfn_LogGlTexCoord3sv;
            *(void**)&g_pfnActive_LogGlTexCoord4d = *(void**)&g_pfn_LogGlTexCoord4d;
            *(void**)&g_pfnActive_LogGlTexCoord4dv = *(void**)&g_pfn_LogGlTexCoord4dv;
            *(void**)&g_pfnActive_LogGlTexCoord4f = *(void**)&g_pfn_LogGlTexCoord4f;
            *(void**)&g_pfnActive_LogGlTexCoord4fv = *(void**)&g_pfn_LogGlTexCoord4fv;
            *(void**)&g_pfnActive_LogGlTexCoord4i = *(void**)&g_pfn_LogGlTexCoord4i;
            *(void**)&g_pfnActive_LogGlTexCoord4iv = *(void**)&g_pfn_LogGlTexCoord4iv;
            *(void**)&g_pfnActive_LogGlTexCoord4s = *(void**)&g_pfn_LogGlTexCoord4s;
            *(void**)&g_pfnActive_LogGlTexCoord4sv = *(void**)&g_pfn_LogGlTexCoord4sv;
            *(void**)&g_pfnActive_LogGlTexCoordPointer = *(void**)&g_pfn_LogGlTexCoordPointer;
            *(void**)&g_pfnActive_LogGlTexEnvf = *(void**)&g_pfn_LogGlTexEnvf;
            *(void**)&g_pfnActive_LogGlTexEnvfv = *(void**)&g_pfn_LogGlTexEnvfv;
            *(void**)&g_pfnActive_LogGlTexEnvi = *(void**)&g_pfn_LogGlTexEnvi;
            *(void**)&g_pfnActive_LogGlTexEnviv = *(void**)&g_pfn_LogGlTexEnviv;
            *(void**)&g_pfnActive_LogGlTexGend = *(void**)&g_pfn_LogGlTexGend;
            *(void**)&g_pfnActive_LogGlTexGendv = *(void**)&g_pfn_LogGlTexGendv;
            *(void**)&g_pfnActive_LogGlTexGenf = *(void**)&g_pfn_LogGlTexGenf;
            *(void**)&g_pfnActive_LogGlTexGenfv = *(void**)&g_pfn_LogGlTexGenfv;
            *(void**)&g_pfnActive_LogGlTexGeni = *(void**)&g_pfn_LogGlTexGeni;
            *(void**)&g_pfnActive_LogGlTexGeniv = *(void**)&g_pfn_LogGlTexGeniv;
            *(void**)&g_pfnActive_LogGlTexImage1D = *(void**)&g_pfn_LogGlTexImage1D;
            *(void**)&g_pfnActive_LogGlTexImage2D = *(void**)&g_pfn_LogGlTexImage2D;
            *(void**)&g_pfnActive_LogGlTexParameterf = *(void**)&g_pfn_LogGlTexParameterf;
            *(void**)&g_pfnActive_LogGlTexParameterfv = *(void**)&g_pfn_LogGlTexParameterfv;
            *(void**)&g_pfnActive_LogGlTexParameteri = *(void**)&g_pfn_LogGlTexParameteri;
            *(void**)&g_pfnActive_LogGlTexParameteriv = *(void**)&g_pfn_LogGlTexParameteriv;
            *(void**)&g_pfnActive_LogGlTexSubImage1D = *(void**)&g_pfn_LogGlTexSubImage1D;
            *(void**)&g_pfnActive_LogGlTexSubImage2D = *(void**)&g_pfn_LogGlTexSubImage2D;
            *(void**)&g_pfnActive_LogGlTranslated = *(void**)&g_pfn_LogGlTranslated;
            *(void**)&g_pfnActive_LogGlTranslatef = *(void**)&g_pfn_LogGlTranslatef;
            *(void**)&g_pfnActive_LogGlVertex2d = *(void**)&g_pfn_LogGlVertex2d;
            *(void**)&g_pfnActive_LogGlVertex2dv = *(void**)&g_pfn_LogGlVertex2dv;
            *(void**)&g_pfnActive_LogGlVertex2f = *(void**)&g_pfn_LogGlVertex2f;
            *(void**)&g_pfnActive_LogGlVertex2fv = *(void**)&g_pfn_LogGlVertex2fv;
            *(void**)&g_pfnActive_LogGlVertex2i = *(void**)&g_pfn_LogGlVertex2i;
            *(void**)&g_pfnActive_LogGlVertex2iv = *(void**)&g_pfn_LogGlVertex2iv;
            *(void**)&g_pfnActive_LogGlVertex2s = *(void**)&g_pfn_LogGlVertex2s;
            *(void**)&g_pfnActive_LogGlVertex2sv = *(void**)&g_pfn_LogGlVertex2sv;
            *(void**)&g_pfnActive_LogGlVertex3d = *(void**)&g_pfn_LogGlVertex3d;
            *(void**)&g_pfnActive_LogGlVertex3dv = *(void**)&g_pfn_LogGlVertex3dv;
            *(void**)&g_pfnActive_LogGlVertex3f = *(void**)&g_pfn_LogGlVertex3f;
            *(void**)&g_pfnActive_LogGlVertex3fv = *(void**)&g_pfn_LogGlVertex3fv;
            *(void**)&g_pfnActive_LogGlVertex3i = *(void**)&g_pfn_LogGlVertex3i;
            *(void**)&g_pfnActive_LogGlVertex3iv = *(void**)&g_pfn_LogGlVertex3iv;
            *(void**)&g_pfnActive_LogGlVertex3s = *(void**)&g_pfn_LogGlVertex3s;
            *(void**)&g_pfnActive_LogGlVertex3sv = *(void**)&g_pfn_LogGlVertex3sv;
            *(void**)&g_pfnActive_LogGlVertex4d = *(void**)&g_pfn_LogGlVertex4d;
            *(void**)&g_pfnActive_LogGlVertex4dv = *(void**)&g_pfn_LogGlVertex4dv;
            *(void**)&g_pfnActive_LogGlVertex4f = *(void**)&g_pfn_LogGlVertex4f;
            *(void**)&g_pfnActive_LogGlVertex4fv = *(void**)&g_pfn_LogGlVertex4fv;
            *(void**)&g_pfnActive_LogGlVertex4i = *(void**)&g_pfn_LogGlVertex4i;
            *(void**)&g_pfnActive_LogGlVertex4iv = *(void**)&g_pfn_LogGlVertex4iv;
            *(void**)&g_pfnActive_LogGlVertex4s = *(void**)&g_pfn_LogGlVertex4s;
            *(void**)&g_pfnActive_LogGlVertex4sv = *(void**)&g_pfn_LogGlVertex4sv;
            *(void**)&g_pfnActive_LogGlVertexPointer = *(void**)&g_pfn_LogGlVertexPointer;
            *(void**)&g_pfnActive_LogGlViewport = *(void**)&g_pfn_LogGlViewport;
            *(void**)&g_pfnActive_LogWglCopyContext = *(void**)&g_pfn_LogWglCopyContext;
            *(void**)&g_pfnActive_LogWglCreateContext = *(void**)&g_pfn_LogWglCreateContext;
            *(void**)&g_pfnActive_LogWglCreateLayerContext = *(void**)&g_pfn_LogWglCreateLayerContext;
            *(void**)&g_pfnActive_LogWglDeleteContext = *(void**)&g_pfn_LogWglDeleteContext;
            *(void**)&g_pfnActive_LogWglGetCurrentContext = *(void**)&g_pfn_LogWglGetCurrentContext;
            *(void**)&g_pfnActive_LogWglGetCurrentDC = *(void**)&g_pfn_LogWglGetCurrentDC;
            *(void**)&g_pfnActive_LogWglGetProcAddress = *(void**)&g_pfn_LogWglGetProcAddress;
            *(void**)&g_pfnActive_LogWglMakeCurrent = *(void**)&g_pfn_LogWglMakeCurrent;
            *(void**)&g_pfnActive_LogWglShareLists = *(void**)&g_pfn_LogWglShareLists;
            *(void**)&g_pfnActive_LogWglChoosePixelFormat = *(void**)&g_pfn_LogWglChoosePixelFormat;
            *(void**)&g_pfnActive_LogWglDescribePixelFormat = *(void**)&g_pfn_LogWglDescribePixelFormat;
            *(void**)&g_pfnActive_LogWglSetPixelFormat = *(void**)&g_pfn_LogWglSetPixelFormat;
            *(void**)&g_pfnActive_LogWglSwapBuffers = *(void**)&g_pfn_LogWglSwapBuffers;
            *(void**)&g_pfnActive_LogWglChoosePixelFormat_20065ea0 = *(void**)&g_pfn_LogWglChoosePixelFormat_20065ea0;
            *(void**)&g_pfnActive_LogWglDescribePixelFormat_20065ed0 = *(void**)&g_pfn_LogWglDescribePixelFormat_20065ed0;
            *(void**)&g_pfnActive_LogWglGetPixelFormat = *(void**)&g_pfn_LogWglGetPixelFormat;
            *(void**)&g_pfnActive_LogWglSetPixelFormat_20065f40 = *(void**)&g_pfn_LogWglSetPixelFormat_20065f40;
            *(void**)&g_pfnActive_LogWglSwapBuffers_20065f70 = *(void**)&g_pfn_LogWglSwapBuffers_20065f70;
            *(void**)&g_pfnActive_LogGlColorTableEXT = *(void**)&g_pfn_LogGlColorTableEXT;
            *(void**)&g_pfnActive_LogGlColorSubTableEXT = *(void**)&g_pfn_LogGlColorSubTableEXT;
            *(void**)&g_pfnActive_LogGlGetColorTableEXT = *(void**)&g_pfn_LogGlGetColorTableEXT;
            *(void**)&g_pfnActive_LogGlGetColorTableParameterivEXT = *(void**)&g_pfn_LogGlGetColorTableParameterivEXT;
            *(void**)&g_pfnActive_LogGlGetColorTableParameterfvEXT = *(void**)&g_pfn_LogGlGetColorTableParameterfvEXT;
            *(void**)&g_pfnActive_LogGlCompressedTexImage3DARB = *(void**)&g_pfn_LogGlCompressedTexImage3DARB;
            *(void**)&g_pfnActive_LogGlCompressedTexImage2DARB = *(void**)&g_pfn_LogGlCompressedTexImage2DARB;
            *(void**)&g_pfnActive_LogGlCompressedTexImage1DARB = *(void**)&g_pfn_LogGlCompressedTexImage1DARB;
            *(void**)&g_pfnActive_LogGlCompressedTexSubImage3DARB = *(void**)&g_pfn_LogGlCompressedTexSubImage3DARB;
            *(void**)&g_pfnActive_LogGlCompressedTexSubImage2DARB = *(void**)&g_pfn_LogGlCompressedTexSubImage2DARB;
            *(void**)&g_pfnActive_LogGlCompressedTexSubImage1DARB = *(void**)&g_pfn_LogGlCompressedTexSubImage1DARB;
            *(void**)&g_pfnActive_LogGlGetCompressedTexImageARB = *(void**)&g_pfn_LogGlGetCompressedTexImageARB;
            *(void**)&g_pfnActive_LogGlLockArraysEXT = *(void**)&g_pfn_LogGlLockArraysEXT;
            *(void**)&g_pfnActive_LogGlUnlockArraysEXT = *(void**)&g_pfn_LogGlUnlockArraysEXT;
            *(void**)&g_pfnActive_LogWglSwapIntervalEXT = *(void**)&g_pfn_LogWglSwapIntervalEXT;
            *(void**)&g_pfnActive_LogWglGetPixelFormatAttribivARB = *(void**)&g_pfn_LogWglGetPixelFormatAttribivARB;
            *(void**)&g_pfnActive_LogWglGetPixelFormatAttribfvARB = *(void**)&g_pfn_LogWglGetPixelFormatAttribfvARB;
            *(void**)&g_pfnActive_LogWglChoosePixelFormatARB = *(void**)&g_pfn_LogWglChoosePixelFormatARB;
            *(void**)&g_pfnActive_LogWglMakeContextCurrentARB = *(void**)&g_pfn_LogWglMakeContextCurrentARB;
            *(void**)&g_pfnActive_LogWglGetCurrentReadDCARB = *(void**)&g_pfn_LogWglGetCurrentReadDCARB;
            *(void**)&g_pfnActive_LogWglCreatePbufferARB = *(void**)&g_pfn_LogWglCreatePbufferARB;
            *(void**)&g_pfnActive_LogWglGetPbufferDCARB = *(void**)&g_pfn_LogWglGetPbufferDCARB;
            *(void**)&g_pfnActive_LogWglReleasePbufferDCARB = *(void**)&g_pfn_LogWglReleasePbufferDCARB;
            *(void**)&g_pfnActive_LogWglDestroyPbufferARB = *(void**)&g_pfn_LogWglDestroyPbufferARB;
            *(void**)&g_pfnActive_LogWglQueryPbufferARB = *(void**)&g_pfn_LogWglQueryPbufferARB;
            *(void**)&g_pfnActive_LogWglGetDeviceGammaRamp3DFX = *(void**)&g_pfn_LogWglGetDeviceGammaRamp3DFX;
            *(void**)&g_pfnActive_LogWglSetDeviceGammaRamp3DFX = *(void**)&g_pfn_LogWglSetDeviceGammaRamp3DFX;
            *(void**)&g_pfnActive_LogGlMultiTexCoord1fARB = *(void**)&g_pfn_LogGlMultiTexCoord1fARB;
            *(void**)&g_pfnActive_LogGlMultiTexCoord2fARB = *(void**)&g_pfn_LogGlMultiTexCoord2fARB;
            *(void**)&g_pfnActive_LogGlMultiTexCoord3fARB = *(void**)&g_pfn_LogGlMultiTexCoord3fARB;
            *(void**)&g_pfnActive_LogGlMultiTexCoord4fARB = *(void**)&g_pfn_LogGlMultiTexCoord4fARB;
            *(void**)&g_pfnActive_LogGlMultiTexCoord1fvARB = *(void**)&g_pfn_LogGlMultiTexCoord1fvARB;
            *(void**)&g_pfnActive_LogGlMultiTexCoord2fvARB = *(void**)&g_pfn_LogGlMultiTexCoord2fvARB;
            *(void**)&g_pfnActive_LogGlMultiTexCoord3fvARB = *(void**)&g_pfn_LogGlMultiTexCoord3fvARB;
            *(void**)&g_pfnActive_LogGlMultiTexCoord4fvARB = *(void**)&g_pfn_LogGlMultiTexCoord4fvARB;
            *(void**)&g_pfnActive_LogGlActiveTextureARB = *(void**)&g_pfn_LogGlActiveTextureARB;
            *(void**)&g_pfnActive_LogGlClientActiveTextureARB = *(void**)&g_pfn_LogGlClientActiveTextureARB;
            *(void**)&g_pfnActive_LogGlPointParameterfEXT = *(void**)&g_pfn_LogGlPointParameterfEXT;
            *(void**)&g_pfnActive_LogGlPointParameterfvEXT = *(void**)&g_pfn_LogGlPointParameterfvEXT;
            *(void**)&g_pfnActive_LogGlCullParameterdvSGI = *(void**)&g_pfn_LogGlCullParameterdvSGI;
            *(void**)&g_pfnActive_LogGlCullParameterfvSGI = *(void**)&g_pfn_LogGlCullParameterfvSGI;
            *(void**)&g_pfnActive_LogGlVertexArrayRangeNV = *(void**)&g_pfn_LogGlVertexArrayRangeNV;
            *(void**)&g_pfnActive_LogGlFlushVertexArrayRangeNV = *(void**)&g_pfn_LogGlFlushVertexArrayRangeNV;
            *(void**)&g_pfnActive_LogWglAllocateMemoryNV = *(void**)&g_pfn_LogWglAllocateMemoryNV;
            *(void**)&g_pfnActive_LogWglFreeMemoryNV = *(void**)&g_pfn_LogWglFreeMemoryNV;
            *(void**)&g_pfnActive_LogGlDeleteFencesNV = *(void**)&g_pfn_LogGlDeleteFencesNV;
            *(void**)&g_pfnActive_LogGlGenFencesNV = *(void**)&g_pfn_LogGlGenFencesNV;
            *(void**)&g_pfnActive_LogGlIsFenceNV = *(void**)&g_pfn_LogGlIsFenceNV;
            *(void**)&g_pfnActive_LogGlTestFenceNV = *(void**)&g_pfn_LogGlTestFenceNV;
            *(void**)&g_pfnActive_LogGlGetFenceivNV = *(void**)&g_pfn_LogGlGetFenceivNV;
            *(void**)&g_pfnActive_LogGlFinishFenceNV = *(void**)&g_pfn_LogGlFinishFenceNV;
            *(void**)&g_pfnActive_FormatGlFenceConditionName = *(void**)&g_pfn_FormatGlFenceConditionName;
            *(void**)&g_pfnActive_LogGlSecondaryColor3bEXT = *(void**)&g_pfn_LogGlSecondaryColor3bEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3bvEXT = *(void**)&g_pfn_LogGlSecondaryColor3bvEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3dEXT = *(void**)&g_pfn_LogGlSecondaryColor3dEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3dvEXT = *(void**)&g_pfn_LogGlSecondaryColor3dvEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3fEXT = *(void**)&g_pfn_LogGlSecondaryColor3fEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3fvEXT = *(void**)&g_pfn_LogGlSecondaryColor3fvEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3iEXT = *(void**)&g_pfn_LogGlSecondaryColor3iEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3ivEXT = *(void**)&g_pfn_LogGlSecondaryColor3ivEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3sEXT = *(void**)&g_pfn_LogGlSecondaryColor3sEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3svEXT = *(void**)&g_pfn_LogGlSecondaryColor3svEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3ubEXT = *(void**)&g_pfn_LogGlSecondaryColor3ubEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3ubvEXT = *(void**)&g_pfn_LogGlSecondaryColor3ubvEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3uiEXT = *(void**)&g_pfn_LogGlSecondaryColor3uiEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3uivEXT = *(void**)&g_pfn_LogGlSecondaryColor3uivEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3usEXT = *(void**)&g_pfn_LogGlSecondaryColor3usEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColor3usvEXT = *(void**)&g_pfn_LogGlSecondaryColor3usvEXT;
            *(void**)&g_pfnActive_LogGlSecondaryColorPointerEXT = *(void**)&g_pfn_LogGlSecondaryColorPointerEXT;
            *(void**)&g_pfnActive_LogGlCombinerParameterfvNV = *(void**)&g_pfn_LogGlCombinerParameterfvNV;
            *(void**)&g_pfnActive_LogGlCombinerParameterfNV = *(void**)&g_pfn_LogGlCombinerParameterfNV;
            *(void**)&g_pfnActive_LogGlCombinerParameterivNV = *(void**)&g_pfn_LogGlCombinerParameterivNV;
            *(void**)&g_pfnActive_LogGlCombinerParameteriNV = *(void**)&g_pfn_LogGlCombinerParameteriNV;
            *(void**)&g_pfnActive_LogGlCombinerInputNV = *(void**)&g_pfn_LogGlCombinerInputNV;
            *(void**)&g_pfnActive_LogGlCombinerOutputNV = *(void**)&g_pfn_LogGlCombinerOutputNV;
            *(void**)&g_pfnActive_LogGlFinalCombinerInputNV = *(void**)&g_pfn_LogGlFinalCombinerInputNV;
            *(void**)&g_pfnActive_LogGlGetCombinerInputParameterfvNV = *(void**)&g_pfn_LogGlGetCombinerInputParameterfvNV;
            *(void**)&g_pfnActive_LogGlGetCombinerInputParameterivNV = *(void**)&g_pfn_LogGlGetCombinerInputParameterivNV;
            *(void**)&g_pfnActive_LogGlGetCombinerOutputParameterfvNV = *(void**)&g_pfn_LogGlGetCombinerOutputParameterfvNV;
            *(void**)&g_pfnActive_LogGlGetCombinerOutputParameterivNV = *(void**)&g_pfn_LogGlGetCombinerOutputParameterivNV;
            *(void**)&g_pfnActive_LogGlGetFinalCombinerInputParameterfvNV = *(void**)&g_pfn_LogGlGetFinalCombinerInputParameterfvNV;
            *(void**)&g_pfnActive_LogGlGetFinalCombinerInputParameterivNV = *(void**)&g_pfn_LogGlGetFinalCombinerInputParameterivNV;
            *(void**)&g_pfnActive_LogGlCombinerStageParameterfvNV = *(void**)&g_pfn_LogGlCombinerStageParameterfvNV;
            *(void**)&g_pfnActive_LogGlGetCombinerStageParameterfvNV = *(void**)&g_pfn_LogGlGetCombinerStageParameterfvNV;
            *(void**)&g_pfnActive_LogGlAreProgramsResidentNV = *(void**)&g_pfn_LogGlAreProgramsResidentNV;
            *(void**)&g_pfnActive_LogGlBindProgramNV = *(void**)&g_pfn_LogGlBindProgramNV;
            *(void**)&g_pfnActive_LogGlDeleteProgramsNV = *(void**)&g_pfn_LogGlDeleteProgramsNV;
            *(void**)&g_pfnActive_LogGlExecuteProgramNV = *(void**)&g_pfn_LogGlExecuteProgramNV;
            *(void**)&g_pfnActive_LogGlGenProgramsNV = *(void**)&g_pfn_LogGlGenProgramsNV;
            *(void**)&g_pfnActive_LogGlGetProgramParameterdvNV = *(void**)&g_pfn_LogGlGetProgramParameterdvNV;
            *(void**)&g_pfnActive_LogGlGetProgramParameterfvNV = *(void**)&g_pfn_LogGlGetProgramParameterfvNV;
            *(void**)&g_pfnActive_LogGlGetProgramivNV = *(void**)&g_pfn_LogGlGetProgramivNV;
            *(void**)&g_pfnActive_LogGlGetProgramStringNV = *(void**)&g_pfn_LogGlGetProgramStringNV;
            *(void**)&g_pfnActive_LogGlGetTrackMatrixivNV = *(void**)&g_pfn_LogGlGetTrackMatrixivNV;
            *(void**)&g_pfnActive_LogGlGetVertexAttribdvNV = *(void**)&g_pfn_LogGlGetVertexAttribdvNV;
            *(void**)&g_pfnActive_LogGlGetVertexAttribfvNV = *(void**)&g_pfn_LogGlGetVertexAttribfvNV;
            *(void**)&g_pfnActive_LogGlGetVertexAttribivNV = *(void**)&g_pfn_LogGlGetVertexAttribivNV;
            *(void**)&g_pfnActive_LogGlIsProgramNV = *(void**)&g_pfn_LogGlIsProgramNV;
            *(void**)&g_pfnActive_LogGlLoadProgramNV = *(void**)&g_pfn_LogGlLoadProgramNV;
            *(void**)&g_pfnActive_LogGlProgramParameter4dNV = *(void**)&g_pfn_LogGlProgramParameter4dNV;
            *(void**)&g_pfnActive_LogGlProgramParameter4dvNV = *(void**)&g_pfn_LogGlProgramParameter4dvNV;
            *(void**)&g_pfnActive_LogGlProgramParameter4fNV = *(void**)&g_pfn_LogGlProgramParameter4fNV;
            *(void**)&g_pfnActive_LogGlProgramParameter4fvNV = *(void**)&g_pfn_LogGlProgramParameter4fvNV;
            *(void**)&g_pfnActive_LogGlProgramParameters4dvNV = *(void**)&g_pfn_LogGlProgramParameters4dvNV;
            *(void**)&g_pfnActive_LogGlProgramParameters4fvNV = *(void**)&g_pfn_LogGlProgramParameters4fvNV;
            *(void**)&g_pfnActive_LogGlRequestResidentProgramsNV = *(void**)&g_pfn_LogGlRequestResidentProgramsNV;
            *(void**)&g_pfnActive_LogGlTrackMatrixNV = *(void**)&g_pfn_LogGlTrackMatrixNV;
            *(void**)&g_pfnActive_LogGlVertexAttribPointerNV = *(void**)&g_pfn_LogGlVertexAttribPointerNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib1dNV = *(void**)&g_pfn_LogGlVertexAttrib1dNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib1dvNV = *(void**)&g_pfn_LogGlVertexAttrib1dvNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib1fNV = *(void**)&g_pfn_LogGlVertexAttrib1fNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib1fvNV = *(void**)&g_pfn_LogGlVertexAttrib1fvNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib1sNV = *(void**)&g_pfn_LogGlVertexAttrib1sNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib1svNV = *(void**)&g_pfn_LogGlVertexAttrib1svNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib2dNV = *(void**)&g_pfn_LogGlVertexAttrib2dNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib2dvNV = *(void**)&g_pfn_LogGlVertexAttrib2dvNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib2fNV = *(void**)&g_pfn_LogGlVertexAttrib2fNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib2fvNV = *(void**)&g_pfn_LogGlVertexAttrib2fvNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib2sNV = *(void**)&g_pfn_LogGlVertexAttrib2sNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib2svNV = *(void**)&g_pfn_LogGlVertexAttrib2svNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib3dNV = *(void**)&g_pfn_LogGlVertexAttrib3dNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib3dvNV = *(void**)&g_pfn_LogGlVertexAttrib3dvNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib3fNV = *(void**)&g_pfn_LogGlVertexAttrib3fNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib3fvNV = *(void**)&g_pfn_LogGlVertexAttrib3fvNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib3sNV = *(void**)&g_pfn_LogGlVertexAttrib3sNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib3svNV = *(void**)&g_pfn_LogGlVertexAttrib3svNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib4dNV = *(void**)&g_pfn_LogGlVertexAttrib4dNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib4dvNV = *(void**)&g_pfn_LogGlVertexAttrib4dvNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib4fNV = *(void**)&g_pfn_LogGlVertexAttrib4fNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib4fvNV = *(void**)&g_pfn_LogGlVertexAttrib4fvNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib4sNV = *(void**)&g_pfn_LogGlVertexAttrib4sNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib4svNV = *(void**)&g_pfn_LogGlVertexAttrib4svNV;
            *(void**)&g_pfnActive_LogGlVertexAttrib4ubvNV = *(void**)&g_pfn_LogGlVertexAttrib4ubvNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs1dvNV = *(void**)&g_pfn_LogGlVertexAttribs1dvNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs1fvNV = *(void**)&g_pfn_LogGlVertexAttribs1fvNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs1svNV = *(void**)&g_pfn_LogGlVertexAttribs1svNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs2dvNV = *(void**)&g_pfn_LogGlVertexAttribs2dvNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs2fvNV = *(void**)&g_pfn_LogGlVertexAttribs2fvNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs2svNV = *(void**)&g_pfn_LogGlVertexAttribs2svNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs3dvNV = *(void**)&g_pfn_LogGlVertexAttribs3dvNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs3fvNV = *(void**)&g_pfn_LogGlVertexAttribs3fvNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs3svNV = *(void**)&g_pfn_LogGlVertexAttribs3svNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs4dvNV = *(void**)&g_pfn_LogGlVertexAttribs4dvNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs4fvNV = *(void**)&g_pfn_LogGlVertexAttribs4fvNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs4svNV = *(void**)&g_pfn_LogGlVertexAttribs4svNV;
            *(void**)&g_pfnActive_LogGlVertexAttribs4ubvNV = *(void**)&g_pfn_LogGlVertexAttribs4ubvNV;
        }
    }
}

} // extern "C"

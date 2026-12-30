#include "ogl_renderer.h"
#include "ogl_cvars.h"

extern "C" {
#define CVAR(name, value, flags) ShineConsoleVariable g_cvar_##name = { #name, value, flags };
#include "ogl_cvars.inc"
#undef CVAR
int DAT_204bd604;

void __cdecl MarkConsoleVariableModified(ShineConsoleVariable* variable) {
    variable->flags |= 2;
}

void __cdecl VisitRendererConsoleVariables();

void __cdecl VisitRendererVariablesWithLocalCallback() {
    if (DAT_204bd604) {
        DAT_204bd604 = 0;
        OGLCvarCallback old = g_pfnRegister_cvar;
        g_pfnRegister_cvar = MarkConsoleVariableModified;
        VisitRendererConsoleVariables();
        g_pfnRegister_cvar = old;
        DAT_204bd604 = 0;
    }
}

void __cdecl VisitRendererVariablesWithEngineCallback() {
    if (DAT_204bd604) {
        DAT_204bd604 = 0;
        OGLCvarCallback old = g_pfnRegister_cvar;
        g_pfnRegister_cvar = g_pfnUnregister_cvar;
        VisitRendererConsoleVariables();
        g_pfnRegister_cvar = old;
        DAT_204bd604 = 0;
    }
}

// Each call reloads the callback. Registration order differs from storage order.
#define VISIT(name) g_pfnRegister_cvar(&g_cvar_##name)
void __cdecl VisitRendererConsoleVariables() {
    if (DAT_204bd604) return;
    VISIT(r_Hand);
    VISIT(r_FullBright);
    VISIT(r_DrawObjects);
    VISIT(r_DrawWorld);
    VISIT(r_NoVis);
    VISIT(r_NoCull);
    VISIT(r_FacePlaneCull);
    VISIT(r_Intensity);
    VISIT(r_VertexLight);
    VISIT(r_MapOverbrightBits);
    VISIT(r_OverbrightBits);
    VISIT(r_ShowLightInfo);
    VISIT(r_displayRefresh);
    VISIT(r_NoLightStyles);
    VISIT(r_NoLightStylesFlare);
    VISIT(r_SimpleMipmaps);
    VISIT(r_HWLights);
    VISIT(r_NoParticles);
    VISIT(r_Curves);
    VISIT(r_TextureBits);
    VISIT(r_TexResolution);
    VISIT(r_TexProcedures);
    VISIT(r_PalettedTextures);
    VISIT(r_Terrains);
    VISIT(r_NoDraw);
    VISIT(r_NoBindTextures);
    VISIT(r_UseHWEffectors);
    VISIT(r_LogUsedTextures);
    VISIT(r_AmbientLightScale);
    VISIT(r_DirectLightScale);
    VISIT(r_Shadows);
    VISIT(r_UseBumpmap);
    VISIT(r_TexResampleType);
    VISIT(r_UseMultitexture);
    VISIT(r_BorderTexture);
    VISIT(r_ShowLines);
    VISIT(r_ShowNormals);
    VISIT(r_NormalsLength);
    VISIT(r_Shininess);
    VISIT(r_SmoothDlights);
    VISIT(r_DynamicLights);
    VISIT(r_RB_AlwaysColors);
    VISIT(r_SkyFlat);
    VISIT(r_SkyRendType);
    VISIT(r_SkyQuality);
    VISIT(r_SkyColor);
    VISIT(r_SkyAlways);
    VISIT(r_SkyCull);
    VISIT(r_CurveSubdivisions);
    VISIT(r_CurveLodBias);
    VISIT(r_MotModelRenderType);
    VISIT(r_MotModelNoDeform);
    VISIT(r_MotModelLodBias);
    VISIT(r_NoMotModel);
    VISIT(r_MeshModelLodBias);
    VISIT(r_NoMeshModel);
    VISIT(r_Custom_Offs_Viewmodel);
    VISIT(r_NoHWgamma);
    VISIT(r_WaveScale);
    VISIT(r_TwoPartFog);
    VISIT(r_FogNoTess);
    VISIT(r_LightMap);
    VISIT(r_DetailTextures);
    VISIT(r_DetailDistance);
    VISIT(r_DetailNums);
    VISIT(r_DetailScale);
    VISIT(r_DetailDefault);
    VISIT(r_LockPVS);
    VISIT(r_ZNear);
    VISIT(r_ZFar);
    VISIT(r_NoPortals);
    VISIT(r_NoFog);
    VISIT(r_NoLightCalc);
    VISIT(r_PortalsRecursive);
    VISIT(r_Coronas);
    VISIT(r_CoronaFade);
    VISIT(r_Trees);
    VISIT(r_SunFlares);
    VISIT(r_MeasureOverdraw);
    VISIT(r_QuantizeDither);
    VISIT(r_Texture_Filter_Anisotropic);
    VISIT(r_CompressTextures);
    DAT_204bd604 = 1;
}
}

void OGLRenderer::VisitRendererConfigurationWithLocalCallbacks() {
    try {
        VisitRendererVariablesWithLocalCallback();
        OGLCvarCallback old = g_pfnRegister_cvar;
        g_pfnRegister_cvar = MarkConsoleVariableModified;
        OpenGLRegisterConfigurationVariables();
        g_pfnRegister_cvar = old;
    } OGL_CATCH("CRender3DOpenGL::mfChangeVariables")
}

void OGLRenderer::VisitRendererConfigurationWithEngineCallbacks() {
    try {
        VisitRendererVariablesWithEngineCallback();
        OGLCvarCallback old = g_pfnRegister_cvar;
        g_pfnRegister_cvar = g_pfnUnregister_cvar;
        OpenGLRegisterConfigurationVariables();
        g_pfnRegister_cvar = old;
    } OGL_CATCH("CRender3DOpenGL::mfUnRegisterVariables")
}

void OGLRenderer::OpenGLRegisterConfigurationVariables() {
    try {
        VisitRendererConsoleVariables();
        VISIT(gl_Ignore_Errors);
        VISIT(gl_UseExtensions);
        VISIT(gl_AllowSoftware);
        VISIT(gl_Log);
        VISIT(gl_Round_Down);
        VISIT(gl_Finish);
        VISIT(gl_Clear);
        VISIT(gl_Driver);
        VISIT(gl_TextureFilter);
        VISIT(gl_SquareTextures);
        VISIT(gl_DrawBuffer);
        VISIT(gl_Stereo);
        VISIT(gl_MaxTextureSize);
        VISIT(gl_RB_Verts);
        VISIT(gl_RB_Tris);
        VISIT(gl_Primitives);
        VISIT(gl_NoHWfog);
        VISIT(gl_MipProcedures);
        VISIT(gl_OffsetFactor);
        VISIT(gl_OffsetUnits);
        VISIT(gl_PreBuildGeometry);
        VISIT(GL_3DFX_gamma_control);
        VISIT(GL_ARB_multitexture);
        VISIT(GL_ARB_texture_compression);
        VISIT(GL_ARB_pbuffer);
        VISIT(GL_ARB_pixel_format);
        VISIT(GL_EXT_texture_filter_anisotropic);
        VISIT(GL_EXT_Compiled_Vertex_Array);
        VISIT(GL_EXT_bgra);
        VISIT(GL_EXT_texture_env_add);
        VISIT(GL_EXT_swapcontrol);
        VISIT(GL_EXT_texture_cube_map);
        VISIT(GL_EXT_separate_specular_color);
        VISIT(GL_EXT_secondary_color);
        VISIT(GL_EXT_paletted_texture);
        VISIT(GL_NV_texture_env_combine4);
        VISIT(GL_NV_vertex_array_range);
        VISIT(GL_NV_fence);
        VISIT(GL_NV_texgen_reflection);
        VISIT(GL_NV_texgen_emboss);
        VISIT(GL_NV_register_combiners);
        VISIT(GL_NV_vertex_program);
        VISIT(GL_NV_texture_rectangle);
        VISIT(GL_NV_texture_shader);
        VISIT(GL_SGIX_depth_texture);
        VISIT(GL_SGIX_shadow);
        VISIT(gl_SwapInterval);
        VISIT(gl_BumpMode);
        VISIT(gl_BumpShadowing);
    } OGL_CATCH("CRender3DOpenGL::mfRegisterVariables")
}
#undef VISIT

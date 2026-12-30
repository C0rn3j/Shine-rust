#include "ogl_texture.h"
#include "ogl_cvars.h"
#include "ogl_calls.h"
#include "ogl_view.h"

extern "C" {
int g_nGl_cull_face_mode = 1;
void __cdecl GenerateNormalizationCubeMap(int);
}

void OGLRenderer::OpenGLApplyPackedRenderState(uint flags) {
    uint changed = flags ^ packed_render_state;
    if (!changed) return;
    if (changed & 0x2000) {
        if (flags & 0x2000) {
            glTexParameterf(0xde1, 0x2802, 0x2900);
            glTexParameterf(0xde1, 0x2803, 0x2900);
        } else {
            glTexParameterf(0xde1, 0x2802, 0x2901);
            glTexParameterf(0xde1, 0x2803, 0x2901);
        }
    }
    if (changed & 0x100000) {
        if (flags & 0x100000) glDepthFunc(0x202);
        else glDepthFunc(0x203);
    }
    if (changed & 255) {
        if ((flags & 255) == 255) {
            flags = (flags & ~255) | (packed_render_state & 255);
        } else if (flags & 255) {
            // Invalid blend codes rely on the engine fatal callback terminating.
            uint src, dst;
            switch (flags & 15) {
            case 1: src = 0; break;
            case 2: src = 1; break;
            case 3: src = 0x306; break;
            case 4: src = 0x307; break;
            case 5: src = 0x302; break;
            case 6: src = 0x303; break;
            case 7: src = 0x304; break;
            case 8: src = 0x305; break;
            case 9: src = 0x308; break;
            default:
                g_pEngine_import->methods->fatal(g_pEngine_import,
                    "CRender3DOpenGL::mfState: invalid src blend state bits '%d'", flags & 15);
            }
            switch (flags & 0xf0) {
            case 0x10: dst = 0; break;
            case 0x20: dst = 1; break;
            case 0x30: dst = 0x300; break;
            case 0x40: dst = 0x301; break;
            case 0x50: dst = 0x302; break;
            case 0x60: dst = 0x303; break;
            case 0x70: dst = 0x304; break;
            case 0x80: dst = 0x305; break;
            default:
                g_pEngine_import->methods->fatal(g_pEngine_import,
                    "CRender3DOpenGL::mfState: invalid dst blend state bits '%d'", flags & 0xf0);
            }
            glEnable(0xbe2);
            glBlendFunc(src, dst);
        } else glDisable(0xbe2);
    }
    if (changed & 0x100) {
        if (flags & 0x100) glDepthMask(1);
        else glDepthMask(0);
    }
    if (changed & 0x1000) {
        if (flags & 0x1000) glPolygonMode(0x408, 0x1b01);
        else glPolygonMode(0x408, 0x1b02);
    }
    if (changed & 0x10000) {
        if (flags & 0x10000) glDisable(0xb71);
        else glEnable(0xb71);
    }
    if (changed & 0x70000000) {
        if (flags & 0x70000000) {
            switch (flags & 0x70000000) {
            case 0x10000000: glEnable(0xbc0); glAlphaFunc(0x204, 0); break;
            case 0x20000000: glEnable(0xbc0); glAlphaFunc(0x201, 0.5f); break;
            case 0x40000000: glEnable(0xbc0); glAlphaFunc(0x206, 0.5f); break;
            }
        } else glDisable(0xbc0);
    }
    packed_render_state = flags;
}

void OGLRenderer::SetCullModeCached(int mode) {
    if (mode == g_nGl_cull_face_mode) return;
    if (mode == 2) glDisable(0xb44);
    else {
        glEnable(0xb44);
        if ((mode == 1 && !(g_OGLViewState.flags & 2)) ||
            (mode != 1 && (g_OGLViewState.flags & 2)))
            glCullFace(0x405);
        else glCullFace(0x404);
    }
    g_nGl_cull_face_mode = mode;
}

static inline void SetDefaultTextureParameters(OGLRenderer* renderer, int unit) {
    renderer->SetTextureFilterByName(g_cvar_gl_TextureFilter.string_value);
    glTexParameterf(0xde1, 0x2801, (float)renderer->filter_enums[0]);
    glTexParameterf(0xde1, 0x2800, (float)renderer->filter_enums[1]);
    glTexParameterf(0xde1, 0x2802, 0x2901);
    glTexParameterf(0xde1, 0x2803, 0x2901);
    renderer->SetTextureEnvironmentModeCached(1, unit);
}

void OGLRenderer::InitializeOpenGLRenderState() {
    glClearColor(1, 0, 0.5f, 0.5f);
    glClearDepth(1);
    glCullFace(0x404);
    glColor4f(1, 1, 1, 1);
    if (feature_flags & 1) {
        SelectGlobalTextureUnitCached(1);
        SetDefaultTextureParameters(this, 1);
        glDisable(0xde1);
        SelectGlobalTextureUnitCached(0);
    }
    glEnable(0xde1);
    SetDefaultTextureParameters(this, 0);
    glShadeModel(0x1d01);
    glDepthFunc(0x203);
    glFogf(0xb65, 0x2601);
    glFogf(0xb63, 0);
    glFogf(0xb64, 255);
    glEnableClientState(0x8074);
    packed_render_state = 0x10100;
    for (int i = 0; i < 8; ++i) texture_environment[i] = 1;
    glPolygonMode(0x408, 0x1b02);
    glDepthMask(1);
    glDisable(0xb71);
    SetCullModeCached(2);
    glDisable(0xbe2);
    glEnable(0xc11);
    if (feature_flags & 2) {
        glActiveTextureARB(0x84c1);
        glEnable(0x8513);
        glBindTexture(0x8513, 128);
        GenerateNormalizationCubeMap(32);
        glDisable(0x8513);
        glActiveTextureARB(0x84c0);
    }
}

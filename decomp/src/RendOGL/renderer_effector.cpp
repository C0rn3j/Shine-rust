#include "ogl_texture.h"
#include "ogl_effector.h"
#include "ogl_fan.h"
#include "ogl_proc.h"

extern "C" {
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
uint __cdecl strlen(const char*);
char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(strlen, strcpy)
int g_nQueued_3d_fan_count, g_nQueued_2d_fan_count;
uint g_render_key_queue_count;
OGLSystemFlare* g_pActive_sun_flare;
extern int *g_pScreen_cursor_x, *g_pScreen_cursor_y;
extern float g_flRender_frame_delta;
extern int DAT_2012ec88, DAT_2049ec24;
extern uchar DAT_2049dc0c[], DAT_2049dc78[], DAT_2049dc90[];
extern uchar DAT_2049dc9c[], DAT_2049dd1c[], DAT_2049dd9c[], DAT_2049de1c[];
extern uchar DAT_2049de9c[], DAT_2049deac[], DAT_2049deb0[], DAT_2049deb4[];
extern uchar g_aEffector_orient_bases[];
extern int g_nEffector_orient_count;
uint __cdecl FindAndLoadModelByName(char*, int);
OGLTextureProcedure* __cdecl FindOrCreateNamedTextureProcedure(char*, OGLTextureProcedureType);
}

void OGLRendererBase::ClearQueuedPolygonCounts() {
    g_nQueued_3d_fan_count = 0;
    g_nQueued_2d_fan_count = 0;
}

void OGLRendererBase::QueueIndexedEffectorTriangleFan(int index, int count,
                                                      OGLFanInputVertex3D* vertices) {
    if (g_nQueued_3d_fan_count >= 2048) return;
    OGLQueuedFan3D& fan = OGLQueuedFan3D::queue[g_nQueued_3d_fan_count];
    fan.effector = g_effectorRegistry[index];
    fan.vertex_count = (short)count;
    OGLFanStoredVertex3D* out = fan.vertices;
    for (int i = 0; i < count; ++i, ++out) {
        out->x = vertices[i].x;
        out->y = vertices[i].y;
        out->z = vertices[i].z;
        out->u = vertices[i].u;
        out->v = vertices[i].v;
        out->rgba = vertices[i].rgba;
    }
    uchar* indices = fan.indices;
    for (int j = 0; j < count - 2; ++j, indices += 3) {
        indices[0] = 0;
        indices[1] = (uchar)(j + 1);
        indices[2] = (uchar)(j + 2);
    }
    fan.index_count = (short)((count - 2) * 3);
    ++g_nQueued_3d_fan_count;
}

uint OGLRendererBase::LoadModelByNameWithInvertedFlag(char* name, int flags) {
    try {
        int inverted = (uchar)~flags;
        return FindAndLoadModelByName(name, inverted & 1);
    } OGL_CATCH("CRender3D::mfLoadModel")
}

int OGLRendererBase::LoadWildcardTextureSequenceVirtual(int max_frames, uint flags,
                                                       OGLTextureInfo** head, char* pattern) {
    return g_Effector_manager.LoadWildcardTextureSequence(max_frames, flags, head, pattern);
}

OGLEffector* OGLRendererBase::FindOrCreateEffectorVirtual(char* name, int lightmap, int type,
                                                          uint flags) {
    return g_Effector_manager.EffectorFindOrCreate(name, lightmap, type, flags);
}

OGLEffector* OGLRendererBase::CloneEffectorVirtual(OGLEffector* source) {
    return g_Effector_manager.CloneEffectorPreservingRegistryIndex(source);
}

void OGLRendererBase::UnregisterAndDeleteEffectorVirtual(OGLEffector* effect) {
    UnregisterAndDeleteEffector(effect);
}

void OGLRendererBase::ResetAndFlushEffectorRenderQueue() {
    g_render_key_queue_count = 0;
    ClearQueuedPolygonCounts();
}

void OGLRendererBase::ResolveMaterialAndDispatchDraw8c(char* name, int x, int y, int w, int h,
                                                       float* rgba) {
    OGLEffector* effect = FindOrCreateEffectorVirtual(name, -1, 6, 0);
    QueueEffectQuad(effect, x, y, w, h, rgba);
}

void OGLRendererBase::DrawEffectorQuadByRegistryIndex(int index, int x, int y, int w, int h,
                                                      float* rgba) {
    OGLEffector* effect = g_effectorRegistry[index];
    if (effect)
        QueueEffectQuad(effect, x, y, w, h, rgba);
    else
        QueueEffectQuad(g_pMissing_effector, x, y, w, h, rgba);
}

void OGLRendererBase::QueuePartialEffectorQuadByIndex(int index, OGLRectXYWH* screen,
                                                      OGLRectXYWH* source, float* rgba) {
    QueuePartialEffectQuad(g_effectorRegistry[index], screen, source, rgba, 0, 0);
}

void OGLRendererBase::ResolveMaterialAndDispatchDraw98(char* name, OGLRectXYWH* screen,
                                                       OGLRectXYWH* source, float* rgba) {
    OGLEffector* effect = FindOrCreateEffectorVirtual(name, -1, 6, 0);
    QueuePartialEffectQuad(effect, screen, source, rgba, 0, 0);
}

void OGLRendererBase::DrawEchoReplyOverlay(int ping) {
    char text[32];
    if (ping < 0) ping = 0;
    SelectRendererFontIndex(12);
    sprintf(text, "echo reply: %lu  ", ping);
    *g_pScreen_cursor_y = video_height - 8;
    *g_pScreen_cursor_x = video_width - strlen(text) * 8;
    DrawFormattedFontText((int)text, 3, -1, 1);
}

char* OGLRendererBase::GetStringSlotByIndex400(int category) {
    return (char*)g_Effector_manager.names[category];
}

int OGLRendererBase::ParseNamedEffectorScriptFromRegistry(char* name, int category) {
    for (int i = 0; i < 256; ++i) {
        if (g_Effector_manager.names[category][i] &&
            !_stricmp(name, g_Effector_manager.names[category][i])) {
            char*& script = g_Effector_manager.scripts[category][i];
            char* backup = new char[strlen(script) + 1];
            strcpy(backup, script);
            int result = g_Effector_manager.ParseEffectorScriptNameList(script);
            strcpy(script, backup);
            delete[] backup;
            return result;
        }
    }
    return 0;
}

void* OGLRendererBase::GetRendererSkyParameterPtr(int id) {
    switch (id) {
    case 1: return DAT_2049dc90;
    case 2: return DAT_2049deac;
    case 3: return DAT_2049deb0;
    case 4: return DAT_2049de9c;
    case 5: return DAT_2049deb4;
    case 6: return DAT_2049dc78;
    case 7: return DAT_2049dc0c;
    case 8: return DAT_2049dc9c;
    case 9: return DAT_2049dd1c;
    case 10: return DAT_2049dd9c;
    case 11: return DAT_2049de1c;
    case 12: return &OGLProcedureRegistry::procedures;
    case 13: return g_aEffector_orient_bases;
    case 14: return &g_nEffector_orient_count;
    case 15: return &g_pEffector_2049ec1c;
    default: return 0;
    }
}

void OGLRendererBase::FinalizeEffectorRenderLayersVirtual(OGLEffector* effect) {
    g_Effector_manager.FinalizeEffectorRenderLayers(effect);
}

void* OGLRendererBase::GetGlobalPtrAt2049cbe8() { return &OGLSystemFlare::list; }
OGLSystemFlare** OGLRendererBase::GetActiveSunFlareSlotPtr() { return &g_pActive_sun_flare; }

void OGLRendererBase::AdvanceAndBindAnimatedTextureLayer(OGLTextureLayer* layer, int pass, int unit) {
    OGLEffectorTextureSequence* seq = layer->animation;
    if (seq && seq->frame_time != 0.0f) {
        int frame = (int)(g_flRender_frame_delta / seq->frame_time) % seq->frame_count;
        OGLTextureInfo* texture = seq->first_texture;
        for (; frame; --frame) {
            texture = texture->next_frame;
            if (!texture) break;
        }
        if (texture) layer->current_texture = texture;
    }
    layer->BindTextureLayerAndApplyTexgen(pass, unit);
}

OGLTextureProcedure* OGLRendererBase::FindOrCreateNamedTextureProcedureVirtual(char* name, int type) {
    return FindOrCreateNamedTextureProcedure(name, (OGLTextureProcedureType)type);
}

int OGLRendererBase::GetGlobalValue2012ec88() { return DAT_2012ec88; }
int OGLRendererBase::GetGlobalValue2049ec24() { return DAT_2049ec24; }

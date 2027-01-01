#ifndef SHINE_DECOMP_OGL_TEXTURE_H
#define SHINE_DECOMP_OGL_TEXTURE_H

#include "ogl_renderer.h"
#include "ogl_array.h"

struct OGLTextureInfo {
    int state, registry_index;
    char short_name[48], path_part[16];
    uint flags, flags2;
    char normalized_name[64];
    int width, height, source_width, source_height;
    float average_rgb[3];
    int payload_format, variant_key;
    uint texture_handle;
    int cache_index;
    uint compressed_payload_size;
    OGLTextureInfo* next_frame;
    void *batch_list_head, *batch_list_tail;
    uint* palette_rgba;
    uchar* indexed_pixels;
    int has_palette_alpha;
    uchar *mipmap_palette, *palette_lookup, *alpha_bytes;
    OGLTextureInfo() : cache_index(-1) {}
};
typedef char CheckTextureSize[sizeof(OGLTextureInfo) == 0xe4 ? 1 : -1];

struct OGLMapName : OGLByteArray {
    OGLMapName();
    ~OGLMapName() { ClearByteArrayAndReserve(0); }
    OGLMapName& operator=(const OGLMapName&);
    OGLMapName& operator=(const char*);
};

struct OGLEffectorTextureSequence {
    OGLTextureInfo* first_texture;
    OGLMapName map_name;
    int random_start, frame_count, loop_enabled;
    float frame_time;
    OGLEffectorTextureSequence& operator=(const OGLEffectorTextureSequence&);
};
typedef char CheckSequenceSize[sizeof(OGLEffectorTextureSequence) == 32 ? 1 : -1];

struct OGLTextureLayerArray : OGLTArray<OGLTextureLayer*> {
    void AppendNewTextureLayers(int);
};

struct OGLEffectorLayer {
    OGLTextureLayerArray texture_layers;
    struct OGLEffectorWaveform* rgb_gen_wave;
    int rgb_gen_mode;
    OGLEffectorWaveform* alpha_gen_wave;
    int alpha_gen_mode;
    uint fixed_rgba;
    void* decay_params;
    uint state_flags, alt_state_flags, color_mask_or_param, fog_attenuation_mode;
    int is_temp_copy;
};
typedef char CheckLayerSize[sizeof(OGLEffectorLayer) == 56 ? 1 : -1];
struct OGLTextureLayer {
    OGLTextureInfo* current_texture;
    OGLTextureProcedure* procedure;
    OGLEffectorTextureSequence* animation;
    uchar texgen[4];
    OGLTArray<struct OGLTexCoordModifier*> modifiers;
    uint map_type;
    OGLTextureLayer();
    ~OGLTextureLayer();
    void* DeleteTextureLayer(uchar);
    void CopyTextureLayerDeep(OGLTextureLayer*);
    void UpdateTextureLayerAnimatedFrame(struct OGLSceneRenderEntry*, int);
    int DisableTextureLayerTexgen(int unit);
    int BindTextureLayerAndApplyTexgen(int pass, int unit);
    int OpenGLBindTextureForLayer(OGLEffectorLayer* layer, int update);
};
typedef char CheckTextureLayerSize[sizeof(OGLTextureLayer) == 32 ? 1 : -1];

struct OGLEffectorHardwarePassEntry : OGLEffectorLayer {
    struct OGLPixelShaderInterface* pixel_shader;
    OGLEffectorHardwarePassEntry& operator=(const OGLEffectorHardwarePassEntry&);
};
struct OGLHardwarePass {
    OGLTArray<OGLEffectorHardwarePassEntry> entries;
    struct OGLVertexProgramInterface* hardware_program;
    __forceinline OGLHardwarePass() : hardware_program(0) {}
    ~OGLHardwarePass();
};
typedef char CheckPassEntry[sizeof(OGLEffectorHardwarePassEntry) == 60 ? 1 : -1];
typedef char CheckPassSize[sizeof(OGLHardwarePass) == 16 ? 1 : -1];

static inline uchar* AllocateTextureBytes(uint count) {
    if (!count) return 0;
    return (uchar*)g_ppMemory_allocator->allocate(count, "malloc");
}

extern "C" {
extern OGLTextureInfo* g_ppTexture_registry_items[4096];
extern int g_nTexture_registry_count;
extern OGLRenderer* g_pActive_renderer;
extern CLightOGL* g_pLightmap_manager;
extern uint g_texture_upload_pixel_format;
extern int g_nMax_texture_size;
extern int* g_pCpu_info;
extern struct OGLBspModel* g_pBsp_world;
OGLTextureInfo* __cdecl CreateOrUpdateTextureFromPixels(char*, int, uint, uint, uchar*, int,
                                                       uint, OGLTextureInfo*, uint);
OGLTextureInfo* __cdecl LoadTextureFromArchiveOrImage(char*, uint, int, uint, int, uint);
OGLTextureInfo* __cdecl LoadIndexedTextureFromArchive(char*, uint, int, uint, int);
void __cdecl UpdateRgbaTextureWithMipmaps(uchar*, int, int);
void __cdecl ResizeFourChannelImageWithIPL(void*, int, int, void*, int, int);
void __cdecl ResampleTextureRgba(uint*, int, int, uint*, int, int);
void __cdecl UploadIndexedTextureWithMipmaps(uint, OGLTextureInfo*, uchar*, int);
void __cdecl UploadGeneratedRgbaTextureWithMipmaps(uchar*, int, int, int, int, float, int, int);
void __cdecl SelectGlobalTextureUnitCached(int);
void __cdecl BindGlobalTexture2DCached(uint);
void __cdecl SetSecondTextureUnitEnabled(int);
int __cdecl RoundUpPowerOfTwoPositive(int);
}

#endif

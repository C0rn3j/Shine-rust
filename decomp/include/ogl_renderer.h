#ifndef SHINE_DECOMP_OGL_RENDERER_H
#define SHINE_DECOMP_OGL_RENDERER_H

#include "ogl_runtime.h"

struct OGLEffector;
struct OGLTextureInfo;
struct OGLTextureProcedure;
struct OGLTextureLayer;
struct OGLSystemFlare;
struct OGLRenderElementBase;
struct OGLFanInputVertex3D;
struct OGLWorldFogConfig;
struct OGLRenderFrameInput;
struct OGLRectXYWH { int x, y, width, height; };

struct OGLStartupFont {
    int slot_index;
    char material_name[64];
    OGLEffector* material;
    float texel_scale_x, texel_scale_y;
    int line_height, glyph_spacing, metric_count, space_advance;
    struct Metric { short x, y, width, height; } metrics[255];
};
typedef char CheckFontSize[sizeof(OGLStartupFont) == 0x858 ? 1 : -1];

struct OGLByteStorage {
    uchar* data;
    int count, capacity;
    OGLByteStorage() : data(0), count(0), capacity(0) {}
    OGLByteStorage(int size) {
        data = 0;
        count = size;
        capacity = size;
        data = (uchar*)g_ppMemory_allocator->reallocate(data, size, "TArray");
    }
    void ClearTArrayAndReserveByStride(int, int);
    ~OGLByteStorage();
};

struct OGLByteArray : OGLByteStorage {
    OGLByteArray() {}
    OGLByteArray(int size);
    uchar& operator()(int i);
    const uchar& operator()(int i) const;
    ~OGLByteArray();
    void ClearByteArrayAndReserve(int);
    void RemoveByteArrayRange(int, int);
};

struct OGLRendererBase {
#define OGL_BASE(ret, name, args) virtual ret name args;
#define OGL_GL(ret, name, args) virtual ret name args = 0;
#define OGL_DESTRUCTOR virtual ~OGLRendererBase();
#include "ogl_renderer_slots.inc"
#undef OGL_BASE
#undef OGL_GL
#undef OGL_DESTRUCTOR
    int video_width, video_height, unknown_0c;
    int color_bits, stencil_bits, alpha_bits, fullscreen;
    struct ManagedArray : OGLByteArray {
        ~ManagedArray() { ClearByteArrayAndReserve(0); }
    } byte_array;
    uchar unknown_2c[4], texture_environment[2], unknown_32[6];
    OGLStartupFont fonts[8];
    uint unknown_42f8;
    int selected_font_index;
    uint feature_flags;
    int buffers_cleared, unknown_4308, sentinel_430c, unknown_4310, sentinel_4314, unknown_4318;
    float depth_near, depth_far;
    int unknown_4324, unknown_4328;
    uchar fog_and_view[0x28];
    struct _iobuf* opengl_log_file;
    uchar batch_counters[0x20];
    OGLTextureInfo *missing_texture, *white_texture, *spot_texture, *unknown_4384, *fog_texture;
    int overbright_bits;
    float identity_light;
    int identity_light_byte, windows_gl_initialized;
};
typedef char CheckRendererBaseSize[sizeof(OGLRendererBase) == 0x439c ? 1 : -1];

struct OGLRenderer : OGLRendererBase {
#define OGL_BASE(ret, name, args)
#define OGL_GL(ret, name, args) virtual ret name args;
#define OGL_DESTRUCTOR virtual ~OGLRenderer();
#include "ogl_renderer_slots.inc"
#undef OGL_BASE
#undef OGL_GL
#undef OGL_DESTRUCTOR
    uchar windows_display[0x1c];
    char driver_path[80];
    void* gl_library;
    void* gdi_library;
    uchar context[0x68];
    int libraries_loaded;
    uchar context_tail[0x10];
    uchar gamma_table[256], identity_table[256];
    unsigned short saved_device_ramp[3][256];
    int filter_enums[2];
    uint bound_texture[2];
    int active_texture_unit;
    uchar tail[0x20];
    uchar texgen_mode[2], unknown_4cc2[2];

    OGLRenderer(uint arg1, uint arg2);
    int UnloadOpenGLLibrariesAndClearFunctions();
    int LoadOpenGLDriverLibraries();
    void OpenGLRegisterConfigurationVariables();
    void VisitRendererConfigurationWithLocalCallbacks();
    void VisitRendererConfigurationWithEngineCallbacks();
    void OpenGLApplyPackedRenderState(uint flags);
    void BindTexture2DCached(uint handle);
    void SelectOpenGLTextureUnitCached(int unit);
    void SetTextureEnvironmentModeCached(uchar mode, int unit);
    void SetTextureFilterByName(char* name);
    void InitializeDefaultAndFogTextures();
    bool OpenGLHasExtensionSubstring(const char* name);
    void OpenGLResolveFunctionPointer(void** slot, const char* name, const char* group,
                                      uchar* available, int reload);
    void OpenGLResolveCoreAndExtensionFunctions(int reload);
};
typedef char CheckRendererSize[sizeof(OGLRenderer) == 0x4cc4 ? 1 : -1];

struct CLightOGL {
    OGLTextureInfo* FindOrCreateLightTextureImage(char*, int, int, uint);
    virtual void UploadBlock(uchar*);
    virtual void InitializePbuffer(int);
    virtual void DisableSecondTextureUnit();
    virtual int UpdateLightmapTextureStyles(OGLTextureInfo*);
};

struct OGLProceduralTrigTables {
    OGLProceduralTrigTables();
};

union OGLFloatBits {
    float value;
    uint bits;
};

#endif

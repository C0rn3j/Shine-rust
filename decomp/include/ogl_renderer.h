#ifndef SHINE_DECOMP_OGL_RENDERER_H
#define SHINE_DECOMP_OGL_RENDERER_H

#include "ogl_runtime.h"

struct OGLEffector;
struct OGLTextureInfo;
struct OGLTextureProcedure;
struct OGLTextureLayer;
struct OGLSystemFlare;
struct OGLRenderElementBase;
struct OGLFanInputVertex2D;
struct OGLFanInputVertex3D;
struct OGLWorldFogConfig {
    char* mode_name;
    float color[3], density_or_distance;
};
struct OGLRenderFrameInput;
struct OGLViewState;
struct OGLDynamicLight;
struct OGLParticleSprayData;
struct OGLBspTraversalNode;
struct OGLBspLeaf;
// Border and glyph draws reserve 20 bytes per rectangle. Only the first
// four words are initialized by these callers.
struct OGLRectXYWH { int x, y, width, height, unknown_10; };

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
    OGLByteStorage(int size, int stride);
    void ReallocateTArrayByStride(int);
    int AppendUninitializedArrayByStride(int, int);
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
    int LoadRendererFontsAndGlyphMetrics();
    void QueueTriangleFanFromVertices(int, int, OGLFanInputVertex2D*);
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
    uchar unknown_2c[4], texture_environment[8];
    OGLStartupFont fonts[8];
    uint unknown_42f8;
    int selected_font_index;
    uint feature_flags;
    int buffers_cleared, unknown_4308, sentinel_430c;
    OGLBspLeaf* view_leaf;
    int sentinel_4314;
    OGLBspLeaf* sky_leaf;
    float depth_near, depth_far;
    int unknown_4324, unknown_4328;
    int fog_mode;
    float fog_color[3], unknown_433c, fog_density_or_distance;
    int view_pass_index, draw_special_entities, portal_view_count, current_portal_view;
    struct _iobuf* opengl_log_file;
    struct BatchCounters {
        int batches, vertices, layer_indices, indices, elements;
        float overdraw;
        int unfinished_fences, fences;
    } batch_counters;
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
    struct WindowsDisplay {
        int fullscreen, driver_kind;
        int allow_generic_renderer;
        int desktop_bits, desktop_width, desktop_height;
        int unknown_18;
    } windows_display;
    char driver_path[80];
    void* gl_library;
    void* gdi_library;
    struct GLStrings {
        const char* renderer;
        const char* vendor;
        const char* version;
        const char* extensions;
    } gl_strings;
    char window_title[80];
    void* window_instance;
    void* window_proc;
    int libraries_loaded;
    int unknown_447c;
    void* device_context;
    void* rendering_context;
    void* window_handle;
    uchar gamma_table[256], identity_table[256];
    unsigned short saved_device_ramp[3][256];
    int filter_enums[2];
    uint bound_texture[2];
    int active_texture_unit;
    int unknown_4ca0;
    int gl_max_texture_units;
    int unknown_4ca8;
    int compressed_texture_format_count;
    uint* compressed_texture_formats;
    int unknown_4cb4;
    uint enabled_light_mask;
    uint packed_render_state;
    uchar texgen_mode[2], unknown_4cc2[2];

    OGLRenderer(uint arg1, uint arg2);
    int UnloadOpenGLLibrariesAndClearFunctions();
    int LoadOpenGLDriverLibraries();
    int MakeWindowsRendererContextCurrent();
    void OpenGLRegisterConfigurationVariables();
    void VisitRendererConfigurationWithLocalCallbacks();
    void VisitRendererConfigurationWithEngineCallbacks();
    void OpenGLApplyPackedRenderState(uint flags);
    void InitializeOpenGLRenderState();
    void SetCullModeCached(int mode);
    void DrawStencilShadowFullscreenOverlay();
    void ConfigureAndEnableGlLight(int, float*, float*, float*, float, float, float);
    void SetOrthographic2DViewport(int width, int height);
    void ApplyRendererFogState();
    void DrawFrameViewportBorderRegions();
    void ResetSceneRenderQueues();
    void BeginSceneAndResetRenderQueues();
    void AccumulateOverdrawAndFinishScene();
    void DrawDynamicLightDebugMarker(OGLDynamicLight*);
    void RenderSecondaryViewWithSavedState();
    void RenderViewAndCollectVisibleScene(OGLViewState*);
    void SetPerspectiveProjectionAndViewport();
    void OccludeBspWorld();
    void UpdateBspPotentialVisibility();
    void RenderGlobalSunFlareElements(OGLSystemFlare*);
    void DrawViewEnvironmentalOverlay();
    void SubmitBspLeafSurfacesWithLightMask(OGLBspTraversalNode*, uint);
    void TraverseVisibleBspWithDynamicLights(OGLBspTraversalNode*, uint, uint);
    void TraverseVisibleBspWithoutDynamicLights(OGLBspTraversalNode*, uint);
    void TraverseVisibleBspAlternatePass(OGLBspTraversalNode*, uint);
    void OccludeAndQueueSceneObjects();
    void RenderQueuedBillboardsAndBeamQuads();
    void ResetWorldTransformAndViewState();
    void BuildViewFrustumSidePlanes();
    void CollectVisibleWorldAndSceneItems();
    void RenderSortedSurfaceRange(int first, int end);
    const char* GetOpenGLErrorString(uint error);
    void BindTexture2DCached(uint handle);
    void SelectOpenGLTextureUnitCached(int unit);
    void SetTextureEnvironmentModeCached(uchar mode, int unit);
    void SetTextureFilterByName(char* name);
    void InitializeDefaultAndFogTextures();
    bool OpenGLHasExtensionSubstring(const char* name);
    void OpenGLResolveFunctionPointer(void** slot, const char* name, const char* group,
                                      uchar* available, int reload);
    void OpenGLResolveCoreAndExtensionFunctions(int reload);
    int InitializeWindowsOpenGLContext();
    int OpenGLDetectExtensionsAndHardwareEffectorModes();
    void LogWindowsPixelFormat(void* dc, int format);
    void DrawMeshUntexturedWhite(void* mesh);
    void DrawMeshNormalLines(void* mesh);
    void DrawEffectorStripsDualTexture(struct OGLEffectorLayer* layer);
    void DrawEffectorTrianglesDualTexture(OGLEffectorLayer* layer);
    void DrawEffectorFogPass();
    void OpenGLRenderBumpMappedSurface(OGLEffectorLayer* layer);
    void CaptureAndValidateDeviceGammaRamp();
    void SetDeviceGammaRampFromByteTables(uchar* red, uchar* green, uchar* blue);
    void UpdateRendererGammaTables();
    int SetConfiguredVideoModeWithFallback();
    int SetWindowsDisplayModeAndCreateWindow(int fullscreen, int width, int height);
    int CreateWindowsRendererWindowAndContext(int client_width, int client_height, int fullscreen);
    void DestroyWindowsRendererWindowAndContext();
    void ReloadTextureRegistryAfterContextReset();
};
typedef char CheckRendererSize[sizeof(OGLRenderer) == 0x4cc4 ? 1 : -1];

struct CLightOGL {
    void QueueLightmapIfStylesChanged(struct OGLBspSurfaceLightmap*);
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

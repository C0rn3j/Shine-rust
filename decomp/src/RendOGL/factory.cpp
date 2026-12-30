#include "ogl_renderer.h"
#include "ogl_tagged_new.h"
#include "ogl_array.h"
#include "ogl_cvars.h"
#include "ogl_trace.h"

struct OGLModelBase;
struct OGLEffector;
struct OGLTextureInfo;
extern OGLTArray<OGLModelBase*> g_modelRegistry;
extern OGLTArray<OGLEffector*> g_effectorRegistry;

typedef short (__cdecl *SwapShort)(short);
typedef int (__cdecl *SwapLong)(int);
typedef float (__cdecl *SwapFloat)(float);
typedef void (__cdecl *SetCvarString)(const char*, const char*);
typedef void (__cdecl *SetLightStyle)(int, const char*);
typedef void (__cdecl *CopyLightStyle)(int, int);

struct OGLFactoryInterface {
    OGLAllocator* allocator;
    float* raw_time;
    OGLRuntimeEngine* engine;
    OGLFileSystem* filesystem;
    char *textures, *alt_textures, *system, *models, *common_effectors, *hardware_effectors;
    char *terrain, *selection;
    SwapShort big_short, little_short;
    SwapLong big_long, little_long;
    SwapFloat big_float, little_float;
    int *cursor_x, *cursor_y, *reload;
    uint unused_54;
    double seconds_per_cycle;
    int special_mode;
    void* materials;
    int* material_count;
    OGLFindMaterial find_material;
    SetLightStyle set_lightstyle;
    CopyLightStyle copy_lightstyle;
    OGLLoadSound load_sound;
    OGLCvarCallback register_cvar, unregister_cvar;
    void* find_cvar;
    SetCvarString set_cvar;
    OGLEngineTrace trace;
    void *sweep_trace, *set_box_hull;
    int* debug_key;
    void **window_handle, **instance, **window_proc;
    int lightmap_build_mode;
    int (__cdecl *load_model)(char*);
    OGLModelBase*** model_items;
    int* model_count;
    OGLTextureInfo** texture_items;
    int* cpu_info;
    OGLEffector*** effector_items;
    int* effector_count;
};
typedef char CheckFactorySize[sizeof(OGLFactoryInterface) == 0xc8 ? 1 : -1];

extern "C" {
double __cdecl sqrt(double);
void* __cdecl memset(void*, int, uint);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
#pragma intrinsic(sqrt, memset, strcpy, strcat)
__declspec(dllimport) uint __stdcall timeGetTime();
__declspec(dllimport) void __cdecl srand(uint);
int __cdecl ResourceFileFallbackOpenStub(const char*, int);
int __cdecl LoadModelAndGetRegistryIndex(char*);

OGLAllocator* g_ppMemory_allocator;
OGLRuntimeEngine* g_pEngine_import;
float* g_pEngine_raw_time_sec;
OGLFileSystem* g_pEngine_filesystem;
char *g_szTextures_resource_path, *g_szAlt_textures_resource_path, *g_szSystem_resource_path;
char *g_szModels_resource_path, *g_szCommon_effectors_path[2];
char *g_szTerrain_resource_path, *g_nRenderer_selection;
SwapShort g_pfnBig_short, g_pfnLittle_short;
SwapLong g_pfnBig_long, g_pfnLittle_long;
SwapFloat g_pfnBig_float, g_pfnLittle_float;
int *g_pScreen_cursor_x, *g_pScreen_cursor_y, *g_pEngine_material_count;
void* g_pEngine_materials;
OGLFindMaterial g_pfnEngine_find_or_create_material;
OGLEngineTrace g_pfnEngine_trace;
void *g_pfnWorld_sweep_trace, *g_pfnWorld_set_box_hull_bounds;
int* g_pResource_reload_flag;
double g_dblSeconds_per_cpu_cycle;
SetLightStyle g_pfnSet_lightstyle;
CopyLightStyle g_pfnEngine_copy_lightstyle;
OGLCvarCallback g_pfnRegister_cvar, g_pfnUnregister_cvar;
void* g_pfnCvar_find;
SetCvarString g_pfnSet_cvar_string;
int g_nSpecial_non_gl_mode;
OGLLoadSound g_pfnEngine_register_and_load_sound;
int* g_pDebug_key_pressed;
void **g_pWindow_handle_out, **g_hInstance_ptr, **g_pWindow_proc_ptr;
int* g_pCpu_info;
int g_nLightmap_build_mode;
int g_bFast_sqrt_table_initialized;
uint g_sqrtMantissa[65536];
OGLProceduralTrigTables* g_trigTables;
OGLRenderer* g_pRenderer;
extern int DAT_200a4350;
CLightOGL* g_pLightmap_manager;
OGLTextureInfo* g_ppTexture_registry_items[4096];
int g_nTexture_registry_count;
int g_nScript_color_bgr_swap;

void __cdecl OpenDefaultShineResourceFallback(const char* base) {
    char path[128];
    strcpy(path, base);
    strcat(path, "/Shine.spk");
    ResourceFileFallbackOpenStub(path, 1);
}
}

extern "C" OGLRenderer* __cdecl PackageRenderConstructor(uint first, uint second,
                                                       OGLFactoryInterface* api) {
    g_ppMemory_allocator = api->allocator;
    g_pEngine_raw_time_sec = api->raw_time;
    g_pEngine_import = api->engine;
    g_pEngine_filesystem = api->filesystem;
    g_szTextures_resource_path = api->textures;
    g_szAlt_textures_resource_path = api->alt_textures;
    g_szSystem_resource_path = api->system;
    g_szModels_resource_path = api->models;
    g_szCommon_effectors_path[0] = api->common_effectors;
    g_szCommon_effectors_path[1] = api->hardware_effectors;
    g_szTerrain_resource_path = api->terrain;
    g_nRenderer_selection = api->selection;
    g_pfnBig_short = api->big_short;
    g_pfnLittle_short = api->little_short;
    g_pfnBig_long = api->big_long;
    g_pfnLittle_long = api->little_long;
    g_pfnBig_float = api->big_float;
    g_pfnLittle_float = api->little_float;
    g_pScreen_cursor_x = api->cursor_x;
    g_pScreen_cursor_y = api->cursor_y;
    g_pEngine_material_count = api->material_count;
    g_pEngine_materials = api->materials;
    g_pfnEngine_find_or_create_material = api->find_material;
    g_pfnEngine_trace = api->trace;
    g_pfnWorld_sweep_trace = api->sweep_trace;
    g_pfnWorld_set_box_hull_bounds = api->set_box_hull;
    g_pResource_reload_flag = api->reload;
    g_dblSeconds_per_cpu_cycle = api->seconds_per_cycle;
    g_pfnSet_lightstyle = api->set_lightstyle;
    g_pfnEngine_copy_lightstyle = api->copy_lightstyle;
    g_pfnRegister_cvar = api->register_cvar;
    g_pfnUnregister_cvar = api->unregister_cvar;
    g_pfnSet_cvar_string = api->set_cvar;
    g_pfnCvar_find = api->find_cvar;
    g_nSpecial_non_gl_mode = api->special_mode;
    g_pfnEngine_register_and_load_sound = api->load_sound;
    g_pDebug_key_pressed = api->debug_key;
    g_pWindow_handle_out = api->window_handle;
    g_hInstance_ptr = api->instance;
    g_pWindow_proc_ptr = api->window_proc;
    g_pCpu_info = api->cpu_info;
    g_nLightmap_build_mode = api->lightmap_build_mode;
    if (!g_bFast_sqrt_table_initialized) {
        for (uint i = 0; i <= 0x7fff; i++) {
            OGLFloatBits f;
            f.bits = (i | 0x3f8000) << 8;
            f.value = (float)sqrt(f.value);
            g_sqrtMantissa[i + 0x8000] = f.bits & 0x7fffff;
            f.bits = (i | 0x400000) << 8;
            f.value = (float)sqrt(f.value);
            g_sqrtMantissa[i] = f.bits & 0x7fffff;
        }
        g_bFast_sqrt_table_initialized = 1;
    }
    OGLProceduralTrigTables* tables = new OGLProceduralTrigTables;
    g_trigTables = tables;
    OpenDefaultShineResourceFallback("../Data");
    OGLRenderer* renderer = new ("new CRender3DOpenGL") OGLRenderer(first, second);
    g_pRenderer = renderer;
    DAT_200a4350 = 4;
    CLightOGL* light = new CLightOGL;
    g_pLightmap_manager = light;
    g_ppTexture_registry_items[0] = 0;
    g_nTexture_registry_count = 0;
    api->load_model = LoadModelAndGetRegistryIndex;
    api->model_items = &g_modelRegistry.data;
    api->model_count = &g_modelRegistry.count;
    api->texture_items = g_ppTexture_registry_items;
    api->effector_items = &g_effectorRegistry.data;
    api->effector_count = &g_effectorRegistry.count;
    g_nScript_color_bgr_swap = 0;
    srand(timeGetTime());
    return g_pRenderer;
}

#ifndef SHINE_DECOMP_OGL_PROC_H
#define SHINE_DECOMP_OGL_PROC_H

#include "ogl_array.h"

struct OGLTextureInfo;
struct OGLTextureLayer;
struct OGLTextureProcedure;

enum OGLTextureProcedureType {
    TEXPROC_END = 0,
    TEXPROC_UNKNOWN = 1,
    TEXPROC_WATER_BASE = 2,
    TEXPROC_WATER = 3,
    TEXPROC_WATER_PHONG = 4,
    TEXPROC_SPARKS = 5,
    TEXPROC_GLASS = 6
};

static inline const char* ProcedureTypeLabel(OGLTextureProcedureType type) {
    const char* label;
    switch (type) {
    case TEXPROC_WATER_BASE: label = "WaterBase"; break;
    case TEXPROC_WATER: label = "Water"; break;
    case TEXPROC_SPARKS: label = "Sparks"; break;
    case TEXPROC_WATER_PHONG: label = "WaterPhong"; break;
    case TEXPROC_GLASS: label = "Glass"; break;
    default: label = "Unknown"; break;
    }
    return label;
}

extern "C" {
void __cdecl DispatchWaterSimulationKernel(void*, void*, uchar*, uchar*, int, int, int);
uint __cdecl NextProcedureRandomWord();
OGLTextureProcedure* __cdecl AllocTextureProcedureByType(OGLTextureProcedureType);
OGLTextureProcedure* __cdecl FindOrCreateNamedTextureProcedure(char*, OGLTextureProcedureType);
OGLTextureProcedure* __cdecl FindOrCreateTextureProcedureByTypeName(char*, char*);
extern OGLTArray<int>* DAT_2012ec88;
}

struct OGLProcedureRegistry {
    static OGLTArray<OGLTextureProcedure*> procedures;
};

struct OGLTextureProcedure {
    int registry_index;                 // +0x04
    OGLTextureProcedureType type;       // +0x08
    char name[64];                      // +0x0c
    uint flags;                         // +0x4c
    int direct_bind;                    // +0x50
    uchar warmup_target;                // +0x54
    uchar warmup_done;                  // +0x55
    uchar aPad_56[2];                   // +0x56
    float rate_a;                       // +0x58
    float rate_b;                       // +0x5c
    float accumulated_time;             // +0x60
    float last_time;                    // +0x64
    uchar width_shift;                  // +0x68
    uchar height_shift;                 // +0x69
    uchar aPad_6a[2];                   // +0x6a
    int width;                          // +0x6c
    int height;                         // +0x70
    int extent_x;                       // +0x74
    int extent_y;                       // +0x78
    OGLTextureInfo* texture;            // +0x7c
    uchar* pixel_data;                  // +0x80

    // Vtable slots (+0x00 .. +0x30)
    virtual void StepTextureProcedureOnSchedule(float delta_time);    // +0x00
    virtual void ParseSettings(const char* script_text);              // +0x04
    virtual void UnregisterSlot();                                    // +0x08
    virtual void FormatTextureProcedureLabel(char* out_buf);          // +0x0c
    virtual ~OGLTextureProcedure();                                   // +0x10
    virtual void Reset(uchar flags);                                  // +0x14
    virtual void Slot18(int, int);                                    // +0x18
    virtual void StepFixedTimestep(int force_step);                   // +0x1c
    virtual void Drag(uint buttons, float x, float y);                 // +0x20
    virtual void Click(uint buttons, float x, float y);                // +0x24
    virtual void UpdateTextureProcedureTime(double time, int changed); // +0x28
    virtual void InitTextureProcedureDimensions();                    // +0x2c
    virtual void UploadOrBind(int texture_unit);                      // +0x30

    OGLTextureProcedure();
    void UpdateAndApplyTextureProcedure(double, OGLTextureLayer*, int);
};

typedef char OGLTextureProcedure_size_check[(sizeof(OGLTextureProcedure) == 132) ? 1 : -1];

struct OGLAnimatedProcedure : OGLTextureProcedure {
    int width_mask, height_mask, frame_counter;
    uchar sequence_counter, sequence_base;
    uchar pad_92[2];

    OGLAnimatedProcedure();
    void InitProcedureSharedLookupTables();
    virtual ~OGLAnimatedProcedure();
    virtual void InitTextureProcedureDimensions();
    virtual void WritePixel(int x, int y, float value);
};
typedef char CheckAnimatedProcedure[sizeof(OGLAnimatedProcedure) == 0x94 ? 1 : -1];

struct OGLWaterDrop {
    int kind;
    uchar depth, x_half, y_half, pad_07;
    unsigned short phase, phase_step;
    uchar size_x, size_y, pad_0e[2];
};
typedef char CheckWaterDrop[sizeof(OGLWaterDrop) == 16 ? 1 : -1];

struct OGLWaterProcedure : OGLAnimatedProcedure {
    int drop_kind;                      // +0x0094
    uchar bDrop_speed;                  // +0x0098
    uchar bDrop_phase;                  // +0x0099
    uchar bDrop_size;                   // +0x009a
    uchar bDrop_size_x;                 // +0x009b
    uchar bDrop_size_y;                 // +0x009c
    uchar bDrop_depth;                  // +0x009d
    uchar bWave_amplitude;              // +0x009e
    uchar bPad_9f;                      // +0x009f
    int nDrop_count;                    // +0x00a0
    OGLWaterDrop drops[256];            // +0x00a4
    uchar* pSimulation_buffer;          // +0x10a4
    uchar aWave_lookup[1024];           // +0x10a8
    uchar aPad_14a8[4];                 // +0x14a8
    uchar aColor_lookup[1536];          // +0x14ac
    uchar bSimulation_frame;            // +0x1aac
    uchar aPad_1aad[3];                 // +0x1aad
    int nCached_wave_amplitude;         // +0x1ab0

    OGLWaterProcedure();
    virtual ~OGLWaterProcedure();
    virtual void UnregisterSlot();
    virtual void InitTextureProcedureDimensions();
    virtual void WritePixel(int x, int y, float value);
    virtual void ApplyWaterProcedureDropInput(uint, float, float);
    void AppendWaterDropAtPosition(int, int);
    void ApplyWaterDropsToSimulationBuffers();
    void HandleWaterDropInput(int, int, uint);
    int ParseWaterDropDefinition(char*, char*, OGLWaterDrop*);
    virtual void Drag(uint, float, float);
    virtual void Reset(uchar flags);
};

typedef char OGLWaterProcedure_size_check[(sizeof(OGLWaterProcedure) == 6836) ? 1 : -1];

struct OGLWaterWarpProcedure : OGLWaterProcedure {
    OGLWaterWarpProcedure();
    void WarpWaterSourceTexture();
    virtual ~OGLWaterWarpProcedure();
    virtual void InitTextureProcedureDimensions();
    virtual void ParseSettings(const char*);
    virtual void StepFixedTimestep(int);
};

struct OGLWaterPhongProcedure : OGLWaterProcedure {
    int warp_enabled;
    uchar bump_map_light, bump_map_angle, phong_range, phong_size;
    void WarpWaterPhongSourceTexture();
    OGLWaterPhongProcedure();
    virtual ~OGLWaterPhongProcedure();
    virtual void InitTextureProcedureDimensions();
    virtual void ParseSettings(const char*);
    virtual void StepFixedTimestep(int);
    virtual void UploadOrBind(int);
    void BuildWaterPhongLookupTable();
};
typedef char CheckWaterWarp[sizeof(OGLWaterWarpProcedure) == 0x1ab4 ? 1 : -1];
typedef char CheckWaterPhong[sizeof(OGLWaterPhongProcedure) == 0x1abc ? 1 : -1];

struct OGLSpark {
    uchar type, heat_or_flags, x, y, hor_speed, vert_speed, param_c, param_d;
};
typedef char CheckSpark[sizeof(OGLSpark) == 8 ? 1 : -1];

struct OGLSparksProcedure : OGLAnimatedProcedure {
    uchar heat;                         // +0x0094
    uchar aPad_95[3];                   // +0x0095
    int nFilter_variant;                // +0x0098
    int nSpark_kind;                    // +0x009c
    uchar aSpark_template_params[8];    // +0x00a0
    int nSpark_symmetry_count;          // +0x00a8
    int active_limit;                   // +0x00ac
    int active_count;                   // +0x00b0
    OGLTArray<OGLSpark> records;        // +0x00b4
    uint cached_heat;                   // +0x00c0
    uchar heat_lookup[1024];            // +0x00c4
    uchar aPad_4c4[4];                  // +0x04c4
    uchar bFirst_frame_flag;            // +0x04c8
    uchar start_x, start_y, pad_4cb;

    OGLSparksProcedure();
    virtual ~OGLSparksProcedure();
    virtual void ParseSettings(const char*);
    virtual void StepFixedTimestep(int);
    virtual void InitTextureProcedureDimensions();
    virtual void WritePixel(int x, int y, float value);
    void AppendSparkAtPosition(int, int);
    void AppendSparksAlongLine(int, int, int, int, int);
    void HandleSparkInput(int, int, uint);
    int ParseAndAppendSparkDefinition(char*, char*);
    void UpdateSparkRecordsAndPixels();
    void UpdateSparkType22PixelOverrides();
    virtual void Click(uint, float, float);
    virtual void Drag(uint, float, float);
    virtual void Reset(uchar flags);
};

typedef char OGLSparksProcedure_size_check[(sizeof(OGLSparksProcedure) == 1228) ? 1 : -1];

struct OGLGlassProcedure : OGLAnimatedProcedure {
    OGLTextureInfo* glass_texture;
    int panning_style, time_method;
    uchar horizontal_speed, vertical_speed, frequency, amplitude;
    int move_glass;
    float elapsed, pan_x, pan_y, effective_x, effective_y, last_x, last_y;
    int software_mode, force_update;

    OGLGlassProcedure();
    virtual ~OGLGlassProcedure();
    virtual void ParseSettings(const char*);
    virtual void InitTextureProcedureDimensions();
    virtual void StepTextureProcedureOnSchedule(float);
    virtual void StepFixedTimestep(int);
    void UpdateGlassPanningAndWarp(float);
    void AdvanceGlassPanning(float);
    void WarpGlassTextureStaticOffsets();
    void WarpGlassTextureMovingOffsets();
    virtual void Drag(uint, float, float);
    virtual void Slot38(uint, float, float);
};
typedef char CheckGlass[sizeof(OGLGlassProcedure) == 204 ? 1 : -1];

#endif

#ifndef SHINE_DECOMP_OGL_PROC_H
#define SHINE_DECOMP_OGL_PROC_H

#include "ogl_array.h"

struct OGLTextureInfo;
struct OGLTextureLayer;
struct OGLTextureProcedure;
struct OGLTextureProcedureVtable;

enum OGLTextureProcedureType {
    TEXPROC_END = 0,
    TEXPROC_UNKNOWN = 1,
    TEXPROC_WATER_BASE = 2,
    TEXPROC_WATER = 3,
    TEXPROC_WATER_PHONG = 4,
    TEXPROC_SPARKS = 5,
    TEXPROC_GLASS = 6
};

extern "C" {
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
    void* pixel_data;                   // +0x80

    // Vtable slots (+0x00 .. +0x30)
    virtual void StepTextureProcedureOnSchedule(float delta_time);    // +0x00
    virtual void ParseSettings(const char* script_text);              // +0x04
    virtual void UnregisterSlot();                                    // +0x08
    virtual void FormatTextureProcedureLabel(char* out_buf);          // +0x0c
    virtual ~OGLTextureProcedure();                                   // +0x10
    virtual void Slot14();                                            // +0x14
    virtual void Reset(uchar flags);                                  // +0x18
    virtual void StepFixedTimestep(int force_step);                   // +0x1c
    virtual void Slot20();                                            // +0x20
    virtual void Slot24();                                            // +0x24
    virtual void UpdateTime(double time, float delta_time);           // +0x28
    virtual void InitTextureProcedureDimensions();                    // +0x2c
    void InitTextureProcedureDimensionsThunk();
    virtual void UploadOrBind(int texture_unit);                      // +0x30

    OGLTextureProcedure* DestroyTextureProcedureBase(uchar flags);
    OGLTextureProcedure();
    void UpdateAndApplyTextureProcedure(double, OGLTextureLayer*, int);
    void* DeleteTextureProcedureBase(uchar flags);
    void DestructTextureProcedureBase();
};

typedef char OGLTextureProcedure_size_check[(sizeof(OGLTextureProcedure) == 132) ? 1 : -1];

struct OGLWaterProcedure {
    OGLTextureProcedure base;           // +0x0000
    int nWidth_mask;                    // +0x0084
    int nHeight_mask;                   // +0x0088
    int nFrame_counter;                 // +0x008c
    uchar bDrop_sequence_counter;       // +0x0090
    uchar aPad_91[3];                   // +0x0091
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
    uchar aDrops[4096];                 // +0x00a4
    void* pSimulation_buffer;           // +0x10a4
    uchar aWave_lookup[1024];           // +0x10a8
    uchar aPad_14a8[4];                 // +0x14a8
    uchar aColor_lookup[1536];          // +0x14ac
    uchar bSimulation_frame;            // +0x1aac
    uchar aPad_1aad[3];                 // +0x1aad
    int nCached_wave_amplitude;         // +0x1ab0

    void WriteWaterProcedureHeightSample(int x, int y, float value);
    void HandleWaterDropInput(int, int, uint);
    void HandleWaterDropInputFloat(uint, float, float);
    void ResetWaterSimulationState(uchar flags);
};

typedef char OGLWaterProcedure_size_check[(sizeof(OGLWaterProcedure) == 6836) ? 1 : -1];

struct OGLSparksProcedure {
    OGLTextureProcedure base;           // +0x0000
    int width_mask;                     // +0x0084
    int height_mask;                    // +0x0088
    int frame_counter;                  // +0x008c
    uchar bSpark_sequence_counter;      // +0x0090
    uchar bSpark_sequence_base;         // +0x0091
    uchar aPad_92[2];                   // +0x0092
    uchar heat;                         // +0x0094
    uchar aPad_95[3];                   // +0x0095
    int nFilter_variant;                // +0x0098
    int nSpark_kind;                    // +0x009c
    uchar aSpark_template_params[8];    // +0x00a0
    int nSpark_symmetry_count;          // +0x00a8
    int active_limit;                   // +0x00ac
    int active_count;                   // +0x00b0
    void* records;                      // +0x00b4
    int record_count;                   // +0x00b8
    int record_capacity;                // +0x00bc
    uint cached_heat;                   // +0x00c0
    uchar heat_lookup[1024];            // +0x00c4
    uchar aPad_4c4[4];                  // +0x04c4
    uchar bFirst_frame_flag;            // +0x04c8
    uchar bSpark_emit_parity;           // +0x04c9
    uchar aPad_4ca[2];                  // +0x04ca

    void WriteSparkProcedurePixel(int x, int y, float value);
    void HandleSparkInput(int, int, uint);
    void ApplySparkProcedureSinglePixelInput(uint, float, float);
    void ResetSparkProcedureFlag(uchar flags);
};

typedef char OGLSparksProcedure_size_check[(sizeof(OGLSparksProcedure) == 1228) ? 1 : -1];

struct OGLGlassProcedure {
    OGLTextureProcedure base;
    int width_mask, height_mask, frame_counter, field_90;
    OGLTextureInfo* glass_texture;
    int panning_style, time_method;
    uchar horizontal_speed, vertical_speed, frequency, amplitude;
    int move_glass;
    float elapsed, pan_x, pan_y, effective_x, effective_y, last_x, last_y;
    int software_mode, force_update;

    void AdvanceGlassProcedureBySchedule(float);
    void StepGlassProcedureFixedTimestep(float);
    void UpdateGlassPanningAndWarp(float);
    void DragGlassProcedurePanOffset(uchar, float, float);
};
typedef char CheckGlass[sizeof(OGLGlassProcedure) == 204 ? 1 : -1];

#endif

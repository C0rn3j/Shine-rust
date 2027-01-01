#include "ogl_proc.h"
#include "ogl_renderer.h"
#include "ogl_script.h"

extern "C" {
extern OGLRenderer* g_pRenderer;
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*) throw();
int __cdecl ParseScriptInteger(const char*);
float __cdecl ParseScriptFloat(const char*);

OGLScriptKeyword DAT_2009ce28[] = {
    {1, "USize"}, {2, "VSize"}, {3, "Drop"}, {4, "WaveAmplitude"}, {5, "FrameRate"}, {0, 0}
};
OGLScriptKeyword DAT_2009ce58[] = {
    {1, "USize"}, {2, "VSize"}, {3, "Drop"}, {4, "WaveAmplitude"}, {5, "FrameRate"},
    {6, "BumpMapLight"}, {7, "BumpMapAngle"}, {8, "PhongRange"}, {9, "PhongSize"},
    {10, "Refraction"}, {11, "BumpOnly"}, {0, 0}
};
OGLScriptKeyword DAT_2009cfe8[] = {
    {1, "USize"}, {2, "VSize"}, {3, "Spark"}, {5, "Heat"},
    {6, "Rising"}, {4, "FrameRate"}, {7, "LimitSparks"}, {8, "BumpOnly"}, {0, 0}
};
OGLScriptKeyword DAT_2009d030[] = {
    {1, "USize"}, {2, "VSize"}, {3, "FrameRate"}, {4, "GlassTexture"},
    {6, "PanningStyle"}, {7, "TimeMethod"}, {8, "HorizPanSpeed"},
    {9, "VertPanSpeed"}, {10, "MoveGlass"}, {11, "Frequency"},
    {12, "Amplitude"}, {0, 0}
};
}

void OGLWaterWarpProcedure::ParseSettings(const char* script_text) {
    char *name, *value;
    try {
        nDrop_count = 0;
        int token;
        while ((token = ParseScriptNamedToken((char**)&script_text, DAT_2009ce28, &name, &value)) > 0) {
            char* arg = 0;
            if (name) arg = name;
            else if (value) arg = value;
            switch (token) {
            case 1:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing USize argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else extent_x = width = ParseScriptInteger(arg);
                break;
            case 2:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing VSize argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else extent_y = height = ParseScriptInteger(arg);
                break;
            case 3:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing Drop argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else if (ParseWaterDropDefinition(arg, value, &drops[nDrop_count]))
                    ++nDrop_count;
                break;
            case 4:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing WaveAmplitude argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else bWave_amplitude = (uchar)ParseScriptInteger(arg);
                break;
            case 5:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing FrameRate argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else rate_b = rate_a = ParseScriptFloat(arg);
                break;
            }
        }
        InitTextureProcedureDimensions();
    } OGL_CATCH("CWaterProcedure::mfLoad")
}

void OGLWaterPhongProcedure::ParseSettings(const char* script_text) {
    char *name, *value;
    try {
        nDrop_count = 0;
        int token;
        while ((token = ParseScriptNamedToken((char**)&script_text, DAT_2009ce58, &name, &value)) > 0) {
            char* arg = 0;
            if (name) arg = name;
            else if (value) arg = value;
            switch (token) {
            case 1:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing USize argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else extent_x = width = ParseScriptInteger(arg);
                break;
            case 2:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing VSize argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else extent_y = height = ParseScriptInteger(arg);
                break;
            case 3:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing Drop argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else if (ParseWaterDropDefinition(arg, value, &drops[nDrop_count]))
                    ++nDrop_count;
                break;
            case 4:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing WaveAmplitude argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else bWave_amplitude = (uchar)ParseScriptInteger(arg);
                break;
            case 5:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing FrameRate argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else rate_b = rate_a = ParseScriptFloat(arg);
                break;
            case 6:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing BumpMapLight argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else bump_map_light = (uchar)ParseScriptInteger(arg);
                break;
            case 11:
                if (g_pRenderer->feature_flags & 0x06)
                    direct_bind = 1;
                break;
            case 7:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing BumpMapAngle argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else bump_map_angle = (uchar)ParseScriptInteger(arg);
                break;
            case 8:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing PhongRange argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else phong_range = (uchar)ParseScriptInteger(arg);
                break;
            case 9:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing PhongSize argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else phong_size = (uchar)ParseScriptInteger(arg);
                break;
            case 10:
                if (!arg || !*arg)
                    warp_enabled = 1;
                else if (ParseScriptInteger(arg))
                    warp_enabled = 1;
                else
                    warp_enabled = 0;
                break;
            }
        }
        InitTextureProcedureDimensions();
    } OGL_CATCH("CWaterPhongProcedure::mfLoad")
}

void OGLSparksProcedure::ParseSettings(const char* script_text) {
    char *name, *value;
    try {
        active_count = 0;
        int token;
        while ((token = ParseScriptNamedToken((char**)&script_text, DAT_2009cfe8, &name, &value)) > 0) {
            char* arg = 0;
            if (name) arg = name;
            else if (value) arg = value;
            switch (token) {
            case 1:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing USize argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else extent_x = width = ParseScriptInteger(arg);
                break;
            case 2:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing VSize argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else extent_y = height = ParseScriptInteger(arg);
                break;
            case 4:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing FrameRate argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else rate_b = rate_a = ParseScriptFloat(arg);
                break;
            case 5:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing Heat argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else {
                    int h = ParseScriptInteger(arg);
                    if (h < 0) h = 4;
                    else if (h > 255) h = 255;
                    heat = (uchar)h;
                }
                break;
            case 7:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing SparksLimit argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else {
                    int l = ParseScriptInteger(arg);
                    if (l < 0) l = 4;
                    else if (l > 2048) l = 2048;
                    active_limit = l;
                }
                break;
            case 6:
                nFilter_variant = 1;
                break;
            case 8:
                direct_bind = 1;
                break;
            case 3:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing Spark argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else if (ParseAndAppendSparkDefinition(arg, value))
                    ++active_count;
                break;
            }
        }
        InitTextureProcedureDimensions();
    } OGL_CATCH("CSparksProcedure::mfLoad")
}

void OGLGlassProcedure::ParseSettings(const char* script_text) {
    char *name, *value;
    try {
        int token;
        while ((token = ParseScriptNamedToken((char**)&script_text, DAT_2009d030, &name, &value)) > 0) {
            char* arg = 0;
            if (name) arg = name;
            else if (value) arg = value;
            switch (token) {
            case 1:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing USize argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else extent_x = width = ParseScriptInteger(arg);
                break;
            case 2:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing VSize argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else extent_y = height = ParseScriptInteger(arg);
                break;
            case 11:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing Frequency argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else frequency = (uchar)ParseScriptInteger(arg);
                break;
            case 12:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing Amplitude argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else amplitude = (uchar)ParseScriptInteger(arg);
                break;
            case 10:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing MoveGlass argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else move_glass = ParseScriptInteger(arg);
                break;
            case 8:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing HorizPanSpeed argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else horizontal_speed = (uchar)ParseScriptInteger(arg);
                break;
            case 9:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing VertPanSpeed argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else vertical_speed = (uchar)ParseScriptInteger(arg);
                break;
            case 3:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing FrameRate argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else rate_b = rate_a = ParseScriptFloat(arg);
                break;
            case 4:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing GlassTexture argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else glass_texture = g_pRenderer->LoadIndexedTextureArchiveVirtual(arg, 0, 0, 0, 0);
                break;
            case 6:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing PanningStyle argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else if (!_stricmp(arg, "Linear")) panning_style = 0;
                else if (!_stricmp(arg, "Circullar")) panning_style = 1;
                else if (!_stricmp(arg, "Gestation")) panning_style = 2;
                else if (!_stricmp(arg, "WavyX")) panning_style = 3;
                else if (!_stricmp(arg, "WavyY")) panning_style = 4;
                else {
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "unknown PanningStyle type (%s) in Procedure '%s' for Effector '%s'\n",
                        arg, ProcedureTypeLabel(type), this->name);
                    panning_style = 0;
                }
                break;
            case 7:
                if (!arg || !*arg)
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing TimeMethod argument for Procedure '%s' for Effector '%s'\n",
                        ProcedureTypeLabel(type), this->name);
                else if (!_stricmp(arg, "FrameRate")) time_method = 0;
                else if (!_stricmp(arg, "RealTime")) time_method = 1;
                else {
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "unknown TimeMethod type (%s) in Procedure '%s' for Effector '%s'\n",
                        arg, ProcedureTypeLabel(type), this->name);
                    time_method = 0;
                }
                break;
            }
        }
        InitTextureProcedureDimensions();
    } OGL_CATCH("CGlassProcedure::mfLoad")
}

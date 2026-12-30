#include "ogl_calls.h"
#include "ogl_texture.h"
#include "ogl_cvars.h"

extern "C" {
typedef struct _iobuf FILE;
__declspec(dllimport) void* __stdcall GetDesktopWindow();
__declspec(dllimport) void* __stdcall GetDC(void*);
__declspec(dllimport) int __stdcall ReleaseDC(void*, void*);
__declspec(dllimport) int __stdcall GetDeviceGammaRamp(void*, void*);
__declspec(dllimport) int __stdcall SetDeviceGammaRamp(void*, void*);
__declspec(dllimport) FILE* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fprintf(FILE*, const char*, ...);
__declspec(dllimport) int __cdecl fclose(FILE*);
double __cdecl pow(double, double);
#pragma intrinsic(pow)
extern void (__cdecl *g_pfnSet_cvar_string)(const char*, const char*);
extern ShineConsoleVariable* (__cdecl *g_pfnCvar_find)(const char*);
}

void OGLRenderer::CaptureAndValidateDeviceGammaRamp() {
    feature_flags &= ~0x10;
    if (g_cvar_r_NoHWgamma.integer_value) return;
    void* hdc = GetDC(GetDesktopWindow());
    if (g_pfnActive_LogWglGetDeviceGammaRamp3DFX) {
        if (wglGetDeviceGammaRamp3DFX(hdc, saved_device_ramp))
            feature_flags |= 0x10;
        ReleaseDC(GetDesktopWindow(), hdc);
        return;
    }
    if (GetDeviceGammaRamp(hdc, saved_device_ramp))
        feature_flags |= 0x10;
    ReleaseDC(GetDesktopWindow(), hdc);
    if (feature_flags & 0x10) {
        if ((saved_device_ramp[0][255] & 0xff00) <= (saved_device_ramp[0][0] & 0xff00) ||
            (saved_device_ramp[1][255] & 0xff00) <= (saved_device_ramp[1][0] & 0xff00) ||
            (saved_device_ramp[2][255] & 0xff00) <= (saved_device_ramp[2][0] & 0xff00)) {
            feature_flags &= ~0x10;
            g_pEngine_import->methods->log(g_pEngine_import, 3,
                "Device has broken gamma support, generated 'Gamma.dat'\n");
            FILE* f = fopen("Gamma.dat", "wt");
            if (f) {
                for (int i = 0; i < 256; ++i)
                    fprintf(f, "%04x %04x %04x\n",
                            saved_device_ramp[0][i], saved_device_ramp[1][i], saved_device_ramp[2][i]);
                fclose(f);
            }
        }
    }
}

void OGLRenderer::SetDeviceGammaRampFromByteTables(uchar* red, uchar* green, uchar* blue) {
    unsigned short ramp[3][256];
    if (!(feature_flags & 0x10) || g_cvar_r_NoHWgamma.integer_value) return;
    if (!device_context) return;
    for (int i = 0; i < 256; ++i) {
        ramp[0][i] = (unsigned short)((red[i] << 8) | red[i]);
        ramp[1][i] = (unsigned short)((green[i] << 8) | green[i]);
        ramp[2][i] = (unsigned short)((blue[i] << 8) | blue[i]);
    }
    if (g_pfnActive_LogWglSetDeviceGammaRamp3DFX)
        wglSetDeviceGammaRamp3DFX(device_context, ramp);
    else
        SetDeviceGammaRamp(device_context, ramp);
}

void OGLRenderer::UpdateRendererGammaTables() {
    overbright_bits = g_cvar_r_OverbrightBits.integer_value;
    if (!(feature_flags & 0x10)) overbright_bits = 0;
    if (!fullscreen) overbright_bits = 0;
    if (color_bits > 16) {
        if (overbright_bits > 2) overbright_bits = 2;
    } else {
        if (overbright_bits > 1) overbright_bits = 1;
    }
    if (overbright_bits < 0) overbright_bits = 0;
    identity_light = (float)(1.0 / (float)(1 << overbright_bits));
    identity_light_byte = (int)(identity_light * 255.0f);
    if (g_cvar_r_Intensity.numeric_value <= 1.0f)
        g_pfnSet_cvar_string("r_intensity", "1");
    ShineConsoleVariable* gamma = g_pfnCvar_find("vid_gamma");
    if (gamma) {
        if (gamma->numeric_value < 0.5f) g_pfnSet_cvar_string("vid_gamma", "0.5");
        if (gamma->numeric_value > 3.0f) g_pfnSet_cvar_string("vid_gamma", "3.0");
        float g = gamma->numeric_value;
        for (int i = 0; i < 256; ++i) {
            int val;
            if (g == 1.0f) val = i;
            else val = (int)(255.0 * pow(i / 255.0, 1.0 / g) + 0.5);
            val <<= overbright_bits;
            if (val < 0) val = 0;
            if (val > 255.0f) val = 255;
            gamma_table[i] = (uchar)val;
        }
    }
    for (int i = 0; i < 256; ++i) identity_table[i] = (uchar)i;
    SetDeviceGammaRampFromByteTables(gamma_table, gamma_table, gamma_table);
}

#include "ogl_color.h"

extern "C" {
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl sscanf(const char*, const char*, ...);
__declspec(dllimport) int __cdecl isalpha(int);
__declspec(dllimport) char* __cdecl strchr(const char*, int);
char* __cdecl strcpy(char*, const char*);
int __cdecl strcmp(const char*, const char*);

int IsTrueScriptString(const char* text) {
    if (!_stricmp(text, "yes")) return 1;
    if (!_stricmp(text, "true")) return 1;
    if (!_stricmp(text, "on")) return 1;
    return !strcmp(text, "1");
}

// The original scalar readers leave the result unspecified on failed input.
float ParseScriptFloat(const char* text) {
    float value;
    sscanf(text, "%f", &value);
    return value;
}

int ParseScriptInteger(const char* text) {
    int value;
    sscanf(text, "%i", &value);
    return value;
}

void ParseThreeFloats(const char* text, float* out) {
    sscanf(text, "%f %f %f", out, out + 1, out + 2);
}
}

// 0x20083b30: dynamic initialization of the script color dictionary.
OGLNamedColor g_aNamed_colors[] = {
#include "ogl_named_colors.inc"
};

// 0x20084af0. Only numeric input is clamped. A named color may be scaled
// above 1.0, and the multiplier never changes its alpha.
extern "C" void ParseNamedOrNumericColor(const char* text, float* rgba) {
    if (!text) {
        rgba[0] = 0.988235f;
        rgba[1] = 0.988235f;
        rgba[2] = 0.988235f;
        rgba[3] = 1.0f;
        return;
    }
    if (isalpha(*text)) {
        char name[64], prefix[64];
        int i = 0;
        float scale = 1.0f;
        strcpy(name, text);
        if (strchr(text, '*')) {
            for (; text[i] != '*' && text[i] != ' '; ++i)
                prefix[i] = text[i];
            prefix[i] = 0;
            if (text[i] == ' ')
                while (text[i] != '*') ++i;
            ++i;
            while (text[i] == ' ') ++i;
            scale = ParseScriptFloat(text + i);
            strcpy(name, prefix);
        }
        for (i = 0; g_aNamed_colors[i].name; ++i) {
            if (!_stricmp(g_aNamed_colors[i].name, name)) {
                *(OGLColorRGBA*)rgba = g_aNamed_colors[i].color;
                if (scale != 1.0f) {
                    rgba[0] *= scale;
                    rgba[1] *= scale;
                    rgba[2] *= scale;
                }
                return;
            }
        }
    }
    switch (sscanf(text, "%f %f %f %f", rgba, rgba + 1, rgba + 2, rgba + 3)) {
    case 0: rgba[0] = rgba[1] = rgba[2] = rgba[3] = 1.0f; break;
    case 1: rgba[1] = rgba[2] = rgba[3] = 1.0f; break;
    case 2: rgba[2] = rgba[3] = 1.0f; break;
    case 3: rgba[3] = 1.0f; break;
    }
    rgba[0] = ClampColorChannel(rgba[0], 0, 1);
    rgba[1] = ClampColorChannel(rgba[1], 0, 1);
    rgba[2] = ClampColorChannel(rgba[2], 0, 1);
    rgba[3] = ClampColorChannel(rgba[3], 0, 1);
}

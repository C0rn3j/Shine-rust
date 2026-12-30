#include "app_win32.h"
#include "world_collision.h"
#include "console_variables.h"
#include "config.h"
#include "guard.h"

extern "C" {
extern int g_clientSignonStage;
extern NetworkCvar g_cvar_con_predict;
unsigned __cdecl strlen(const char*);
char* __cdecl strcpy(char*, const char*);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned);
__declspec(dllimport) char* __cdecl strstr(const char*, const char*);
__declspec(dllimport) char* __cdecl strchr(const char*, int);
__declspec(dllimport) int __cdecl sscanf(const char*, const char*, ...);
__declspec(dllimport) char* __cdecl _strlwr(char*);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl _strnicmp(const char*, const char*, unsigned);
}
extern int g_eKey_dest;
extern ClientRuntime g_clientRuntime;
extern EngineObjectTable g_objectTable;
extern CConfigFile* g_pConfigIni;
struct BindingKeyName { const char* name; int code; };
extern BindingKeyName g_bindingKeyNames[];

void CConsole::TrimConsoleInputBackspaceMarker() {
    int i = 0;
    char c;
    while ((c = input[i]) != 0) {
        if (c == '\\' && input[i + 1] == 'b') {
            input[i] = 0;
            inputCursor = strlen(input);
            return;
        }
        ++i;
    }
    inputCursor = strlen(input);
    matchCount = 0;
}

void CConsole::ConsoleParseInputPrefix() {
    matchCount = 0;
    for (int i = 0; input[i]; ++i) {
        if (input[i] == '\\' && input[i + 1] == 'b') {
            for (int j = i + 2; input[j]; ++j) {
                if (input[j] == '|') {
                    char suffix[128];
                    strcpy(suffix, input + j + 1);
                    strcpy(input + i, suffix);
                    inputCursor = strlen(input);
                    return;
                }
            }
        }
    }
    inputCursor = strlen(input);
}

void CConsole::UpdateConsoleActiveVisibility() {
    drawBackground = !g_worldCollision.bsp || g_clientSignonStage != 4 || g_clientRuntime.enabled == 1;
    if (drawBackground && g_eKey_dest != 3 && g_eKey_dest != 4)
        g_eKey_dest = 1;
}

void CConsole::UpdateConsolePopupVisibility() {
    if (g_cvar_con_predict.numericValue == 2)
        predictEnabled = 1;
    else
        predictEnabled = 0;
}

inline int IsTokenChar(char c) {
    return c >= '0' && (c <= '9' || c >= '@');
}

char* InputMeasureOptionToken(char* text, int* length) {
    int i = 0;
    while (1) {
        if (!IsTokenChar(text[i]))
            break;
        ++i;
    }
    *length = i;
    return text;
}

char* InputSkipToOptionToken(char* text, int* end, int delimiter) {
    *end = 0;
    while (*text == ' ')
        ++text;
    if (*text == delimiter)
        *end = 1;
    if (!*text) {
        *end = 1;
        return text;
    }
    // The original checks for NUL only before the punctuation scan.
    while (!IsTokenChar(*text))
        ++text;
    return text;
}

unsigned ParseInputBindingOptions(char* line, float* scale) {
    unsigned flags = 0;
    *scale = 0;
    if (!strstr(line, "("))
        return 0;
    char* p = strstr(line, "(");
    *p++ = 0;
    char* close = strstr(p, ")");
    if (!close) {
        g_pEngineHost->PrintFormatted(4, "Can't find close bracket in <%s> (ignoring)\n", line);
        return 0;
    }
    *close = 0;
    int length;
    while (1) {
        p = InputSkipToOptionToken(p, &length, ')');
        if (length)
            break;
        p = InputMeasureOptionToken(p, &length);
        if (!p)
            break;
        if (!_strnicmp(p, "control", length)) {
            while (1) {
                p += length;
                p = InputSkipToOptionToken(p, &length, ';');
                if (length)
                    break;
                p = InputMeasureOptionToken(p, &length);
                if (!p)
                    break;
                if (!_strnicmp(p, "analog", length))
                    flags |= 8;
                else if (!_strnicmp(p, "digital", length))
                    flags |= 16;
                else if (!_strnicmp(p, "auto", length))
                    flags |= 32;
                else if (!_strnicmp(p, "analogdevice", length))
                    flags |= 64;
                else if (!_strnicmp(p, "scale", 5) && (flags & 64)) {
                    char value[64];
                    int n = 0;
                    char* start = strchr(p, '=');
                    if (start) {
                        ++start;
                        while (*start == ' ')
                            ++start;
                        while (start[n] && start[n] != ' ' && start[n] != ';') {
                            value[n] = start[n];
                            ++n;
                        }
                        value[n] = 0;
                        if (n)
                            sscanf(value, "%f", scale);
                    }
                }
            }
        } else if (!_strnicmp(p, "context", length)) {
            unsigned context = 0;
            while (1) {
                p += length;
                p = InputSkipToOptionToken(p, &length, ';');
                if (length)
                    break;
                p = InputMeasureOptionToken(p, &length);
                if (!p)
                    break;
                if (!_strnicmp(p, "game", length))
                    context |= 1;
                else if (!_strnicmp(p, "menu", length))
                    context |= 2;
                else if (!_strnicmp(p, "console", length))
                    context |= 4;
            }
            flags |= (context & 15) << 8;
        }
    }
    return flags;
}

int ParseInputBindingConfigEntry(void*, char* key, unsigned, char* value) {
    char modifiers[4][32], binding[128], command[128];
    strcpy(command, value);
    strcpy(binding, key);
    _strlwr(command);
    _strlwr(binding);
    float scale;
    unsigned flags = ParseInputBindingOptions(command, &scale);
    int i = 0;
    while (1) {
        if (!command[i])
            break;
        if (!IsTokenChar(command[i])) {
            command[i] = 0;
            break;
        }
        ++i;
    }
    int count = 0;
    char* name;
    char* sep = binding;
    while (sep) {
        name = sep;
        sep = strstr(name, "_");
        if (!sep)
            break;
        int size = sep - name;
        strncpy(modifiers[count], name, size);
        modifiers[count++][size] = 0;
        ++sep;
    }
    for (i = 0; i < count; ++i) {
        if (!_stricmp(modifiers[i], "shift"))
            flags |= 1;
        else if (!_stricmp(modifiers[i], "ctrl"))
            flags |= 2;
        else if (!_stricmp(modifiers[i], "alt"))
            flags |= 4;
    }
    if (strlen(name) == 1)
        g_objectTable.InputRegisterKeyBinding(*name, flags, command, scale, value);
    else {
        for (i = 0; g_bindingKeyNames[i].name; ++i) {
            if (!_stricmp(name, g_bindingKeyNames[i].name)) {
                g_objectTable.InputRegisterKeyBinding(g_bindingKeyNames[i].code, flags, command, scale, value);
                break;
            }
        }
    }
    return 0;
}

void CRealShineApp::LoadInputBindingsFromConfig() {
    g_pConfigIni->ForEachKey("Input", ParseInputBindingConfigEntry, 0);
}

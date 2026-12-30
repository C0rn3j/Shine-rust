#include "console_variables.h"
#include "network_schedule.h"
#include "static_arrays.h"
#include "config.h"
#include "world_collision.h"

struct AppInitializationView {
    void* vtable;
    int field04;
    void *inputDevice, *joystick, *headTracker, *weaponTracker;
    int initialized;
};

struct CvarSection {
    const char *section, *prefix;
};

struct _iobuf;
struct CServer;
extern CServer g_server;
struct UIPathHost;
extern UIPathHost* g_pRealShineApp;
extern CConfigFile* g_pConfigIni;

extern "C" {
extern ShineEngineHost* g_pEngineHost;
extern char g_szEmptyString[];
extern int g_nServer_active;
extern NetworkCvar g_cvar_Developer;
void __cdecl ServerBroadcastFormattedPrint(CServer*, int, int, const char*, ...);
__declspec(dllimport) int __cdecl vsprintf(char*, const char*, char*);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl _strnicmp(const char*, const char*, unsigned int);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned int);
unsigned int __cdecl strlen(const char*);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
#pragma intrinsic(strlen, strcpy, strcat)

char g_sharedFormatBuffer[1024];
char g_infoValues[2][8192];
int g_infoValueIndex;
char* g_cvarFallback = g_szEmptyString;
CvarLink g_registeredCvars, g_modifiedCvars;
int g_cvarsInitialized;
NetworkCvar* g_lastCvarMatch;

CvarSection g_cvarSections[] = {
    {"OpenGL", "gl"}, {"Direct3D", "d3d"}, {"Direct3D8", "d3d8"},
    {"Client", "cl"}, {"ClientGame", "cg"}, {"Server", "sv"},
    {"AI", "ai"}, {"Weapon", "w"}, {"Video", "vid"}, {"Screen", "scr"},
    {"View", "v"}, {"Sound", "s"}, {"DirectSound3D", "ds3d"},
    {"DirectSound", "ds"}, {"A3D", "a3d"}, {"Player", "pl"},
    {"Render", "r"}, {"Network", "net"}, {"Console", "con"},
    {"Common", "com"}, {"Mouse", "m"}, {"Joystick", "joy"},
    {"InputDev", "in"}, {0, 0}
};

// 0x10125060
char* __cdecl FormatSharedBuffer(char* format, ...) {
    vsprintf(g_sharedFormatBuffer, format, (char*)(&format + 1));
    return g_sharedFormatBuffer;
}

// 0x10125080
int __cdecl FileOpenReadIntoOutput(char* path, int, _iobuf** out) {
    if (out) {
        *out = fopen(path, "rb");
        return 1;
    }
    return 0;
}

// 0x101250b0
void __cdecl FileOpenReadIntoOutputWrapper(char* path, _iobuf** out) {
    FileOpenReadIntoOutput(path, 0, out);
}

// 0x101250d0
char* __cdecl InfoStringValueForKey(char* info, char* key) {
    char name[8192];
    if (!info || !key)
        return g_szEmptyString;
    if (strlen(info) >= sizeof(name))
        g_pEngineHost->ErrorFormatted("Info_ValueForKey: oversize infostring");
    g_infoValueIndex ^= 1;
    if (*info == '\\')
        ++info;
    while (1) {
        char* dst = name;
        while (*info != '\\') {
            if (!*info)
                return g_szEmptyString;
            *dst++ = *info++;
        }
        *dst = 0;
        ++info;
        dst = g_infoValues[g_infoValueIndex];
        while (*info != '\\' && *info)
            *dst++ = *info++;
        *dst = 0;
        if (!_stricmp(key, name))
            return g_infoValues[g_infoValueIndex];
        if (!*info)
            return g_szEmptyString;
        ++info;
    }
}

#define CVAR_OFFSET(member) ((unsigned)&((NetworkCvar*)0)->member)

static inline NetworkCvar* NextRegistered(CvarLink*& link) {
    NetworkCvar* var = (NetworkCvar*)((char*)link - CVAR_OFFSET(registry));
    link = link->next;
    return var;
}

static inline NetworkCvar* NextModified(CvarLink*& link) {
    NetworkCvar* var = (NetworkCvar*)((char*)link - CVAR_OFFSET(modified));
    link = link->next;
    return var;
}

#undef CVAR_OFFSET

// 0x101251c0
NetworkCvar* __cdecl ConsoleVariableFindByName(char* name) {
    CvarLink* link = g_registeredCvars.next;
    while (link != &g_registeredCvars) {
        NetworkCvar* var = NextRegistered(link);
        if (!_stricmp(name, var->name))
            return var;
    }
    return 0;
}

static __forceinline float ParseCvarNumber(const char* text) {
    int sign;
    if (*text == '-') {
        sign = -1;
        ++text;
    } else {
        sign = 1;
    }
    float value = 0;
    int c;
    if (text[0] == '0' && (text[1] == 'x' || text[1] == 'X')) {
        text += 2;
        while (1) {
            c = *text++;
            if (c >= '0' && c <= '9')
                value = value * 16 + c - '0';
            else if (c >= 'a' && c <= 'f')
                value = value * 16 + c - 'a' + 10;
            else if (c >= 'A' && c <= 'F')
                value = value * 16 + c - 'A' + 10;
            else
                return value * sign;
        }
    }
    if (*text == '\'')
        return sign * text[1];
    int decimal = -1, digits = 0;
    while (1) {
        c = *text++;
        if (c == '.') {
            decimal = digits;
            continue;
        }
        if (c < '0' || c > '9')
            break;
        value = value * 10 + c - '0';
        ++digits;
    }
    if (decimal != -1) {
        while (digits > decimal) {
            value *= 0.1f;
            --digits;
        }
    }
    return value * sign;
}

// 0x10125210
float __cdecl ConsoleVariableGetNumericValueByName(char* name) {
    NetworkCvar* var = ConsoleVariableFindByName(name);
    if (!var)
        return 0;
    return ParseCvarNumber(var->stringValue);
}

// 0x10125330
char* __cdecl ConsoleVariableGetStringByName(char* name) {
    NetworkCvar* var = ConsoleVariableFindByName(name);
    if (!var)
        return g_cvarFallback;
    return var->stringValue;
}

// 0x10125350
char* __cdecl ConsoleVariableFindNextPrefixMatch(char* prefix) {
    int len = strlen(prefix);
    if (!len)
        return 0;
    CvarLink* link = g_registeredCvars.next;
    if (g_lastCvarMatch)
        link = g_lastCvarMatch->registry.next;
    while (link != &g_registeredCvars) {
        NetworkCvar* var = NextRegistered(link);
        if (!_strnicmp(prefix, var->name, len)) {
            g_lastCvarMatch = var;
            return var->name;
        }
    }
    return 0;
}

static inline int CompareCvarStrings(const char* a, const char* b) {
    while (1) {
        if (*a != *b)
            return -1;
        if (!*a)
            return 0;
        ++a;
        ++b;
    }
}

static inline int CvarStringLength(const char* text) {
    int len = 0;
    while (text[len])
        ++len;
    return len;
}

static __forceinline char* AllocateString(int size) {
    if (!size)
        return 0;
    return (char*)g_pMemoryAllocator->Allocate(size, (unsigned)"malloc");
}

static inline void StoreValue(NetworkCvar* var, const char* value) {
    char* dst = var->stringValue = AllocateString(CvarStringLength(value) + 1);
    while (*value)
        *dst++ = *value++;
    *dst = 0;
    var->numericValue = ParseCvarNumber(var->stringValue);
    var->integerValue = (float)(int)(var->numericValue + 0.5);
}

static inline void ChangeValue(NetworkCvar* var, char* value) {
    int changed = CompareCvarStrings(var->stringValue, value);
    if (var->stringValue)
        g_pMemoryAllocator->Free(var->stringValue);
    StoreValue(var, value);
    if ((var->flags & 4) && !(var->flags & 0x200) && changed && g_nServer_active)
        ServerBroadcastFormattedPrint(&g_server, 0, 5, "\"%s\" changed to \"%s\"\n", var->name, var->stringValue);
    if (changed) {
        var->flags |= 2;
        if (var->modified.next)
            var->modified.Detach();
        var->modified.InsertAfter(&g_modifiedCvars);
    }
}

// 0x101253c0
void __cdecl ConsoleVariableSetStringByName(char* name, char* value) {
    NetworkCvar* var = ConsoleVariableFindByName(name);
    if (!var) {
        g_pEngineHost->PrintFormatted(3, "Variable %s not found\n", name);
        return;
    }
    if ((var->flags & 0x80) && g_cvar_Developer.integerValue < 1) {
        g_pEngineHost->PrintFormatted(3, "%s: Modifications of cheat codes are disabled\n", name);
        return;
    }
    ChangeValue(var, value);
}

static inline void AppendCvar(char* output, NetworkCvar* var) {
    strcat(output, var->name);
    strcat(output, "\\");
    strcat(output, var->stringValue);
    strcat(output, "\\");
}

// 0x10125630
void __cdecl ConsoleVariableBuildInfoString(int mask, char* output) {
    *output = 0;
    CvarLink* link = g_registeredCvars.next;
    while (link != &g_registeredCvars) {
        NetworkCvar* var = NextRegistered(link);
        if (mask & var->flags)
            AppendCvar(output, var);
    }
}

// 0x10125720
void __cdecl ConsoleVariableClearModifiedFlags(int mask) {
    CvarLink* link = g_modifiedCvars.next;
    if (mask == -1) {
        g_modifiedCvars.Reset();
        return;
    }
    while (link != &g_modifiedCvars) {
        NetworkCvar* var = NextModified(link);
        if ((mask & var->flags) && (var->flags & 2)) {
            var->flags &= ~2;
            if (var->modified.next)
                var->modified.Detach();
            var->modified.prev = var->modified.next = 0;
        }
    }
}

// 0x10125790
void __cdecl ConsoleVariableBuildModifiedInfoString(int mask, char* output) {
    *output = 0;
    CvarLink* link = g_modifiedCvars.next;
    while (link != &g_modifiedCvars) {
        NetworkCvar* var = NextModified(link);
        if ((var->flags & 2) && (var->flags & mask))
            AppendCvar(output, var);
    }
}

// 0x10125880
void __cdecl ConsoleVariableSetFloatByName(char* name, float value) {
    char text[32];
    sprintf(text, "%f", value);
    ConsoleVariableSetStringByName(name, text);
}
} // extern "C"

// 0x101258b0
void NetworkCvar::ConsoleVariableSetStringValue(char* value) {
    ChangeValue(this, value);
}

// 0x10125ad0
void NetworkCvar::ConsoleVariableSetFloatValue(float value) {
    char text[64];
    sprintf(text, "%f", value);
    ConsoleVariableSetStringValue(text);
}

// 0x10125b10
void NetworkCvar::ConsoleVariableMarkModified() {
    flags |= 2;
    if (modified.next)
        modified.Detach();
    modified.InsertAfter(&g_modifiedCvars);
}

// 0x10125b50
void NetworkCvar::ConsoleVariableUnlinkFromLists() {
    if (registry.next) {
        registry.Detach();
        registry.prev = registry.next = 0;
        if (modified.next) {
            modified.Detach();
            modified.prev = modified.next = 0;
        }
    }
}

// 0x10125b90
bool NetworkCvar::ConsoleVariableHasListLinks() {
    if (registry.next && registry.prev)
        return true;
    return false;
}

static inline void LoadCvarSetting(NetworkCvar* var, const char* value) {
    if (value) {
        if (var->stringValue)
            g_pMemoryAllocator->Free(var->stringValue);
        if (!_stricmp(value, "yes") || !_stricmp(value, "true") || !_stricmp(value, "on"))
            value = "1";
        else if (!_stricmp(value, "no") || !_stricmp(value, "false") || !_stricmp(value, "off"))
            value = "0";
        StoreValue(var, value);
        var->flags |= 1;
    }
}

// 0x10125bb0
void NetworkCvar::ConsoleVariableRegister() {
    if (!g_cvarsInitialized) {
        g_cvarsInitialized = 1;
        g_registeredCvars.Reset();
        g_modifiedCvars.Reset();
    }
    if (ConsoleVariableHasListLinks())
        return;
    if (ConsoleVariableFindByName(name)) {
        g_pEngineHost->PrintFormatted(5, "Can't register variable '%s', allready defined\n", name);
        return;
    }
    CCommandBuffer* commands = &g_commandBuffer;
    if (commands->CommandNameExists(name)) {
        g_pEngineHost->PrintFormatted(5, "Can't register variable: '%s' is a command\n", name);
        return;
    }

    int len = 0;
    const char* initial = defaultValue;
    while (initial[len])
        ++len;
    stringValue = AllocateString(len + 1);
    char* dst = stringValue;
    const char* from = initial;
    while (*from)
        *dst++ = *from++;
    *dst = 0;
    numericValue = ParseCvarNumber(stringValue);
    integerValue = (float)(int)(numericValue + 0.5);

    int handled = 0;
    char prefix[64], key[64];
    CvarSection* entry = g_cvarSections;
    prefix[0] = 0;
    char c;
    for (int i = 0; (c = name[i]) != 0; ++i) {
        if (c == '_') {
            strncpy(prefix, name, i);
            prefix[i] = 0;
            strcpy(key, name + i + 1);
            break;
        }
    }
    if (*prefix) {
        while (entry->section) {
            if (!_stricmp(entry->prefix, prefix)) {
                LoadCvarSetting(this, g_pConfigIni->GetString(entry->section, key, 0));
                handled = 1;
                break;
            }
            ++entry;
        }
    }
    // A recognized prefix suppresses Host fallback even when the key is absent.
    if (!handled)
        LoadCvarSetting(this, g_pConfigIni->GetString("Host", name, 0));

    flags |= 2;
    if (registry.next)
        registry.Detach();
    registry.InsertAfter(&g_registeredCvars);
}

// 0x101262c0
extern "C" int __cdecl ConsoleVariableHandleCommand() {
    CCommandBuffer* commands = &g_commandBuffer;
    NetworkCvar* var = ConsoleVariableFindByName(commands->CommandArgumentsGetByIndex(0));
    if (!var)
        return 0;
    if (commands->CommandArgumentsGetCount() == 1) {
        g_pEngineHost->PrintFormatted(5, "\"%s\" is \"%s\" default is \"%s\"\n",
                                      var->name, var->stringValue, var->defaultValue);
        return 1;
    }
    if (g_worldCollision.bsp && (var->flags & 0x40)) {
        g_pEngineHost->PrintFormatted(5, "\\b255/0/0/255|You can't change this variable while game is running!\n",
                                      var->name, var->stringValue);
        return 1;
    }
    if (!reinterpret_cast<AppInitializationView*>(g_pRealShineApp)->initialized && (var->flags & 0x100)) {
        g_pEngineHost->PrintFormatted(5, "\\b255/0/0/255|You can't change this variable!\n",
                                      var->name, var->stringValue);
        return 1;
    }
    ConsoleVariableSetStringByName(var->name, commands->CommandArgumentsGetByIndex(1));
    if (g_worldCollision.bsp && (var->flags & 0x10)) {
        g_pEngineHost->PrintFormatted(5, "\\b0/255/0/255|You must restart map before the new settings will take effect!\n",
                                      var->name, var->stringValue);
        return 1;
    }
    if (var->flags & 0x20)
        g_pEngineHost->PrintFormatted(5, "\\b0/255/255/255|You must restart game before the new settings will take effect!\n",
                                      var->name, var->stringValue);
    return 1;
}

#include "../ShineMap/bsp.h"

extern "C" {
extern int strcmp(const char*, const char*);
extern char* DuplicateCompilerString(const char*);
extern void FreeCompilerMemory(void*);
extern double ConvertStringToDouble(const char*);
extern int ScanFormattedString(const char*, const char*, ...);
extern char g_emptyObjectString[];
extern char g_szScriptToken[];
extern void SetConsoleCursorPos(int, int);
extern void ConsoleStatsNoOp();
extern void WriteColoredConsoleText(const char*, ...);
extern void AbortCompiler(const char*, ...);
extern int ReadScriptToken(int);
extern void OpenMemoryScript(char*, int);
extern int sprintf(char*, const char*, ...);
extern char* strcpy(char*, const char*);
extern char* strcat(char*, const char*);
extern void* memset(void*, int, unsigned);
extern unsigned strlen(const char*);
#pragma intrinsic(strcpy, strcat, memset, strlen)
extern char g_aSlvObjectText[0x40000];
extern MapObject g_aMapObjects[];
extern int g_nSlvModels, g_nSlvBrushes, g_nSlvBrushSides, g_nSlvPlanes, g_nSlvFogs;
extern int g_nSlvTexInfos, g_nMapObjects, g_nSlvObjectTextBytes, g_nSlvVertexes, g_nSlvIndexes, g_nSlvNodes;
extern int g_nSlvSurfaces, g_nSlvLeaves, g_nSlvLeafFaces, g_nSlvLeafBrushes;
extern int g_nSlvGridPoints, g_nSlvLightingBytes, g_nSlvLightStyleBytes, g_nSlvVisibilityBytes;

void UpdateConsoleBspStats() {
    SetConsoleCursorPos(52, 5);
    ConsoleStatsNoOp();
    WriteColoredConsoleText("$f7BSP file data:$n");
#ifdef SHINEMAP_V51
    WriteColoredConsoleText("$f2%5i $f3Models       %7i$n", g_nSlvModels, g_nSlvModels * 56);
    WriteColoredConsoleText("$f2%5i $f3Brushes      %7i$n", g_nSlvBrushes, g_nSlvBrushes * 12);
    WriteColoredConsoleText("$f2%5i $f3Brush sides  %7i$n", g_nSlvBrushSides, g_nSlvBrushSides * 8);
    WriteColoredConsoleText("$f2%5i $f3Planes       %7i$n", g_nSlvPlanes, g_nSlvPlanes * 20);
    WriteColoredConsoleText("$f2%5i $f3Fogs         %7i$n", g_nSlvFogs, g_nSlvFogs * 72);
    WriteColoredConsoleText("$f2%5i $f3Texinfo      %7i$n", g_nSlvTexInfos, g_nSlvTexInfos * 104);
    WriteColoredConsoleText("$f2%5i $f3Objects      %7i$n", g_nMapObjects, g_nSlvObjectTextBytes);
    WriteColoredConsoleText("$f2%5i $f3Vertexes     %7i$n", g_nSlvVertexes, g_nSlvVertexes * 44);
    WriteColoredConsoleText("$f2%5i $f3Indexes      %7i$n", g_nSlvIndexes, g_nSlvIndexes * 4);
    WriteColoredConsoleText("$f2%5i $f3BSP Nodes    %7i$n", g_nSlvNodes, g_nSlvNodes * 36);
    WriteColoredConsoleText("$f2%5i $f3Surfaces     %7i$n", g_nSlvSurfaces, g_nSlvSurfaces * 136);
    WriteColoredConsoleText("$f2%5i $f3BSP Leafs    %7i$n", g_nSlvLeaves, g_nSlvLeaves * 48);
    WriteColoredConsoleText("$f2%5i $f3Leaf faces   %7i$n", g_nSlvLeafFaces, g_nSlvLeafFaces * 4);
    WriteColoredConsoleText("$f2%5i $f3Leaf brushes %7i$n", g_nSlvLeafBrushes, g_nSlvLeafBrushes * 4);
    WriteColoredConsoleText("$f2%5i $f3Grid points  %7i$n", g_nSlvGridPoints, g_nSlvGridPoints * 8);
    WriteColoredConsoleText("$f2%7i $f3 Light data  $n", g_nSlvLightingBytes);
    WriteColoredConsoleText("$f2%7i $f3 Lightstyle data$n", g_nSlvLightStyleBytes);
    WriteColoredConsoleText("$f2%7i $f3 Vis data    $n", g_nSlvVisibilityBytes);
#else
    WriteColoredConsoleText("$f2%5i $f3models       %7i$n", g_nSlvModels, g_nSlvModels * 56);
    WriteColoredConsoleText("$f2%5i $f3brushes      %7i$n", g_nSlvBrushes, g_nSlvBrushes * 12);
    WriteColoredConsoleText("$f2%5i $f3brushsides   %7i$n", g_nSlvBrushSides, g_nSlvBrushSides * 8);
    WriteColoredConsoleText("$f2%5i $f3planes       %7i$n", g_nSlvPlanes, g_nSlvPlanes * 20);
    WriteColoredConsoleText("$f2%5i $f3fogs         %7i$n", g_nSlvFogs, g_nSlvFogs * 72);
    WriteColoredConsoleText("$f2%5i $f3texinfo      %7i$n", g_nSlvTexInfos, g_nSlvTexInfos * 76);
    WriteColoredConsoleText("$f2%5i $f3objdata      %7i$n", g_nMapObjects, g_nSlvObjectTextBytes);
    WriteColoredConsoleText("$f2%5i $f3vertexes     %7i$n", g_nSlvVertexes, g_nSlvVertexes * 44);
    WriteColoredConsoleText("$f2%5i $f3indexes      %7i$n", g_nSlvIndexes, g_nSlvIndexes * 4);
    WriteColoredConsoleText("$f2%5i $f3nodes        %7i$n", g_nSlvNodes, g_nSlvNodes * 36);
    WriteColoredConsoleText("$f2%5i $f3surfaces     %7i$n", g_nSlvSurfaces, g_nSlvSurfaces * 136);
    WriteColoredConsoleText("$f2%5i $f3leafs        %7i$n", g_nSlvLeaves, g_nSlvLeaves * 48);
    WriteColoredConsoleText("$f2%5i $f3leaffaces    %7i$n", g_nSlvLeafFaces, g_nSlvLeafFaces * 4);
    WriteColoredConsoleText("$f2%5i $f3leafbrushes  %7i$n", g_nSlvLeafBrushes, g_nSlvLeafBrushes * 4);
    WriteColoredConsoleText("$f2%5i $f3gridpoints   %7i$n", g_nSlvGridPoints, g_nSlvGridPoints * 8);
    WriteColoredConsoleText("$f2%7i $f3 lightdata  $n", g_nSlvLightingBytes);
    WriteColoredConsoleText("$f2%7i $f3 lightstyledata$n", g_nSlvLightStyleBytes);
    WriteColoredConsoleText("$f2%7i $f3 visdata    $n", g_nSlvVisibilityBytes);
#endif
}

static inline void StripTrailingObjectSpace(char* s) {
    char* end = s + strlen(s) - 1;
    while (end >= s && *end <= 32) {
        *end = 0;
        end--;
    }
}

MapKeyValue* ParseObjectKeyValue() {
    MapKeyValue* pair = (MapKeyValue*)AllocateCompilerMemory(sizeof(MapKeyValue));
    memset(pair, 0, sizeof(MapKeyValue));
    if (strlen(g_szScriptToken) >= 31) AbortCompiler("ParseEpar: token too long");
    pair->pKey = DuplicateCompilerString(g_szScriptToken);
    ReadScriptToken(0);
    if (strlen(g_szScriptToken) >= 1023) AbortCompiler("ParseEpar: token too long");
    pair->pValue = DuplicateCompilerString(g_szScriptToken);
    StripTrailingObjectSpace(pair->pKey);
    StripTrailingObjectSpace(pair->pValue);
    return pair;
}

void SetObjectKeyValue(MapObject* object, const char* key, const char* value) {
    MapKeyValue* pair;
    for (pair = object->pProperties; pair; pair = pair->pNext) {
        if (!strcmp(pair->pKey, key)) {
            FreeCompilerMemory(pair->pValue);
            pair->pValue = DuplicateCompilerString(value);
            return;
        }
    }
    pair = (MapKeyValue*)AllocateCompilerMemory(sizeof(MapKeyValue));
    pair->pNext = object->pProperties;
    object->pProperties = pair;
    pair->pKey = DuplicateCompilerString(key);
    pair->pValue = DuplicateCompilerString(value);
}

char* GetObjectString(MapObject* object, const char* key) {
    for (MapKeyValue* pair = object->pProperties; pair; pair = pair->pNext)
        if (!strcmp(pair->pKey, key)) return pair->pValue;
    return g_emptyObjectString;
}

double GetObjectNumber(MapObject* object, const char* key) {
    return ConvertStringToDouble(GetObjectString(object, key));
}

void GetObjectVector(MapObject* object, const char* key, float* out) {
    char* text = GetObjectString(object, key);
    double x, y, z;
    x = y = z = 0;
    ScanFormattedString(text, "%lf %lf %lf", &x, &y, &z);
    out[0] = x;
    out[1] = y;
    out[2] = z;
}

void ParseSlvObjectText() {
    g_nMapObjects = 0;
    OpenMemoryScript(g_aSlvObjectText, g_nSlvObjectTextBytes);
    while (1) {
        if (!ReadScriptToken(1))
            return;
        if (strcmp(g_szScriptToken, "{"))
            AbortCompiler("ParseObject: { not found");
        if (g_nMapObjects == 2048)
            AbortCompiler("bsp_num_objects == MAX_MAP_OBJECTS");
        MapObject* obj = &g_aMapObjects[g_nMapObjects];
        g_nMapObjects++;
        do {
            if (!ReadScriptToken(1))
                AbortCompiler("ParseObject: EOF without closing brace");
            if (!strcmp(g_szScriptToken, "}"))
                break;
            MapKeyValue* pair = ParseObjectKeyValue();
            pair->pNext = obj->pProperties;
            obj->pProperties = pair;
        } while (1);
    }
}

void SerializeSlvObjectText() {
    char line[2048];
    char key[1024];
    char value[1024];
    char* out = g_aSlvObjectText;
    out[0] = 0;
    for (int i = 0; i < g_nMapObjects; i++) {
        if (!g_aMapObjects[i].pProperties)
            continue;
        strcat(out, "{\n");
        out += 2;
        for (MapKeyValue* pair = g_aMapObjects[i].pProperties; pair; pair = pair->pNext) {
            strcpy(key, pair->pKey);
            StripTrailingObjectSpace(key);
            strcpy(value, pair->pValue);
            StripTrailingObjectSpace(value);
            sprintf(line, "\"%s\" \"%s\"\n", key, value);
            strcat(out, line);
            out += strlen(line);
        }
        strcat(out, "}\n");
        out += 2;
        if (out > &g_aSlvObjectText[0x40000])
            AbortCompiler("Object text too long");
    }
    g_nSlvObjectTextBytes = (int)(out - g_aSlvObjectText) + 1;
}

#ifdef SHINEMAP_V51
extern int CompareStringsIgnoreCase(const char*, const char*);
extern int g_nMapObjects;
extern MapObject g_aMapObjects[];

#pragma inline_depth(0)
MapObject* FindObjectByTargetName(const char* targetName) {
    for (int i = 0; i < g_nMapObjects; i++) {
        char* name = GetObjectString(&g_aMapObjects[i], "targetname");
        if (!CompareStringsIgnoreCase(name, targetName)) return &g_aMapObjects[i];
    }
    return 0;
}
#pragma inline_depth()
#endif
}

#include "../ShineMap/slv_surface.h"
#include "../ShineMap/lighting_vectors.inl"

struct BakeTraceResult { float transmission[3], hit[3], fraction; int blocked; };
struct BakeTraceScratch;
struct SkyBound { int pad; float mins[3], maxs[3]; };
struct BakeLight {
    BakeLight* next;
    int kind;
    int pad08;
    float origin[3];
    float axis[3];
    int pad24;
    int linear;
    int intensity;
    int style;
    float color[3];
    float coneSlope;
    unsigned char tail[0x14];
};

extern "C" {
extern MapObject g_aMapObjects[];
extern MapDrawVertex g_aSlvVertexes[];
extern float g_aBakeAmbient[3];
extern int g_nGridPoints, g_nSlvSurfaces, g_nPointLights, g_nAreaLights;
extern int g_aGridDimensions[3], g_nVisibleSamples, g_nOccludedSamples;
extern int g_nMaxLightStyle, g_bNoGridLighting;
extern int g_nSkyBounds, g_nWorkerThreads, g_nMissedSkyTraces;
extern float g_aBakeSunDirection[3], g_aBakeSunColor[3];
extern SkyBound g_aSkyBounds[];
extern int g_nMapObjects;
extern float g_flPointLightScale;
extern BakeLight* g_aLightsByStyle[];

extern void TraceLightingSegment(float*, float*, BakeTraceResult*, int, BakeTraceScratch*);
extern void EvaluateSurfaceLighting(float*, float*, float*, int, BakeTraceScratch*);
extern void FreeBakeMesh(BakeMesh*);
extern void ComputeLightGridBounds();
extern char* GetObjectString(MapObject*, const char*);
extern void GetObjectVector(MapObject*, const char*, float*);
extern double GetObjectNumber(MapObject*, const char*);
extern int CompareStringPrefixIgnoreCase(const char*, const char*, int);
extern int strcmp(const char*, const char*);
#pragma intrinsic(strcmp)
extern int ScanFormattedString(const char*, const char*, ...);
extern float NormalizeRgbByPeak(float*, float*);
extern void PrintCompilerWarning(const char*, ...);
extern void PrintVerboseMessage(const char*, ...);
extern void PrintCompilerMessage(const char*, ...);
extern void DispatchIndexedJobs(int, int, void(*)(int), const char*);
extern void TraceWorldGridPoint(int);
extern void TraceSurfaceLightmap(int);

void SampleSunThroughSky(float* point, BakeTraceScratch* scratch, float* rgb) {
    float end[3];
    BakeTraceResult result;
    if (!g_nSkyBounds) {
        rgb[0] = rgb[1] = rgb[2] = 0;
        return;
    }
    end[0] = point[0] + g_aBakeSunDirection[0] * 8192.0;
    end[1] = point[1] + g_aBakeSunDirection[1] * 8192.0;
    end[2] = point[2] + g_aBakeSunDirection[2] * 8192.0;
    TraceLightingSegment(point, end, &result, 1, scratch);
    for (int i = 0; i < g_nSkyBounds; i++) {
        SkyBound* sky = &g_aSkyBounds[i];
        if (result.hit[0] >= sky->mins[0] && result.hit[0] <= sky->maxs[0] &&
            result.hit[1] >= sky->mins[1] && result.hit[1] <= sky->maxs[1] &&
            result.hit[2] >= sky->mins[2] && result.hit[2] <= sky->maxs[2]) {
            TraceLightingSegment(point, result.hit, &result, 1, scratch);
            rgb[0] = g_aBakeSunColor[0] * result.transmission[0];
            rgb[1] = g_aBakeSunColor[1] * result.transmission[1];
            rgb[2] = g_aBakeSunColor[2] * result.transmission[2];
            return;
        }
    }
    if (g_nWorkerThreads == 1) g_nMissedSkyTraces++;
    rgb[0] = rgb[1] = rgb[2] = 0;
}

#ifndef SHINEMAP_V51
void CreateObjectLights() {
    for (int i = 0; i < g_nMapObjects; i++) {
        MapObject* obj = &g_aMapObjects[i];
        char* cls = GetObjectString(obj, "classname");
        if (CompareStringPrefixIgnoreCase(cls, "light", 5)) continue;
        g_nPointLights++;
        BakeLight* light = (BakeLight*)AllocateCompilerMemory(0x58);
        int flags = (int)GetObjectNumber(obj, "spawnflags");
        if (flags & 8) light->linear = 1;
        GetObjectVector(obj, "origin", light->origin);
        light->style = (int)GetObjectNumber(obj, "_style");
        if (!light->style) light->style = (int)GetObjectNumber(obj, "style");
        if (light->style < 0) light->style = 0;
        light->next = g_aLightsByStyle[light->style];
        g_aLightsByStyle[light->style] = light;
        if (light->style > g_nMaxLightStyle) g_nMaxLightStyle = light->style;
        float intensity = (float)GetObjectNumber(obj, "light");
        if (!intensity) intensity = (float)GetObjectNumber(obj, "_light");
        if (!intensity) intensity = 300.0f;
        char* color = GetObjectString(obj, "_color");
        if (color && color[0]) {
            ScanFormattedString(color, "%f %f %f", &light->color[0], &light->color[1], &light->color[2]);
            NormalizeRgbByPeak(light->color, light->color);
        } else {
            light->color[0] = light->color[1] = light->color[2] = 1.0f;
        }
        light->intensity = (int)(intensity * g_flPointLightScale);
        light->kind = 0;
        char* target = GetObjectString(obj, "target");
        if (target[0]) {
            MapObject* tgt = 0;
            for (int j = 0; j < g_nMapObjects; j++) {
                char* tname = GetObjectString(&g_aMapObjects[j], "targetname");
                if (!strcmp(tname, target)) { tgt = &g_aMapObjects[j]; break; }
            }
            if (!tgt) {
                PrintCompilerWarning("WARNING: light at (%i %i %i) has missing target\n",
                                     (int)light->origin[0], (int)light->origin[1], (int)light->origin[2]);
            } else {
                float dest[3];
                GetObjectVector(tgt, "origin", dest);
                light->axis[0] = dest[0] - light->origin[0];
                light->axis[1] = dest[1] - light->origin[1];
                light->axis[2] = dest[2] - light->origin[2];
                float dist = NormalizeLightingVector(light->axis, light->axis);
                float radius = (float)GetObjectNumber(obj, "radius");
                if (!radius) radius = 64.0f;
                if (!dist) dist = 64.0f;
                light->kind = 2;
                light->coneSlope = (radius + 16.0f) / dist;
            }
        }
    }
}

void BakeSurfaceVertexColors(SlvDiskSurface* surface, int trace, BakeTraceScratch* scratch) {
    for (int i = 0; i < surface->vertexCount; i++) {
        float rgb[3];
        EvaluateSurfaceLighting(g_aSlvVertexes[surface->firstVertex + i].position,
                                g_aSlvVertexes[surface->firstVertex + i].normal,
                                rgb, trace, scratch);
        float max = rgb[0];
        if (rgb[1] > max) max = rgb[1];
        if (rgb[2] > max) max = rgb[2];
        if (max > 255.0f) {
            max = 255.0f / max;
            rgb[0] *= max;
            rgb[1] *= max;
            rgb[2] *= max;
        }
        for (int j = 0; j < 3; j++) {
            if (rgb[j] > 255.0f) rgb[j] = 255.0f;
            g_aSlvVertexes[surface->firstVertex + i].color[j] = (unsigned char)rgb[j];
        }
        g_aSlvVertexes[surface->firstVertex + i].color[3] = 255;
    }
}

BakeMesh* ResamplePatchLightingRows(BakeMesh* source) {
    BakeMesh* out = (BakeMesh*)AllocateCompilerMemory(sizeof(BakeMesh));
    out->width = source->width * 2;
    out->height = source->height;
    out->vertices = (MapDrawVertex*)AllocateCompilerMemory(out->width * out->height * sizeof(MapDrawVertex));
    for (int y = 0; y < source->height; y++) {
        out->vertices[y * out->width] = source->vertices[y * source->width];
        out->vertices[(y + 1) * out->width - 1] = source->vertices[(y + 1) * source->width - 1];
        for (int x = 1; x < out->width - 1; x += 2) {
            MapDrawVertex* src = &source->vertices[y * source->width + (x >> 1)];
            MapDrawVertex* dst = &out->vertices[y * out->width + x];
            dst[0].position[0] = src[0].position[0] * 0.75 + src[1].position[0] * 0.25;
            dst[0].position[1] = src[0].position[1] * 0.75 + src[1].position[1] * 0.25;
            dst[0].position[2] = src[0].position[2] * 0.75 + src[1].position[2] * 0.25;
            dst[0].normal[0] = src[0].normal[0] * 0.75 + src[1].normal[0] * 0.25;
            dst[0].normal[1] = src[0].normal[1] * 0.75 + src[1].normal[1] * 0.25;
            dst[0].normal[2] = src[0].normal[2] * 0.75 + src[1].normal[2] * 0.25;
            NormalizeLightingVector(dst[0].normal, dst[0].normal);
            dst[1].position[0] = src[0].position[0] * 0.25 + src[1].position[0] * 0.75;
            dst[1].position[1] = src[0].position[1] * 0.25 + src[1].position[1] * 0.75;
            dst[1].position[2] = src[0].position[2] * 0.25 + src[1].position[2] * 0.75;
            dst[1].normal[0] = src[0].normal[0] * 0.25 + src[1].normal[0] * 0.75;
            dst[1].normal[1] = src[0].normal[1] * 0.25 + src[1].normal[1] * 0.75;
            dst[1].normal[2] = src[0].normal[2] * 0.25 + src[1].normal[2] * 0.75;
            NormalizeLightingVector(dst[1].normal, dst[1].normal);
        }
    }
    FreeBakeMesh(source);
    return out;
}
#endif

extern void CreateObjectLights();

void BakeWorldLighting() {
    ComputeLightGridBounds();
    GetObjectVector(&g_aMapObjects[0], "_color", g_aBakeAmbient);
    float ambient = (float)GetObjectNumber(&g_aMapObjects[0], "ambient");
    g_aBakeAmbient[0] *= ambient;
    g_aBakeAmbient[1] *= ambient;
    g_aBakeAmbient[2] *= ambient;
#ifdef SHINEMAP_V51
    CreateObjectLights();
    PrintCompilerMessage("\n");
    PrintCompilerMessage("Ambient light: (%d %d %d)\n", (int)g_aBakeAmbient[0], (int)g_aBakeAmbient[1], (int)g_aBakeAmbient[2]);
    PrintCompilerMessage("Max light style number: %d\n", g_nMaxLightStyle);
    if (!g_bNoGridLighting) {
        PrintVerboseMessage("----- TraceWorldGrids -----\n");
        PrintCompilerMessage("%i x %i x %i = %i grid points\n", g_aGridDimensions[0], g_aGridDimensions[1], g_aGridDimensions[2], g_nGridPoints);
        DispatchIndexedJobs(g_nGridPoints, 1, TraceWorldGridPoint, "TraceWorldGridPoints");
    }
    PrintVerboseMessage("----- TraceLightmaps -----\n");
    DispatchIndexedJobs(g_nSlvSurfaces, 1, TraceSurfaceLightmap, "TraceLightmaps");
    PrintCompilerMessage("%5i Visible samples\n", g_nVisibleSamples);
    PrintCompilerMessage("%5i Occluded samples\n", g_nOccludedSamples);
#else
    PrintVerboseMessage("----- CreateLights -----\n");
    CreateObjectLights();
    PrintCompilerMessage("%i point lights\n", g_nPointLights);
    PrintCompilerMessage("%i area lights\n", g_nAreaLights);
    PrintVerboseMessage("----- TraceWorldGrids -----\n");
    DispatchIndexedJobs(g_nGridPoints, 1, TraceWorldGridPoint, "TraceWorldGridPoints");
    PrintCompilerMessage("%i x %i x %i = %i grid\n", g_aGridDimensions[0], g_aGridDimensions[1], g_aGridDimensions[2], g_nGridPoints);
    PrintVerboseMessage("----- TraceLightmaps -----\n");
    DispatchIndexedJobs(g_nSlvSurfaces, 1, TraceSurfaceLightmap, "TraceLightmaps");
    PrintCompilerMessage("%5i visible samples\n", g_nVisibleSamples);
    PrintCompilerMessage("%5i occluded samples\n", g_nOccludedSamples);
#endif
}
}

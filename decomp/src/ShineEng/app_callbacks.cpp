#include "startup.h"
#include "console_variables.h"
#include "world_collision.h"

extern CClientGame g_clientGame;
extern CLightStyle g_defaultLightStyles[];
ServerTraceResult ClientTraceWorldAndSnapshotObjects(const float*, const float*, const float*,
                                                    const float*, int, unsigned, int);

void SetLightStyleString(int style, char* spec) {
    g_clientGame.ParsePipeDelimitedFloatVectors(&g_defaultLightStyles[style], spec);
}

void CopyLightStyleEntry(int source, int dest) {
    g_clientGame.CopyFloatVectorArray(&g_defaultLightStyles[source], &g_defaultLightStyles[dest]);
}

void RendererCvarRegisterThunk(NetworkCvar* variable) {
    variable->ConsoleVariableRegister();
}

void RendererCvarUnregisterThunk(NetworkCvar* variable) {
    variable->ConsoleVariableUnlinkFromLists();
}

ServerTraceResult RendererClientTraceThunk(const float* from, const float* to,
                              const float* mins, const float* maxs, int skip, unsigned mask) {
    ServerTraceResult result;
    result = ClientTraceWorldAndSnapshotObjects(from, to, mins, maxs, skip, mask, 0);
    return result;
}

ServerTraceResult RendererWorldSweepTraceThunk(const float* from, const float* to,
                                  const float* mins, const float* maxs, int node, unsigned mask) {
    return g_worldCollision.TraceWorldAndObjectSweep(from, to, mins, maxs, node, mask);
}

void RendererWorldSetBoxHullBoundsThunk(const float* mins, const float* maxs) {
    g_worldCollision.WorldSetBoxHullBounds(mins, maxs);
}

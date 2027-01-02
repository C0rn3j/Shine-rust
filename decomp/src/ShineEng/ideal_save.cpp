#include "ideal_classes.h"
#include "factories/entity.h"
#include "startup.h"
#include "server_movement.h"
#include "path_host.h"
#include "guard.h"

extern CServer g_server;
extern CReferenceMap g_sBotWaypointGraph;
extern "C" {
static _iobuf *g_pIdealMapSaveFile, *g_pIdealMapLoadFile;
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);
__declspec(dllimport) int __cdecl fscanf(_iobuf*, const char*, ...);
__declspec(dllimport) int __cdecl fflush(_iobuf*);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
int __cdecl FileLoadAllocatedNullTerminated(char*, void**);
}

static inline void SaveObject(CIdealObject* object, _iobuf* file, char* directory) {
    if (file && object->Slot20((int)directory)) {
        fprintf(file, "{\n");
        object->WriteIfPresent(file);
        fprintf(file, "}\n");
    }
}

void CIdealWorld::SaveIdealObjectsMapFile(char* directory) {
    if (!directory) return;
    char path[1024];
    g_pRealShineApp->BuildPath("IObjects.map", directory, path);
    g_pIdealMapSaveFile = fopen(path, "w");
    if (!g_pIdealMapSaveFile) return;
    for (int i = 0; i < objectCount; ++i) {
        CIdealObject* obj = objects[i];
        if (obj && !obj->deleted) SaveObject(obj, g_pIdealMapSaveFile, directory);
    }
    for (i = 0; i < secondaryCount; ++i) {
        CIdealObject* obj = secondary[i];
        if (obj && !obj->deleted) SaveObject(obj, g_pIdealMapSaveFile, directory);
    }
    fflush(g_pIdealMapSaveFile);
    fclose(g_pIdealMapSaveFile);
    g_pRealShineApp->BuildPath("IdealAIWorld.sve", directory, path);
    g_pIdealMapSaveFile = fopen(path, "w");
    if (!g_pIdealMapSaveFile) return;
    if (aiFile) fprintf(g_pIdealMapSaveFile, "%s\n", aiFile);
    else fprintf(g_pIdealMapSaveFile, "\n", aiFile);
    fprintf(g_pIdealMapSaveFile, "%i\n", owner->uniqueId);
    fprintf(g_pIdealMapSaveFile, "%i\n", field04);
    fprintf(g_pIdealMapSaveFile, "%.3f\n", standingChecks.time);
    fprintf(g_pIdealMapSaveFile, "%i\n", standingChecks.count);
    for (i = 0; i < StandingChecks::Capacity; ++i) {
        if (standingChecks.nodes[i])
            fprintf(g_pIdealMapSaveFile, "%i %i\n", standingChecks.nodes[i]->number, standingChecks.results[i]);
        else
            fprintf(g_pIdealMapSaveFile, "-1 0\n");
    }
    fprintf(g_pIdealMapSaveFile, "%i\n", traceLines);
    fprintf(g_pIdealMapSaveFile, "%i\n", tracePage);
    fprintf(g_pIdealMapSaveFile, "%i\n", lastThinkPass);
    fprintf(g_pIdealMapSaveFile, "%i\n", framesSinceHeader);
    fprintf(g_pIdealMapSaveFile, "%i\n", debugFrame);
    fprintf(g_pIdealMapSaveFile, "%i\n", searchExpansions);
    fprintf(g_pIdealMapSaveFile, "%i\n", landingGeneration);
    fprintf(g_pIdealMapSaveFile, "%.2f\n", landingVelocity);
#define SAVE_FLAG(bit, sep) \
    if (motionFlags & bit) fprintf(g_pIdealMapSaveFile, "1" sep); \
    else fprintf(g_pIdealMapSaveFile, "0" sep)
    SAVE_FLAG(1, " ");
    SAVE_FLAG(2, " ");
    SAVE_FLAG(4, " ");
    SAVE_FLAG(8, " ");
    SAVE_FLAG(16, "\n");
#undef SAVE_FLAG
    if (predictedWaypoint) fprintf(g_pIdealMapSaveFile, "%i\n", predictedWaypoint->number);
    else fprintf(g_pIdealMapSaveFile, "-1\n");
    fprintf(g_pIdealMapSaveFile, "%f %f %f\n", aimTarget[0], aimTarget[1], aimTarget[2]);
    fprintf(g_pIdealMapSaveFile, "%f %f %f\n", evasionTarget[0], evasionTarget[1], evasionTarget[2]);
    fprintf(g_pIdealMapSaveFile, "%i %i\n", actionButtons, allowedButtons);
    if (mainObjective) fprintf(g_pIdealMapSaveFile, "%i\n", mainObjective->id);
    else fprintf(g_pIdealMapSaveFile, "-1\n");
    fprintf(g_pIdealMapSaveFile, "%f\n", fovExtension);
    fprintf(g_pIdealMapSaveFile, "%i\n", awaitedEvent);
    fprintf(g_pIdealMapSaveFile, "%f\n", channelCapacity);
    fprintf(g_pIdealMapSaveFile, "%i\n", nextObjectId);
    eventHeap.Save(directory);
    fflush(g_pIdealMapSaveFile);
    fclose(g_pIdealMapSaveFile);
}

void CIdealWorld::LoadIdealObjectsMapFile(char* directory) {
    if (!directory) return;
    InitializeBotIdealWorldSession();
    char path[512], filename[512];
    g_pRealShineApp->BuildPath("IObjects.map", directory, path);
    void* data = 0;
    int size = FileLoadAllocatedNullTerminated(path, &data);
    if (data) {
        if (size) SpawnIdealObjectFromKeyValues((char*)data, (int)directory);
        if (data) g_pMemoryAllocator->Free(data);
    }
    g_pRealShineApp->BuildPath("IdealAIWorld.sve", directory, path);
    g_pIdealMapLoadFile = fopen(path, "r");
    if (!g_pIdealMapLoadFile) return;
    fscanf(g_pIdealMapLoadFile, "%s\n", filename);
    if (filename[0]) aiFile = g_idealFallbackPool.InternStringAndDecodeNewlines(filename);
    else {
        g_pEngineHost->PrintFormatted(3, "Error? Save file may be corrupted: no AI file name in %s\n", path);
        aiFile = 0;
    }
    int value, result;
    fscanf(g_pIdealMapLoadFile, "%i\n", &value);
    if (g_server.ServerFindLiveObjectById(value) != owner)
        g_pEngineHost->PrintFormatted(3, "Error in save file %s\n", path);
    fscanf(g_pIdealMapLoadFile, "%i\n", &field04);
    fscanf(g_pIdealMapLoadFile, "%f\n", &standingChecks.time);
    fscanf(g_pIdealMapLoadFile, "%i\n", &standingChecks.count);
    for (int i = 0; i < StandingChecks::Capacity; ++i) {
        fscanf(g_pIdealMapLoadFile, "%i %i\n", &value, &result);
        if (value >= 0 && value < g_sBotWaypointGraph.nodeCount)
            standingChecks.nodes[i] = g_sBotWaypointGraph.nodes[value];
        else
            standingChecks.nodes[i] = 0;
        standingChecks.results[i] = result != 0;
    }
    fscanf(g_pIdealMapLoadFile, "%i\n", &traceLines);
    fscanf(g_pIdealMapLoadFile, "%i\n", &tracePage);
    fscanf(g_pIdealMapLoadFile, "%i\n", &value);
    lastThinkPass = (short)value;
    fscanf(g_pIdealMapLoadFile, "%i\n", &framesSinceHeader);
    fscanf(g_pIdealMapLoadFile, "%i\n", &debugFrame);
    fscanf(g_pIdealMapLoadFile, "%i\n", &searchExpansions);
    fscanf(g_pIdealMapLoadFile, "%i\n", &landingGeneration);
    fscanf(g_pIdealMapLoadFile, "%f\n", &landingVelocity);
#define LOAD_FLAG(bit) \
    fscanf(g_pIdealMapLoadFile, "%i\n", &value); \
    if (value) motionFlags |= bit; else motionFlags &= ~bit
    LOAD_FLAG(1);
    LOAD_FLAG(2);
    LOAD_FLAG(4);
    LOAD_FLAG(8);
    LOAD_FLAG(16);
#undef LOAD_FLAG
    fscanf(g_pIdealMapLoadFile, "%i\n", &value);
    if (value >= 0 && value < g_sBotWaypointGraph.nodeCount)
        predictedWaypoint = g_sBotWaypointGraph.nodes[value];
    else
        predictedWaypoint = 0;
    fscanf(g_pIdealMapLoadFile, "%f %f %f\n", &aimTarget[0], &aimTarget[1], &aimTarget[2]);
    fscanf(g_pIdealMapLoadFile, "%f %f %f\n", &evasionTarget[0], &evasionTarget[1], &evasionTarget[2]);
    fscanf(g_pIdealMapLoadFile, "%i %i\n", &actionButtons, &allowedButtons);
    fscanf(g_pIdealMapLoadFile, "%i\n", &value);
    mainObjective = (CIdealObjective*)FindIdealObjectByUniqueId(value);
    fscanf(g_pIdealMapLoadFile, "%f\n", &fovExtension);
    fscanf(g_pIdealMapLoadFile, "%i\n", &awaitedEvent);
    fscanf(g_pIdealMapLoadFile, "%f\n", &channelCapacity);
    fscanf(g_pIdealMapLoadFile, "%i\n", &nextObjectId);
    eventHeap.Load(directory);
    fclose(g_pIdealMapLoadFile);
}

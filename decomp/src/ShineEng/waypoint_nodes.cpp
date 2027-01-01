#include "bot_path.h"
#include "factories/server_objects.h"
#include "server_movement.h"
#include "guard.h"
#include "static_arrays.h"
#include "bot_movement.h"
#include "waypoint_types.h"

extern "C" {
__declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);
__declspec(dllimport) int __cdecl sscanf(const char*, const char*, ...);
__declspec(dllimport) int __cdecl atoi(const char*);
__declspec(dllimport) double __cdecl atof(const char*);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
double __cdecl fabs(double);
extern unsigned g_dwWaypointDebugDumpFlags;
extern int g_nWaypointFixupDebugLine;
extern int g_nServer_max_clients, g_nNum_server_entities;
extern CEntity** g_ppServer_entities;
extern unsigned char g_byFastRandIndex;
extern float g_aFastRandTable256[];
void* __cdecl memset(void*, int, unsigned);
extern unsigned g_aFastSqrtMantissaTable[];
}

int IdealCountLeadingScriptWhitespace(char*);
int IdealSkipScriptTokenAndWhitespace(char*);
bool TraceNavigationStepBetweenPoints(float*, float*, int, char, char);
bool TraceNavigationStepAndSlope(float*, float*, float*);
int CheckGroundTraceWorldAndObjects(float*);
int CheckGroundTraceObjectsOnly(float*);
int CheckWaypointClearanceRadius(float*, float*);

#define CopyPoint(dest, src)                          \
    {                                                 \
        dest[0] = src[0];                             \
        dest[1] = src[1];                             \
        dest[2] = src[2];                             \
    }

// VC6 keeps different temporaries for the in-place and by-value forms of
// the mantissa lookup. The sampler and dense merge use the in-place form.
static inline unsigned WaypointRootBits(unsigned bits) {
    return g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
}

union WaypointLength {
    float value;
    unsigned bits;
    float Root() {
        if (!bits) return 0;
        bits = WaypointRootBits(bits);
        return value;
    }
};

static inline float WaypointSqrt(float value) {
    unsigned bits = *(unsigned*)&value;
    if (!bits) return 0;
    bits = WaypointRootBits(bits);
    return *(float*)&bits;
}

template<class T> inline WaypointArray<T>::~WaypointArray() {
    if (data) {
        g_pMemoryAllocator->Free(data);
        data = 0;
    }
    count = capacity = 0;
}

template<class T> inline void WaypointArray<T>::Add(T item) {
    int index = count++;
    if (count > capacity) {
        capacity = count + (count >> 2) + 32;
        T* old = data;
        unsigned size = capacity * sizeof(T);
        data = (T*)g_pMemoryAllocator->Reallocate(old, size, (unsigned)"TArray");
    }
    data[index] = item;
}

// 10107300 reads three coordinates from the argument.
CWaypointNode::CWaypointNode(const float* pos) {
    gridNext = 0;
    backlinkCount = 0;
    memset(backlinks, 0, sizeof(backlinks));
    memset(linkFlags, 0, sizeof(linkFlags));
    memset(linkData, 0, sizeof(linkData));
    memset(reverseData, 0, sizeof(reverseData));
    contents = 0;
    nodeCost = 0;
    pathCost = 0;
    linkCount = 0;
    frameCount = 0;
    coverOrDuel = 0;
    hasWater = 0;
    navFlags = 0;
    waterLevel = 0;
    candidateNext = 0;
    triggerCount = 0;
    for (int i = 0; i < 4; ++i) triggers[i] = 0;
    triggerClass0 = triggerClass1 = triggerClass2 = triggerClass3 = 0;
    triggerNumber0 = triggerNumber1 = triggerNumber2 = triggerNumber3 = 0;
    radius = 0;
    maxZOffset = 0;
    minZOffset = 0;
    ladderDir[0] = ladderDir[1] = ladderDir[2] = 0;
    groundClass = 0;
    groundEntityNumber = -1;
    groundTarget = 0;
    attachment.link.Reset();
    attachment.kind = 1;
    angles[0] = angles[1] = angles[2] = 0;
    cargoOrigin[0] = cargoOrigin[1] = cargoOrigin[2] = 0;
    cargoAngles[0] = cargoAngles[1] = cargoAngles[2] = 0;
    cluster = 0;
    field114 = 0;
    groundObject = 0;
    CopyPoint(origin, pos);
    field118 = 0;
    maxLinkDistance = 0;
    neighborCount = 0;
    envPointCount = 0;
    poiType = BotMovement::DefaultWaypoint;
    parentPoi = 0;
    searchDepth = 0;
}

CWaypointNode::CWaypointNode() {
    gridNext = 0;
    backlinkCount = 0;
    memset(backlinks, 0, sizeof(backlinks));
    memset(linkFlags, 0, sizeof(linkFlags));
    memset(linkData, 0, sizeof(linkData));
    memset(reverseData, 0, sizeof(reverseData));
    contents = 0;
    nodeCost = 0;
    pathCost = 0;
    linkCount = 0;
    frameCount = 0;
    coverOrDuel = 0;
    hasWater = 0;
    navFlags = 0;
    waterLevel = 0;
    candidateNext = 0;
    triggerCount = 0;
    for (int i = 0; i < 4; ++i) triggers[i] = 0;
    triggerClass0 = triggerClass1 = triggerClass2 = triggerClass3 = 0;
    triggerNumber0 = triggerNumber1 = triggerNumber2 = triggerNumber3 = 0;
    radius = 0;
    maxZOffset = 0;
    minZOffset = 0;
    ladderDir[0] = ladderDir[1] = ladderDir[2] = 0;
    groundClass = 0;
    groundEntityNumber = -1;
    groundTarget = 0;
    attachment.link.Reset();
    attachment.kind = 1;
    angles[0] = angles[1] = angles[2] = 0;
    cargoOrigin[0] = cargoOrigin[1] = cargoOrigin[2] = 0;
    cargoAngles[0] = cargoAngles[1] = cargoAngles[2] = 0;
    cluster = 0;
    field114 = 0;
    groundObject = 0;
    origin[0] = origin[1] = origin[2] = 0;
    field118 = 0;
    maxLinkDistance = 0;
    neighborCount = 0;
    envPointCount = 0;
    poiType = BotMovement::DefaultWaypoint;
    parentPoi = 0;
    searchDepth = 0;
}

CWaypointNode::~CWaypointNode() {
    attachment.link.Unlink();
}

static inline bool Within3D(const float* pos, const float* point, float range) {
    float x = pos[0] - point[0];
    if (fabs(x) > range) return false;
    float y = pos[1] - point[1];
    if (fabs(y) > range) return false;
    float z = pos[2] - point[2];
    if (fabs(z) > range) return false;
    return x * x + y * y + z * z <= range * range;
}
bool CWaypointNode::CheckPointNearWaypointCluster(float* pos, float range) {
    for (int i = 0; i < envPointCount; ++i) {
        if (Within3D(pos, envPoints[i], range)) return true;
    }
    return false;
}

bool CWaypointNode::ReconstructWaypointPathDescriptors(CNavPathState* path) {
    if (!path) return false;
    if (!searchHops) {
        path->count = 1;
        path->cursor = 0;
        for (int i = 0; i < 64; ++i) {
            float draw = g_aFastRandTable256[g_byFastRandIndex++];
            path->targets[i].subIndex = (unsigned char)(envPointCount * draw);
            path->targets[i].node = this;
        }
        path->startWait = 0;
        path->wait = 0;
        return true;
    } else {
        path->count = searchDepth;
        CWaypointNode* node = this;
        while (node) {
            path->targets[node->searchDepth].node = node;
            float draw = g_aFastRandTable256[g_byFastRandIndex++];
            path->targets[node->searchDepth].subIndex = (unsigned char)(node->envPointCount * draw);
            path->targets[node->searchDepth].type = CHANGE_BY_RPOINT;
            path->targets[node->searchDepth].flags = 0;
            if (!node->predecessor && node->searchDepth) return false;
            node = node->predecessor;
        }
    }
    path->startWait = 0;
    path->wait = 0;
    return true;
}

void CWaypointNode::MarkBlockedWaypointEnvPoints() {
    Vector3 low = {-16, -16, -30}, high = {16, 16, 30};
    ServerTraceResult result;
    for (int i = 0; i < envPointCount; ++i) {
        if (g_sServerCollisionWorld.ServerWorldPointContents(envPoints[i]) & 1)
            envFlags[i] |= 32;
        else {
            result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(envPoints[i], low, high,
                                                                           envPoints[i], 0, 0x2010103, 0);
            if (result.startSolid) envFlags[i] |= 32;
        }
    }
}

bool CWaypointNode::CheckObjectWaypointClusterMergeable(float* pos) {
    float x = origin[0] - pos[0], y = origin[1] - pos[1];
    if (fabs(origin[2] - pos[2]) > WaypointSqrt(x * x + y * y) + 2) return false;
    Vector3 end;
    CopyPoint(end, pos);
    if (!TraceNavigationStepAgainstObjects(origin, end)) return false;
    return true;
}

bool CWaypointNode::CheckWorldWaypointClusterMergeable(float* pos, CReferenceMap* map) {
    float x = origin[0] - pos[0], y = origin[1] - pos[1];
    if (fabs(origin[2] - pos[2]) > WaypointSqrt(x * x + y * y) + 2) return false;
    Vector3 end, high, low;
    CopyPoint(end, pos);
    char ladder = 0;
    if (poiType == BotMovement::Ladder) ladder = 1;
    if (poiType != BotMovement::Ladder) {
        if (!TraceNavigationStepBetweenPoints(origin, end, 0, ladder, ladder)) return false;
    } else if (!TraceNavigationStepAndSlope(origin, end, ladderDir))
        return false;
    low[0] = pos[0] - 16;
    low[1] = pos[1] - 16;
    low[2] = pos[2] - 30;
    high[0] = pos[0] + 16;
    high[1] = pos[1] + 16;
    high[2] = pos[2] + 30;
    CEntity* trigger = map->QueryAreaAttachedEntitiesChain(low, high, 0);
    if (!triggerCount) {
        if (trigger) return false;
    }
    if (triggerCount && !trigger) return false;
    if (triggers[0] != trigger) return false;
    return true;
}

void CWaypointNode::PruneWorldWaypointsWithoutFloor() {
    if (poiType == BotMovement::Ladder) return;
    int trace[256];
    char drop[256];
    int i, j;
    for (i = 0; i < envPointCount; ++i) {
        trace[i] = CheckGroundTraceWorldAndObjects(envPoints[i]);
        int close = 0;
        for (j = 0; j < envPointCount; ++j) {
            if (i == j) continue;
            float* pos = envPoints[j];
            float x = envPoints[i][0] - pos[0];
            if (fabs(x) > 17) continue;
            float y = envPoints[i][1] - pos[1];
            if (fabs(y) > 17) continue;
            if (x * x + y * y <= 289 && ++close > 3) break;
        }
        drop[i] = 0;
        switch (trace[i]) {
        case 3:
        case 4:
            if (close > 3) drop[i] = 1;
            break;
        case 8:
        case 9:
            if (close > 3) drop[i] = 1;
        }
    }
    j = 0;
    for (i = 0; i < envPointCount; ++i) {
        if (!drop[i]) {
            CopyPoint(envPoints[j], envPoints[i]);
            ++j;
        }
    }
    envPointCount = j;
}

void CWaypointNode::PruneObjectWaypointsWithoutFloor() {
    int trace[256];
    char drop[256];
    int i, j;
    for (i = 0; i < envPointCount; ++i) {
        trace[i] = CheckGroundTraceObjectsOnly(envPoints[i]);
        int close = 0;
        for (j = 0; j < envPointCount; ++j) {
            float x = envPoints[i][0] - envPoints[j][0];
            float y = envPoints[i][1] - envPoints[j][1];
            if (x * x + y * y <= 257 && ++close > 3) break;
        }
        drop[i] = 0;
        switch (trace[i]) {
        case 3:
        case 4:
        case 8:
        case 9:
            drop[i] = 1;
        }
    }
    j = 0;
    for (i = 0; i < envPointCount; ++i) {
        if (!drop[i]) {
            CopyPoint(envPoints[j], envPoints[i]);
            ++j;
        }
    }
    envPointCount = j;
}

// The original descriptor table uses offset 0x38 for all four trigger target names.
ShineTypedFieldDescriptor g_waypointNodeFields[] = {
    {"cont_flags", 0xeb4, 0},
    {"ladder_dir", 0x74, 5},
    {"centr", 0x108, 5},
    {"radius", 0xf4, 2},
    {"maxz_off", 0x6c, 2},
    {"minz_off", 0x70, 2},
    {"classname", 0xdc, 41},
    {"num", 0xdc, 0},
    {"origin", 0xe8, 5},
    {"averagepoi", 0x19c, 5},
    {"poitype", 0xfc, 19},
    {"nofneis", 0xfd, 20},
    {"referenceneis", 0x120, 12},
    {"nofenvpoi", 0xf8, 0},
    {"groundclass", 0x80, 3},
    {"groundnum", 0x5a, 18},
    {"groundtargetname", 0x84, 3},
    {"hasabreakaway", 0x115, 19},
    {"hasawater", 0xfe, 19},
    {"waterlevel", 0x100, 2},
    {"freewatersurface", 0x30, 19},
    {"ntriggers", 0xe, 20},
    {"trigger0_class_name", 0x34, 3},
    {"trigger0num", 0x32, 18},
    {"trigger0targetname", 0x38, 3},
    {"trigger1_class_name", 0x3c, 3},
    {"trigger1num", 0x40, 18},
    {"trigger1targetname", 0x38, 3},
    {"trigger2_class_name", 0x48, 3},
    {"trigger2num", 0x42, 18},
    {"trigger2targetname", 0x38, 3},
    {"trigger3_class_name", 0x50, 3},
    {"trigger3num", 0x58, 18},
    {"trigger3targetname", 0x38, 3},
    {"cargo_origin", 0x88, 5},
    {"cargo_angles", 0x94, 5},
    {"environmentpoints0", 0x1a8, 15},
    {"environmentpoints10", 0x220, 15},
    {"environmentpoints20", 0x298, 15},
    {"environmentpoints30", 0x310, 15},
    {"environmentpoints40", 0x388, 15},
    {"environmentpoints50", 0x400, 15},
    {"environmentpoints60", 0x478, 15},
    {"environmentpoints70", 0x4f0, 15},
    {"environmentpoints80", 0x568, 15},
    {"environmentpoints90", 0x5e0, 15},
    {"environmentpoints100", 0x658, 15},
    {"environmentpoints110", 0x6d0, 15},
    {"environmentpoints120", 0x748, 15},
    {"environmentpoints130", 0x7c0, 15},
    {"environmentpoints140", 0x838, 15},
    {"environmentpoints150", 0x8b0, 15},
    {"environmentpoints160", 0x928, 15},
    {"environmentpoints170", 0x9a0, 15},
    {"environmentpoints180", 0xa18, 15},
    {"environmentpoints190", 0xa90, 15},
    {"environmentpoints200", 0xb08, 15},
    {"environmentpoints210", 0xb80, 15},
    {"environmentpoints220", 0xbf8, 15},
    {"environmentpoints230", 0xc70, 15},
    {"environmentpoints240", 0xce8, 15},
    {"environmentpoints250", 0xd60, 15},
    {"envpoiflags0", 0xda8, 16},
    {"envpoiflags10", 0xdb2, 16},
    {"envpoiflags20", 0xdbc, 16},
    {"envpoiflags30", 0xdc6, 16},
    {"envpoiflags40", 0xdd0, 16},
    {"envpoiflags50", 0xdda, 16},
    {"envpoiflags60", 0xde4, 16},
    {"envpoiflags70", 0xdee, 16},
    {"envpoiflags80", 0xdf8, 16},
    {"envpoiflags90", 0xe02, 16},
    {"envpoiflags100", 0xe0c, 16},
    {"envpoiflags110", 0xe16, 16},
    {"envpoiflags120", 0xe20, 16},
    {"envpoiflags130", 0xe2a, 16},
    {"envpoiflags140", 0xe34, 16},
    {"envpoiflags150", 0xe3e, 16},
    {"envpoiflags160", 0xe48, 16},
    {"envpoiflags170", 0xe52, 16},
    {"envpoiflags180", 0xe5c, 16},
    {"envpoiflags190", 0xe66, 16},
    {"envpoiflags200", 0xe70, 16},
    {"envpoiflags210", 0xe7a, 16},
    {"envpoiflags220", 0xe84, 16},
    {"envpoiflags230", 0xe8e, 16},
    {"envpoiflags240", 0xe98, 16},
    {"envpoiflags250", 0xea2, 16},
    {"mgmlink", 0x0, 21},
    {"mgmlink0", 0x0, 21},
    {"mgmlink1", 0x0, 21},
    {"mgmlink2", 0x0, 21},
    {"mgmlink3", 0x0, 21},
    {"mgmlink4", 0x0, 21},
    {"mgmlink5", 0x0, 21},
    {"mgmlink6", 0x0, 21},
    {"mgmlink7", 0x0, 21},
    {"mgmlink8", 0x0, 21},
    {"mgmlink9", 0x0, 21},
    {"mgmlink10", 0x0, 21},
    {"mgmlink11", 0x0, 21},
    {"mgmlink12", 0x0, 21},
    {"mgmlink13", 0x0, 21},
    {"mgmlink14", 0x0, 21},
    {"mgmlink15", 0x0, 21},
    {"mgmlink16", 0x0, 21},
    {"mgmlink17", 0x0, 21},
    {"mgmlink18", 0x0, 21},
    {"mgmlink19", 0x0, 21},
    {"mgmlink20", 0x0, 21},
    {"mgmlink21", 0x0, 21},
    {"mgmlink22", 0x0, 21},
    {"mgmlink23", 0x0, 21},
    {"mgmlink24", 0x0, 21},
    {"mgmlink25", 0x0, 21},
    {"mgmlink26", 0x0, 21},
    {"mgmlink27", 0x0, 21},
    {"mgmlink28", 0x0, 21},
    {"mgmlink29", 0x0, 21},
    {"mgmframe", 0x0, 22},
    {"mgmframe0", 0x0, 22},
    {"mgmframe1", 0x0, 22},
    {"mgmframe2", 0x0, 22},
    {"mgmframe3", 0x0, 22},
    {"mgmframe4", 0x0, 22},
    {"mgmframe5", 0x0, 22},
    {"mgmframe6", 0x0, 22},
    {"mgmframe7", 0x0, 22},
    {"mgmframe8", 0x0, 22},
    {"mgmframe9", 0x0, 22},
    {"mgmframe10", 0x0, 22},
    {"mgmframe11", 0x0, 22},
    {"mgmframe12", 0x0, 22},
    {"mgmframe13", 0x0, 22},
    {"mgmframe14", 0x0, 22},
    {"mgmframe15", 0x0, 22},
    {"mgmframe16", 0x0, 22},
    {"mgmframe17", 0x0, 22},
    {"mgmframe18", 0x0, 22},
    {"mgmframe19", 0x0, 22},
    {"mgmframe20", 0x0, 22},
    {"mgmframe21", 0x0, 22},
    {"mgmframe22", 0x0, 22},
    {"mgmframe23", 0x0, 22},
    {"mgmframe24", 0x0, 22},
    {"mgmframe25", 0x0, 22},
    {"mgmframe26", 0x0, 22},
    {"mgmframe27", 0x0, 22},
    {"mgmframe28", 0x0, 22},
    {"mgmframe29", 0x0, 22},
    {"mgmframe30", 0x0, 22},
    {"mgmframe31", 0x0, 22},
    {"mgmframe32", 0x0, 22},
    {"mgmframe33", 0x0, 22},
    {"mgmframe34", 0x0, 22},
    {"mgmframe35", 0x0, 22},
    {"mgmframe36", 0x0, 22},
    {"nmgmlinks", 0xc, 20},
    {"nmgmframes", 0xd, 20},
    {"targetname", 0x0, 41},
    {"light", 0x0, 41},
    {0, 0x0, 41},
};

int CWaypointNode::ParseKeyValue(char* key, char* value) {
    return ParseWaypointNodeField(key, value, g_waypointNodeFields);
}

#define FIELD(T) ((T*)((char*)this + field->offset))

int CWaypointNode::ParseWaypointNodeField(char* key, char* value, ShineTypedFieldDescriptor* table) {
    if (!*key) return -2;
    ShineTypedFieldDescriptor* field;
    for (field = table; field->name; ++field)
        if (!_stricmp(field->name, key)) goto found;
    return -1;
found:
    char text[128];
    Vector3 vector;
    int number = 0;
    float scalar = 0, x = 0, y = 0, z = 0;
    int i, pos;
    switch (field->type) {
    case 3:
        *FIELD(char*) = g_idealFallbackPool.InternStringAndDecodeNewlines(value);
        break;
    case 5:
        sscanf(value, "%f %f %f", &vector[0], &vector[1], &vector[2]);
        FIELD(float)[0] = vector[0];
        FIELD(float)[1] = vector[1];
        FIELD(float)[2] = vector[2];
        break;
    case 0:
        *FIELD(int) = atoi(value);
        break;
    case 2:
        *FIELD(float) = (float)atof(value);
        break;
    case 8: {
        float angle = (float)atof(value);
        FIELD(float)[0] = 0;
        FIELD(float)[1] = angle;
        FIELD(float)[2] = 0;
        break;
    }
    case 12:
        number = 0;
        i = 0;
        pos = IdealCountLeadingScriptWhitespace(value);
        while (sscanf(value + pos, "%i", &number) != -1) {
            FIELD(int)[i++] = number;
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
        }
        break;
    case 13:
        scalar = 0;
        i = 0;
        pos = IdealCountLeadingScriptWhitespace(value);
        while (sscanf(value + pos, "%f", &scalar) != -1) {
            FIELD(float)[i++] = scalar;
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
        }
        break;
    case 14:
        text[0] = 0;
        i = 0;
        pos = IdealCountLeadingScriptWhitespace(value);
        while (sscanf(value + pos, "%s", text) != -1) {
            FIELD(char*)[i++] = g_idealFallbackPool.InternStringAndDecodeNewlines(text);
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
        }
        break;
    case 15:
        x = 0;
        y = 0;
        z = 0;
        i = 0;
        pos = IdealCountLeadingScriptWhitespace(value);
        while (sscanf(value + pos, "%f %f %f", &x, &y, &z) != -1) {
            FIELD(float)[i++] = x;
            FIELD(float)[i++] = y;
            FIELD(float)[i++] = z;
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
        }
        break;
    case 16:
        number = 0;
        i = 0;
        pos = IdealCountLeadingScriptWhitespace(value);
        while (sscanf(value + pos, "%i", &number) != -1) {
            FIELD(unsigned char)[i++] = (unsigned char)number;
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
        }
        break;
    case 18:
        *FIELD(short) = (short)atoi(value);
        break;
    case 19:
        *FIELD(signed char) = (signed char)atoi(value);
        break;
    case 20:
        *FIELD(char) = (char)atoi(value);
        break;
    case 21: {
        CWaypointMgmLink link;
        pos = IdealCountLeadingScriptWhitespace(value);
        sscanf(value + pos, "%i", &number);
        link.targetId = (short)number;
        pos += IdealSkipScriptTokenAndWhitespace(value + pos);
        sscanf(value + pos, "%i", &number);
        link.frameIndex = (short)number;
        links.Add(link);
        break;
    }
    case 22: {
        CWaypointMgmFrame frame;
        pos = IdealCountLeadingScriptWhitespace(value);
        sscanf(value + pos, "%f %f %f %f %f %f %i %i %i %i %i %i", &frame.angles[0], &frame.angles[1],
               &frame.angles[2], &frame.origin[0], &frame.origin[1], &frame.origin[2], &frame.state,
               &frame.targetCount, &frame.targetIds[0], &frame.targetIds[1], &frame.targetIds[2],
               &frame.targetIds[3]);
        frames.Add(frame);
        break;
    }
    }
    return 0;
}

#undef FIELD

// Node serialization
void CWaypointNode::WriteWaypointNodeDebugToFile(_iobuf* file, char verbose) {
    UpdateWaypointSpecialTypeMask();
    fprintf(file, "// point %i\n", number);
    fprintf(file, "{\n");
    fprintf(file, "\t\"classname\" \"refpoint\"\n");
    fprintf(file, "\t\"origin\" \"%.1f %.1f %.1f\"\n", origin[0], origin[1], origin[2]);
    fprintf(file, "\t\"num\" \"%i\"\n", number);
    if (groundObject) {
        if (groundObject->className) fprintf(file, "\t\"groundclass\" \"%s\"\n", groundObject->className);
        fprintf(file, "\t\"groundnum\" \"%i\"\n", groundObject->number);
        if (groundObject->target) fprintf(file, "\t\"groundtargetname\" \"%s\"\n", groundObject->target);
        fprintf(file, "\t\"cargo_origin\" \"%.1f %.1f %.1f\"\n", cargoOrigin[0], cargoOrigin[1],
                cargoOrigin[2]);
        fprintf(file, "\t\"cargo_angles\" \"%.1f %.1f %.1f\"\n", cargoAngles[0], cargoAngles[1],
                cargoAngles[2]);
    }
    fprintf(file, "\t\"hasabreakaway\" \"%i\"\n", coverOrDuel);
    if (hasWater) {
        fprintf(file, "\t\"hasawater\" \"%i\"\n", (signed char)hasWater);
        fprintf(file, "\t\"waterlevel\" \"%f\"\n", waterLevel);
        fprintf(file, "\t\"freewatersurface\" \"%i\"\n", navFlags);
    }
    int i, j, k, m, n;
    if (triggerCount > 0) {
        fprintf(file, "\t\"ntriggers\" \"%i\"\n", triggerCount);
        for (j = 0; j < triggerCount; ++j) {
            if (triggers[j]->className)
                fprintf(file, "\t\"trigger%i_class_name\" \"%s\"\n", j, triggers[j]->className);
            fprintf(file, "\t\"trigger%inum\" \"%i\"\n", j, triggers[j]->number);
            if (triggers[j]->target)
                fprintf(file, "\t\"trigger%itargetname\" \"%s\"\n", j, triggers[j]->target);
        }
    }
    fprintf(file, "\t\"poitype\" \"%i\"\n", poiType);
    if (poiType == BotMovement::Ladder)
        fprintf(file, "\t\"ladder_dir\" \"%.1f %.1f %.1f\"\n", ladderDir[0], ladderDir[1], ladderDir[2]);
    fprintf(file, "\t\"centr\" \"%.1f %.1f %.1f\"\n", center[0], center[1], center[2]);
    fprintf(file, "\t\"radius\" \"%.1f\"\n", radius);
    if (g_dwWaypointDebugDumpFlags) fprintf(file, "\t\"light\" \"%.1f\"\n", radius * 1.10546875);
    fprintf(file, "\t\"maxz_off\" \"%.1f\"\n", maxZOffset);
    fprintf(file, "\t\"minz_off\" \"%.1f\"\n", minZOffset);
    fprintf(file, "\t\"nofneis\" \"%i\"\n", neighborCount);
    fprintf(file, "\t\"referenceneis\" \"");
    for (i = 0; i < neighborCount; ++i) fprintf(file, "%i ", neighbors[i]->number);
    fprintf(file, "\"\n");
    if (parentPoi) fprintf(file, "\t\"parentpoi\" \"%i\"\n", parentPoi->number);
    fprintf(file, "\t\"averagepoi\" \"%.1f %.1f %.1f\"\n", averagePoi[0], averagePoi[1], averagePoi[2]);
    if (contents) fprintf(file, "\t\"cont_flags\" \"%i\"\n", contents);
    fprintf(file, "\t\"nofenvpoi\" \"%i\"\n", envPointCount);
    if (verbose) {
        for (i = 0; i < envPointCount; i += 10) {
            fprintf(file, "\t\"environmentpoints%i\" \"", i);
            for (k = 0; k < 10; ++k) {
                int index = i + k;
                if (index >= envPointCount) break;
                fprintf(file, "%4.0f %4.0f %4.0f  ", envPoints[index][0], envPoints[index][1],
                        envPoints[index][2]);
            }
            fprintf(file, "\"\n");
        }
        for (i = 0; i < envPointCount; i += 10) {
            fprintf(file, "\t\"envpoiflags%i\" \"", i);
            for (m = 0; m < 10; ++m) {
                int index = i + m;
                if (index >= envPointCount) break;
                fprintf(file, "%3u ", envFlags[index]);
            }
            fprintf(file, "\"\n");
        }
    }
    if (linkCount > 0) {
        fprintf(file, "\"nmgmlinks\" \"%i\"\n", linkCount);
        for (i = 0; i < linkCount; ++i)
            fprintf(file, "\t\"mgmlink%d\" \"%i %i\"\n", i, links.data[i].target->number,
                    links.data[i].frameIndex);
    }
    if (frameCount > 0) {
        fprintf(file, "\"nmgmframes\" \"%i\"\n", frameCount);
        for (i = 0; i < frameCount; ++i) {
            fprintf(file, "\t\"mgmframe%d\" \"", i);
            fprintf(file, "%7.1f %7.1f %7.1f ", frames.data[i].angles[0], frames.data[i].angles[1],
                    frames.data[i].angles[2]);
            fprintf(file, "%7.1f %7.1f %7.1f ", frames.data[i].origin[0], frames.data[i].origin[1],
                    frames.data[i].origin[2]);
            fprintf(file, "%2i ", frames.data[i].state);
            fprintf(file, "%2i ", frames.data[i].targetCount);
            for (n = 0; frames.data[i].targetCount > n; ++n)
                if (frames.data[i].targetCount > n && frames.data[i].targets[n])
                    fprintf(file, "%4i ", frames.data[i].targets[n]->number);
            // The original passes the count even though the format consumes no arguments.
            fprintf(file, "\"\n", frames.data[i].targetCount);
        }
    }
    if (g_dwWaypointDebugDumpFlags & 3) fprintf(file, "\t\"targetname\" \"%i\"\n", number);
    fprintf(file, "}\n");
    if (g_dwWaypointDebugDumpFlags & 1) {
        for (i = 0; i < neighborCount; ++i) {
            fprintf(file, "// debug marker for point %i\n", number);
            fprintf(file, "{\n");
            fprintf(file, "\t\"classname\" \"debug_ref_marker\"\n");
            fprintf(file, "\t\"origin\" \"%.1f %.1f %.1f\"\n", neighbors[i]->origin[0],
                    neighbors[i]->origin[1], neighbors[i]->origin[2]);
            fprintf(file, "\t\"target\" \"%i\"\n", number);
            fprintf(file, "}\n");
            if (g_dwWaypointDebugDumpFlags & 2) break;
        }
    }
}

static inline void AttachWaypoint(CEntity* mover, WaypointAttachment* child) {
    if (!child) return;
    mover->hasAttachedChildren = 1;
    child->link.InsertAfter(&mover->children);
    child->parent = mover;
}

void CWaypointNode::FixupWaypointNodeReferences(CReferenceMap* map) {
    SHINE_GUARD("CReferenceMapPoint::mfSetupLinks") {
        if (neighborCount > 30) neighborCount = 30;
        int i, j;
        for (i = 0; i < neighborCount; ++i) {
            // The parser stores numeric IDs in the pointer slots until this pass.
            int index = (int)neighbors[i];
            g_nWaypointFixupDebugLine = 1357;
            neighbors[i] = map->nodes[index];
            if (!neighbors[i]) g_pEngineHost->PrintFormatted(5, "ERROR!!!  %i\n", i);
        }
        int count = links.count;
        if (count < linkCount) linkCount = (unsigned char)count;
        if (linkCount > 0) {
            for (i = 0; i < linkCount; ++i) {
                if (links.data[i].targetId < 0 || links.data[i].targetId >= map->nodeCount) {
                    linkCount = (unsigned char)i;
                    break;
                }
                g_nWaypointFixupDebugLine = 1369;
                links.data[i].target = map->nodes[links.data[i].targetId];
            }
        }
        if (frames.count < frameCount) frameCount = (unsigned char)frames.count;
        if (frameCount > 0) {
            for (j = 0; j < frameCount; ++j) {
                if (frames.data[j].targetCount > 4) frames.data[j].targetCount = 4;
                for (i = 0; i < frames.data[j].targetCount; ++i) {
                    g_nWaypointFixupDebugLine = 1384;
                    int index = frames.data[j].targetIds[i];
                    if (index < 0 || index >= map->nodeCount) {
                        frames.data[j].targetCount = i;
                        break;
                    }
                    g_nWaypointFixupDebugLine = 1387;
                    frames.data[j].targets[i] = map->nodes[index];
                }
            }
        }
        bool matched = false;
        if (groundClass && groundEntityNumber > 0 && groundEntityNumber < 1024) {
            groundEntityNumber = (short)(groundEntityNumber - map->initMaxClients + g_nServer_max_clients);
            groundObject = g_ppServer_entities[groundEntityNumber];
            if (groundObject && groundObject->className && !_stricmp(groundObject->className, groundClass) &&
                (!groundTarget || (groundObject->target && !_stricmp(groundObject->target, groundTarget))))
                goto found;
            for (i = 1; i < 500; ++i) {
                int n = groundEntityNumber + i;
                if (n < g_nNum_server_entities && g_ppServer_entities[n]) {
                    if (groundClass && (!g_ppServer_entities[n]->className ||
                                        _stricmp(g_ppServer_entities[n]->className, groundClass)))
                        continue;
                    if (groundTarget && (!g_ppServer_entities[n]->target ||
                                         _stricmp(g_ppServer_entities[n]->target, groundTarget)))
                        continue;
                    groundObject = g_ppServer_entities[n];
                    groundEntityNumber = (short)n;
                    matched = true;
                    break;
                } else {
                    n = groundEntityNumber - i;
                    if (n > 0 && g_ppServer_entities[n]) {
                        if (groundClass && (!g_ppServer_entities[n]->className ||
                                            _stricmp(g_ppServer_entities[n]->className, groundClass)))
                            continue;
                        if (groundTarget && (!g_ppServer_entities[n]->target ||
                                             _stricmp(g_ppServer_entities[n]->target, groundTarget)))
                            continue;
                        groundObject = g_ppServer_entities[n];
                        groundEntityNumber = (short)n;
                        matched = true;
                        break;
                    }
                }
            }
        }
        if (matched) goto found;
        if (groundClass && groundEntityNumber > 0)
            g_pEngineHost->PrintFormatted(5, "lost ground in map point #%i\n", number);
        groundObject = 0;
    found:
        if (groundObject && attachment.link.next == &attachment.link) {
            g_nWaypointFixupDebugLine = 1460;
            AttachWaypoint(groundObject, &attachment);
            groundObject->hasAttachedChildren = 1;
        }
        if ((triggerClass0 && triggerNumber0 > 0) || (triggerClass1 && triggerNumber1 > 0) ||
            (triggerClass2 && triggerNumber2 > 0) || (triggerClass3 && triggerNumber3 > 0)) {
            Vector3 low, high;
            low[0] = origin[0] - 16;
            low[1] = origin[1] - 16;
            low[2] = origin[2] - 30;
            high[0] = origin[0] + 16;
            high[1] = origin[1] + 16;
            high[2] = origin[2] + 30;
            CEntity* trigger = map->QueryAreaAttachedEntitiesChain(low, high, 0);
            if (trigger) {
                triggerCount = 1;
                triggers[0] = trigger;
                // Preserve the original chain walk, including the fixed insertion index.
                do {
                    if (triggerCount >= 4) break;
                    trigger = trigger->chain;
                    triggers[triggerCount] = trigger;
                } while (trigger);
            }
        }
        for (i = 0; i < triggerCount; ++i) {
            if (!triggers[i]) {
                triggers[i] = triggers[triggerCount];
                --triggerCount;
            }
            if (i >= triggerCount || i >= 4) break;
        }
        for (i = 0; i < 4; ++i) {
            if (!triggers[i]) {
                triggerCount = (unsigned char)i;
                break;
            }
        }
        UpdateWaypointSpecialTypeMask();
    }
    catch (char* message) {
        throw message;
    }
    catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_nWaypointFixupDebugLine);
        g_pEngineHost->ReportContext("Num=%i", number);
        throw;
    }
}

static inline float DistanceSquared(const float* a, const float* b) {
    float x = a[0] - b[0];
    float y = a[1] - b[1];
    float z = a[2] - b[2];
    return x * x + y * y + z * z;
}

int CWaypointNode::MergeDenseWaypointCluster(CReferenceMap* map) {
    char drop[256];
    int i, j, removed = 0;
    if (envPointCount > 0) memset(drop, 0, envPointCount);
    maxLinkDistance = -1;
    for (i = 0; i < neighborCount; ++i) {
        float x = origin[0] - neighbors[i]->origin[0], y = origin[1] - neighbors[i]->origin[1],
              z = origin[2] - neighbors[i]->origin[2];
        WaypointLength length;
        length.value = x * x + y * y + z * z;
        float distance = length.Root();
        if (distance > maxLinkDistance) maxLinkDistance = distance;
    }
    for (i = 0; i < envPointCount; ++i) {
        float distance = DistanceSquared(envPoints[i], origin);
        CWaypointNode* best = 0;
        float bestDistance = 1000000;
        for (j = 0; j < neighborCount; ++j) {
            if (neighbors[j]->groundObject != groundObject) continue;
            if (poiType == BotMovement::Ladder && neighbors[j]->poiType != BotMovement::Ladder) continue;
            if (poiType != BotMovement::Ladder && neighbors[j]->poiType == BotMovement::Ladder) continue;
            if (poiType == BotMovement::Ladder && neighbors[j]->poiType == BotMovement::Ladder &&
                neighbors[j]->ladderDir[0] * ladderDir[0] + neighbors[j]->ladderDir[1] * ladderDir[1] +
                        neighbors[j]->ladderDir[2] * ladderDir[2] <
                    0.75)
                continue;
            float d = DistanceSquared(envPoints[i], neighbors[j]->origin);
            if (d >= distance) continue;
            if (best && d > bestDistance) continue;
            if (!neighbors[j]->CheckWorldWaypointClusterMergeable(envPoints[i], map)) continue;
            best = neighbors[j];
            drop[i] = 1;
            bestDistance = d;
        }
        if (best) {
            best->CheckPointNearWaypointCluster(envPoints[i], 17);
            if (best->envPointCount < 256) {
                CopyPoint(best->envPoints[best->envPointCount], envPoints[i]);
                ++best->envPointCount;
            }
        }
    }
    j = 0;
    for (i = 0; i < envPointCount; ++i) {
        if (drop[i])
            ++removed;
        else {
            CopyPoint(envPoints[j], envPoints[i]);
            ++j;
        }
    }
    envPointCount = j;
    return removed;
}

int CWaypointNode::MergeGlobalWaypointClusters() {
    char drop[256];
    int i, j, removed = 0;
    if (envPointCount > 0) memset(drop, 0, envPointCount);
    maxLinkDistance = -1;
    for (i = 0; i < neighborCount; ++i) {
        float x = origin[0] - neighbors[i]->origin[0], y = origin[1] - neighbors[i]->origin[1],
              z = origin[2] - neighbors[i]->origin[2];
        float distance = WaypointSqrt(x * x + y * y + z * z);
        if (distance > maxLinkDistance) maxLinkDistance = distance;
    }
    for (i = 0; i < envPointCount; ++i) {
        float distance = DistanceSquared(envPoints[i], origin);
        for (j = 0; j < neighborCount; ++j) {
            if (neighbors[j]->groundObject != groundObject) continue;
            float d = DistanceSquared(envPoints[i], neighbors[j]->origin);
            if (d >= distance) continue;
            if (!neighbors[j]->CheckObjectWaypointClusterMergeable(envPoints[i])) continue;
            drop[i] = 1;
            neighbors[j]->CheckPointNearWaypointCluster(envPoints[i], 17);
            if (neighbors[j]->envPointCount < 256) {
                CopyPoint(neighbors[j]->envPoints[neighbors[j]->envPointCount], envPoints[i]);
                ++neighbors[j]->envPointCount;
            }
        }
    }
    j = 0;
    for (i = 0; i < envPointCount; ++i) {
        if (drop[i])
            ++removed;
        else {
            CopyPoint(envPoints[j], envPoints[i]);
            ++j;
        }
    }
    envPointCount = j;
    return removed;
}
// Ground probes

int CheckGroundTraceWorldAndObjects(float* pos) {
    Vector3 start, end;
    int hit[5];
    ServerTraceResult result;
    hit[0] = 1;
    hit[1] = 1;
    hit[2] = 1;
    hit[3] = 1;
    hit[4] = 1;
    Vector3 low = {-13, -13, 0}, high = {13, 13, 0};
    CopyPoint(end, pos);
    end[2] -= 62;
    result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(pos, low, high, end, 0, 0x2010103, 0);
    if (result.fraction == 1) hit[4] = 0;

    CopyPoint(start, pos);
    start[0] -= 16;
    start[1] -= 16;
    CopyPoint(end, start);
    end[2] -= 62;
    result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, low, high, end, 0, 0x2010103, 0);
    if (!result.startSolid && result.fraction == 1) hit[0] = 0;

    CopyPoint(start, pos);
    start[0] -= 16;
    start[1] += 16;
    CopyPoint(end, start);
    end[2] -= 62;
    result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, low, high, end, 0, 0x2010103, 0);
    if (!result.startSolid && result.fraction == 1) hit[1] = 0;

    CopyPoint(start, pos);
    start[0] += 16;
    start[1] -= 16;
    CopyPoint(end, start);
    end[2] -= 62;
    result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, low, high, end, 0, 0x2010103, 0);
    if (!result.startSolid && result.fraction == 1) hit[2] = 0;

    CopyPoint(start, pos);
    start[0] += 16;
    start[1] += 16;
    CopyPoint(end, start);
    end[2] -= 62;
    result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, low, high, end, 0, 0x2010103, 0);
    if (!result.startSolid && result.fraction == 1) hit[3] = 0;

    int code = 0;
    if (hit[0] & hit[1] & hit[2] & hit[3] & hit[4])
        code = 0;
    else if (!hit[4]) {
        // Repeating the sum keeps VC6's ECX result for the 8/9 cases.
        if (hit[0] + hit[1] + hit[2] + hit[3] == 4) return 6;
        if ((hit[0] & hit[3]) || (hit[1] & hit[2])) return 7;
        if (hit[0] + hit[1] + hit[2] + hit[3] > 0) return 8;
        return 9;
    } else
        switch (hit[0] + hit[1] + hit[2] + hit[3]) {
        case 0:
            return 0;
        case 1:
            code = 1;
            break;
        case 2:
            code = 2;
            break;
        case 3:
            code = 3;
            break;
        case 4:
            code = 4;
            break;
        }
    return code;
}

int CheckGroundTraceObjectsOnly(float* pos) {
    Vector3 start, end;
    int hit[5];
    ServerTraceResult result;
    hit[0] = 1;
    hit[1] = 1;
    hit[2] = 1;
    hit[3] = 1;
    hit[4] = 1;
    CopyPoint(end, pos);
    end[2] -= 62;
    result = g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(pos, 0, 0, end, 0, 0x2010103, 0);
    if (result.fraction == 1) hit[4] = 0;

    CopyPoint(start, pos);
    start[0] -= 16;
    start[1] -= 16;
    CopyPoint(end, start);
    end[2] -= 62;
    result = g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(start, 0, 0, end, 0, 0x2010103, 0);
    if (result.fraction == 1) hit[0] = 0;

    CopyPoint(start, pos);
    start[0] -= 16;
    start[1] += 16;
    CopyPoint(end, start);
    end[2] -= 62;
    result = g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(start, 0, 0, end, 0, 0x2010103, 0);
    if (result.fraction == 1) hit[1] = 0;

    CopyPoint(start, pos);
    start[0] += 16;
    start[1] -= 16;
    CopyPoint(end, start);
    end[2] -= 62;
    result = g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(start, 0, 0, end, 0, 0x2010103, 0);
    if (result.fraction == 1) hit[2] = 0;

    CopyPoint(start, pos);
    start[0] += 16;
    start[1] += 16;
    CopyPoint(end, start);
    end[2] -= 62;
    result = g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(start, 0, 0, end, 0, 0x2010103, 0);
    if (result.fraction == 1) hit[3] = 0;

    int code = 0;
    if (hit[0] & hit[1] & hit[2] & hit[3] & hit[4])
        code = 0;
    else if (!hit[4]) {
        int count = hit[0] + hit[1] + hit[2] + hit[3];
        if (count == 4) return 6;
        if ((hit[0] & hit[3]) || (hit[1] & hit[2])) return 7;
        if (count > 0) return 8;
        return 9;
    } else
        switch (hit[0] + hit[1] + hit[2] + hit[3]) {
        case 0:
            return 0;
        case 1:
            code = 1;
            break;
        case 2:
            code = 2;
            break;
        case 3:
            code = 3;
            break;
        case 4:
            code = 4;
            break;
        }
    return code;
}

int CheckWaypointClearanceRadius(float* pos, float* dir) {
    Vector3 start, center, end;
    Vector3 high, low;
    Vector3 side;
    ServerTraceResult result;
    low[0] = -1;
    low[1] = -1;
    low[2] = -30;
    high[0] = 1;
    high[1] = 1;
    high[2] = 30;
    side[0] = dir[1];
    side[1] = -dir[0];
    side[2] = 0;
    center[0] = pos[0] + dir[0] * 18;
    center[1] = pos[1] + dir[1] * 18;
    center[2] = pos[2] + dir[2] * 18;
    float dx = side[0] * 15;
    end[0] = center[0] + dx;
    float dy = side[1] * 15;
    end[1] = center[1] + dy;
    end[2] = center[2];
    start[0] = pos[0] + dx;
    start[1] = pos[1] + dy;
    start[2] = pos[2];
    result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, low, high, end, 0, 0x2010103, 0);
    if (result.startSolid || result.fraction >= 1 || !(result.contents & 0x20000000)) return 1;
    end[0] = center[0] - dx;
    end[1] = center[1] - dy;
    end[2] = center[2];
    start[0] = pos[0] - dx;
    start[1] = pos[1] - dy;
    start[2] = pos[2];
    result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, low, high, end, 0, 0x2010103, 0);
    if (result.startSolid || result.fraction >= 1 || !(result.contents & 0x20000000)) return 1;
    return 0;
}

extern "C" __declspec(dllimport) int __cdecl rand();

int CWaypointNode::FindValidWorldWaypointOffset(float* pos) {
    Vector3 low = {-16, -16, -30}, high = {16, 16, 30};
    Vector3 start, end;
    ServerTraceResult result;
    int i = 0;
    float draw = (rand() & 32767) * (1.0f / 32767);
    int direction = (int)(draw * 4) & 3;
    while (i < 4) {
        switch (direction) {
        case 0:
            CopyPoint(start, pos);
            start[0] += 32;
            CopyPoint(end, start);
            end[2] -= 64;
            result =
                g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, low, high, end, 0, 0x2010103, 0);
            if (!result.startSolid && result.fraction > 0.5) return 0;
            break;
        case 1:
            CopyPoint(start, pos);
            start[0] -= 32;
            CopyPoint(end, start);
            end[2] -= 64;
            result =
                g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, low, high, end, 0, 0x2010103, 0);
            if (!result.startSolid && result.fraction > 0.5) return 1;
            break;
        case 2:
            CopyPoint(start, pos);
            start[1] += 32;
            CopyPoint(end, start);
            end[2] -= 64;
            result =
                g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, low, high, end, 0, 0x2010103, 0);
            if (!result.startSolid && result.fraction > 0.5) return 2;
            break;
        case 3:
            CopyPoint(start, pos);
            start[1] -= 32;
            CopyPoint(end, start);
            end[2] -= 64;
            result =
                g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, low, high, end, 0, 0x2010103, 0);
            if (!result.startSolid && result.fraction > 0.5) return 3;
            break;
        }
        ++i;
        direction = (direction + 1) & 3;
    }
    return -1;
}

static inline bool WithinXY(const float* a, const float* b, float limit) {
    float x = a[0] - b[0];
    if (fabs(x) > limit) return false;
    float y = a[1] - b[1];
    if (fabs(y) > limit) return false;
    return x * x + y * y <= limit * limit;
}

// VC6 reuses the squared length's stack slot for the mantissa lookup.
static inline float WaypointPruneSqrt(float square) {
    unsigned& bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = WaypointRootBits(bits);
    return square;
}

void CWaypointNode::PruneWaypointEnvironmentPoints(CReferenceMap* map) {
    if (envPointCount < 3) return;
    if (poiType == BotMovement::Ladder) {
        PruneIsolatedLadderEnvironmentPoints(map);
        return;
    }
    char keep[256];
    memset(keep, 1, sizeof(keep));
    int i, j;
    for (int pass = 0; pass < 4; ++pass) {
        for (i = 0; i < envPointCount; ++i) {
            if (!keep[i]) continue;
            bool nearby = false;
            for (j = 0; j < envPointCount; ++j) {
                if (i == j || !keep[j]) continue;
                if (!WithinXY(envPoints[i], envPoints[j], 24)) continue;
                nearby = true;
                if (!WithinXY(envPoints[i], envPoints[j], 18)) continue;
                float height = envPoints[i][2] - envPoints[j][2];
                // The DLL emits separate copies of the tie-break for the two height directions.
                if (height > 18) {
                    float vertical1 = envPoints[i][2] - origin[2];
                    float vertical2 = envPoints[j][2] - origin[2];
                    double zDiff = fabs(fabs(vertical1) - fabs(vertical2));
                    float x1 = envPoints[i][0] - origin[0], y1 = envPoints[i][1] - origin[1],
                          z1 = envPoints[i][2] - origin[2];
                    float d1 = WaypointPruneSqrt(x1 * x1 + y1 * y1 + z1 * z1);
                    float x2 = envPoints[j][0] - origin[0], y2 = envPoints[j][1] - origin[1],
                          z2 = envPoints[j][2] - origin[2];
                    float d2 = WaypointPruneSqrt(x2 * x2 + y2 * y2 + z2 * z2);
                    if (fabs(fabs(d1) - fabs(d2)) > zDiff * 0.1) {
                        if (d1 > d2)
                            keep[i] = 0;
                        else
                            keep[j] = 0;
                    } else {
                        if (fabs(vertical1) > fabs(vertical2))
                            keep[i] = 0;
                        else
                            keep[j] = 0;
                    }
                    if (!keep[i]) break;
                } else if (height < -18) {
                    float vertical1 = envPoints[i][2] - origin[2];
                    float vertical2 = envPoints[j][2] - origin[2];
                    double zDiff = fabs(fabs(vertical1) - fabs(vertical2));
                    float x1 = envPoints[i][0] - origin[0], y1 = envPoints[i][1] - origin[1],
                          z1 = envPoints[i][2] - origin[2];
                    float d1 = WaypointPruneSqrt(x1 * x1 + y1 * y1 + z1 * z1);
                    float x2 = envPoints[j][0] - origin[0], y2 = envPoints[j][1] - origin[1],
                          z2 = envPoints[j][2] - origin[2];
                    float d2 = WaypointPruneSqrt(x2 * x2 + y2 * y2 + z2 * z2);
                    if (fabs(fabs(d1) - fabs(d2)) > zDiff * 0.1) {
                        if (d1 > d2)
                            keep[i] = 0;
                        else
                            keep[j] = 0;
                    } else {
                        if (fabs(vertical1) > fabs(vertical2))
                            keep[i] = 0;
                        else
                            keep[j] = 0;
                    }
                    if (!keep[i]) break;
                }
            }
            if (!nearby) keep[i] = 0;
        }
    }
    j = 0;
    for (i = 0; i < envPointCount; ++i) {
        if (keep[i]) {
            CopyPoint(envPoints[j], envPoints[i]);
            ++j;
        }
    }
    envPointCount = j;
}

void CWaypointNode::RelaxAndRepositionWorldWaypoints(CReferenceMap* map) {
    int i, j, k;
    bool steer;
    if (poiType != BotMovement::Ladder) {
        for (i = 0; i < envPointCount; ++i) {
            envFlags[i] = 0;
            switch (CheckGroundTraceWorldAndObjects(envPoints[i])) {
            case 0:
                envFlags[i] &= ~3;
                break;
            case 1:
            case 2:
            case 3:
            case 4:
            case 5:
            case 6:
            case 7:
                envFlags[i] = (envFlags[i] & ~2) | 1;
                break;
            case 8:
            case 9:
                envFlags[i] |= 2;
                break;
            }
            Vector3 low, high;
            low[0] = envPoints[i][0] - 16;
            low[1] = envPoints[i][1] - 16;
            low[2] = envPoints[i][2] - 30;
            high[0] = envPoints[i][0] + 16;
            high[1] = envPoints[i][1] + 16;
            high[2] = envPoints[i][2] + 30;
            if (map->QueryAreaAttachedEntitiesChain(low, high, groundObject)) envFlags[i] |= 16;
        }
        for (i = 0; i < envPointCount; ++i) {
            if (!(envFlags[i] & 3)) continue;
            int direction = FindValidWorldWaypointOffset(envPoints[i]);
            if (direction < 0) continue;
            switch (direction) {
            case 0:
                envFlags[i] |= 3;
                break;
            case 1:
                envFlags[i] |= 0x43;
                break;
            case 2:
                envFlags[i] |= 0x83;
                break;
            case 3:
                envFlags[i] |= 0xc3;
                break;
            }
            coverOrDuel = 1;
        }
    } else {
        for (i = 0; i < envPointCount; ++i) {
            if (CheckWaypointClearanceRadius(envPoints[i], ladderDir)) envFlags[i] |= 3;
            Vector3 low, high;
            low[0] = envPoints[i][0] - 16;
            low[1] = envPoints[i][1] - 16;
            low[2] = envPoints[i][2] - 30;
            high[0] = envPoints[i][0] + 16;
            high[1] = envPoints[i][1] + 16;
            high[2] = envPoints[i][2] + 30;
            if (map->QueryAreaAttachedEntitiesChain(low, high, groundObject)) envFlags[i] |= 16;
        }
    }
    for (i = 0; i < envPointCount; ++i) {
        steer = false;
        for (j = 0; j < neighborCount; ++j) {
            CWaypointNode* other = neighbors[j];
            float height = 18;
            if (poiType == BotMovement::Ladder) height = 32;
            if (other->poiType == BotMovement::Ladder) height = 32;
            for (k = 0; k < other->envPointCount; ++k) {
                if (!WithinXY(other->envPoints[k], envPoints[i], 35.2f)) continue;
                if (fabs(other->envPoints[k][2] - envPoints[i][2]) >= height) continue;
                steer = true;
                break;
            }
            if (steer) break;
        }
        if (steer) envFlags[i] |= 4;
    }
}

void CWaypointNode::RelaxAndRepositionObjectWaypoints(CReferenceMap* map) {
    int i, j, k;
    for (i = 0; i < envPointCount; ++i) {
        envFlags[i] = 0;
        switch (CheckGroundTraceObjectsOnly(envPoints[i])) {
        case 0:
            envFlags[i] &= ~3;
            break;
        case 1:
        case 2:
        case 3:
        case 4:
        case 5:
        case 6:
        case 7:
            envFlags[i] = (envFlags[i] & ~2) | 1;
            break;
        case 8:
        case 9:
            envFlags[i] |= 3;
            break;
        }
        Vector3 low, high;
        low[0] = envPoints[i][0] - 16;
        low[1] = envPoints[i][1] - 16;
        low[2] = envPoints[i][2] - 30;
        high[0] = envPoints[i][0] + 16;
        high[1] = envPoints[i][1] + 16;
        high[2] = envPoints[i][2] + 30;
        if (map->QueryAreaAttachedEntitiesChain(low, high, groundObject)) envFlags[i] |= 16;
    }
    for (i = 0; i < envPointCount; ++i) {
        for (j = 0; j < neighborCount; ++j) {
            CWaypointNode* other = neighbors[j];
            for (k = 0; k < other->envPointCount; ++k) {
                if (!Within3D(other->envPoints[k], envPoints[i], 32)) continue;
                Vector3 delta;
                delta[0] = other->envPoints[k][0] - envPoints[i][0];
                delta[1] = other->envPoints[k][1] - envPoints[i][1];
                delta[2] = other->envPoints[k][2] - envPoints[i][2];
                if (delta[2] >= 18 || WaypointSqrt(delta[0] * delta[0] + delta[1] * delta[1]) >= 24) continue;
                envFlags[i] |= 4;
                goto nextPoint;
            }
        }
    nextPoint:;
    }
}
// Environment sampling

void CWaypointNode::SampleLadderWaypointEnvironmentPoints(CReferenceMap* map) {
    Vector3 low = {-16, -16, -30}, high = {16, 16, 30};
    Vector3 thinLow = {-1, -1, -30}, thinHigh = {1, 1, 30};
    if (!ladderDir[0] && !ladderDir[1]) return;
    Vector3 start, end, side;
    ServerTraceResult result, thin;
    side[0] = ladderDir[1];
    side[1] = -ladderDir[0];
    side[2] = 0;
    int i, j;
    float* direction = ladderDir;
    CopyPoint(start, origin);
    start[0] -= ladderDir[0];
    start[1] -= ladderDir[1];
    for (j = 0; j < 16; ++j) {
        start[2] = origin[2] + (j - 7.5) * 16;
        end[0] = start[0] + 64 * direction[0];
        end[1] = start[1] + 64 * direction[1];
        end[2] = start[2] + 64 * direction[2];
        result.startSolid = 1;
        if (!(g_sServerCollisionWorld.ServerWorldPointContents(start) & 1)) {
            result =
                g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, low, high, end, 0, 0x2010103, 0);
            if (!result.startSolid) {
                if (result.fraction >= 1 || !(result.contents & 0x20000000)) result.startSolid = 1;
                if (!result.startSolid) {
                    thin = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, thinLow, thinHigh,
                                                                                 end, 0, 0x2010103, 0);
                    if (!thin.startSolid && (thin.fraction >= 1 || !(thin.contents & 0x20000000)))
                        result.startSolid = 1;
                }
            }
            if (!result.startSolid && result.fraction < 1 &&
                fabs(result.plane.normal[0] * ladderDir[0] + result.plane.normal[1] * ladderDir[1] +
                     result.plane.normal[2] * ladderDir[2]) < 0.7)
                result.startSolid = 1;
        }
        if (!result.startSolid && TraceNavigationStepAndSlope(origin, result.endPosition, ladderDir)) {
            CopyPoint(envPoints[envPointCount], result.endPosition);
            envFlags[envPointCount] = 0;
            if (++envPointCount >= 256) break;
        }
    }
    for (i = 0; i < 16; ++i) {
        float offset = (i - 7.5) * 16;
        start[0] = origin[0] + offset * side[0];
        start[1] = origin[1] + offset * side[1];
        start[0] -= ladderDir[0];
        start[1] -= ladderDir[1];
        for (j = 0; j < 16; ++j) {
            start[2] = origin[2] + (j - 7.5) * 16;
            end[0] = start[0] + 64 * direction[0];
            end[1] = start[1] + 64 * direction[1];
            end[2] = start[2] + 64 * direction[2];
            result.startSolid = 1;
            if (!(g_sServerCollisionWorld.ServerWorldPointContents(start) & 1)) {
                result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, low, high, end, 0,
                                                                               0x2010103, 0);
                if (!result.startSolid) {
                    if (result.fraction >= 1 || !(result.contents & 0x20000000)) result.startSolid = 1;
                    if (!result.startSolid) {
                        thin = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, thinLow, thinHigh,
                                                                                     end, 0, 0x2010103, 0);
                        if (!thin.startSolid && (thin.fraction >= 1 || !(thin.contents & 0x20000000)))
                            result.startSolid = 1;
                    }
                }
            }
            if (!result.startSolid && TraceNavigationStepAndSlope(origin, result.endPosition, ladderDir)) {
                CopyPoint(envPoints[envPointCount], result.endPosition);
                envFlags[envPointCount] = 0;
                if (++envPointCount >= 256) break;
            }
        }
        if (envPointCount >= 256) break;
    }
    PruneIsolatedLadderEnvironmentPoints(map);
}

int CWaypointNode::SampleObjectWaypointEnvironmentPoints(CReferenceMap* map) {
    Vector3 low = {-16, -16, -30}, high = {16, 16, 30};
    Vector3 start, end, temp;
    ServerTraceResult result;
    int row, column;
    WaypointLength length;
    float radius;
    for (row = 0; row < 16; ++row) {
        for (column = 0; column < 16; ++column) {
            start[0] = (row - 7.5) * 16;
            start[1] = (column - 7.5) * 16;
            length.value = start[0] * start[0] + start[1] * start[1];
            radius = length.Root();
            start[2] = radius + 36;
            CopyPoint(end, start);
            end[2] = -end[2];
            start[0] += origin[0];
            start[1] += origin[1];
            start[2] += origin[2];
            end[0] += origin[0];
            end[1] += origin[1];
            end[2] += origin[2];
            do {
                start[2] -= 8;
                unsigned mask;
                do {
                    start[2] -= 8;
                    mask = g_sServerCollisionWorld.ServerTracePointObjectsReturnHit(start);
                    if (mask & 1) continue;
                    result = g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(start, low, high, start,
                                                                                      0, 0x2010103, 0);
                    if (!result.startSolid) break;
                } while (start[2] > end[2]);
                if (mask & 1) continue;
                if (start[2] <= end[2]) break;
                CopyPoint(temp, start);
                temp[2] += 30;
                result = g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(start, 0, 0, temp, 0,
                                                                                  0x2010103, 0);
                if (result.fraction != 1) {
                    temp[2] = result.endPosition[2] - 31;
                    if (result.plane.normal[2] != -1) temp[2] -= 10;
                    start[2] = temp[2];
                }
                result = g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(start, low, high, start, 0,
                                                                                  0x2010103, 0);
                if (result.startSolid) start[2] -= 16;
                result = g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(start, low, high, end, 0,
                                                                                  0x2010103, 0);
                if (result.startSolid) continue;
                if (result.fraction == 1 || origin[2] - result.endPosition[2] > radius + 18) break;
                Vector3 from, to;
                CopyPoint(start, result.endPosition);
                CopyPoint(from, origin);
                CopyPoint(to, result.endPosition);
                if (TraceNavigationStepAgainstObjects(from, to)) {
                    CopyPoint(envPoints[envPointCount], result.endPosition);
                    envFlags[envPointCount] = 0;
                    if (++envPointCount >= 256) break;
                }
            } while (start[2] > end[2]);
            if (envPointCount >= 256) break;
        }
        if (envPointCount >= 256) break;
    }
    PruneWaypointEnvironmentPoints(map);
    return 0;
}

int CWaypointNode::SampleWorldWaypointEnvironmentPoints(CReferenceMap* map) {
    if (poiType == BotMovement::Ladder) {
        SampleLadderWaypointEnvironmentPoints(map);
        return 0;
    }
    Vector3 low = {-16, -16, -30}, high = {16, 16, 30};
    Vector3 start, end;
    Vector3 temp;
    ServerTraceResult result;
    int row, column;
    WaypointLength length;
    float radius;
    Vector3 half = {16, 16, 0};
    float rowOffset = 7.5f, columnOffset = 7.5f;
    bool retry = true;
again:
    for (row = 0; row < 16; ++row) {
        for (column = 0; column < 16; ++column) {
            start[0] = (row - rowOffset) * 16;
            start[1] = (column - columnOffset) * 16;
            length.value = start[0] * start[0] + start[1] * start[1];
            radius = length.Root();
            start[2] = radius + 36;
            CopyPoint(end, start);
            end[2] = -end[2];
            start[0] += origin[0];
            start[1] += origin[1];
            start[2] += origin[2];
            end[0] += origin[0];
            end[1] += origin[1];
            end[2] += origin[2];
            do {
                start[2] -= 15;
                do {
                    start[2] -= 15;
                    result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, low, half, start, 0,
                                                                                   0x2010103, 0);
                    if (result.startSolid) continue;
                    result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, low, half, end, 0,
                                                                                   0x2010103, 0);
                    if (result.startSolid) continue;
                    if (result.fraction == 1) break;
                    CopyPoint(temp, result.endPosition);
                    temp[2] += 0.5;
                    result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(temp, low, high, temp, 0,
                                                                                   0x2010103, 0);
                    if (!result.startSolid) {
                        CopyPoint(start, temp);
                        break;
                    }
                } while (start[2] > end[2]);
                if (result.startSolid || start[2] <= end[2]) break;
                result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, low, high, end, 0,
                                                                               0x2010103, 0);
                if (result.startSolid) continue;
                if (result.fraction == 1 || origin[2] - result.endPosition[2] > radius + 18) break;
                Vector3 mins, maxs;
                mins[0] = result.endPosition[0] + low[0];
                mins[1] = result.endPosition[1] + low[1];
                mins[2] = result.endPosition[2] + low[2];
                maxs[0] = result.endPosition[0] + high[0];
                maxs[1] = result.endPosition[1] + high[1];
                maxs[2] = result.endPosition[2] + high[2];
                CEntity* trigger = map->QueryAreaAttachedEntitiesChain(mins, maxs, 0);
                if (!triggerCount && trigger) continue;
                if (triggerCount && !trigger) continue;
                if (triggers[0] != trigger) continue;
                Vector3 from, to;
                CopyPoint(start, result.endPosition);
                CopyPoint(from, origin);
                CopyPoint(to, result.endPosition);
                if (TraceNavigationStepBetweenPoints(from, to, 0, 0, 0)) {
                    CopyPoint(envPoints[envPointCount], result.endPosition);
                    envFlags[envPointCount] = 0;
                    if (++envPointCount >= 256) break;
                }
            } while (start[2] > end[2]);
            if (envPointCount >= 256) break;
        }
        if (envPointCount >= 256) break;
    }
    if (!envPointCount && retry) {
        retry = false;
        rowOffset = 8;
        columnOffset = 8;
        goto again;
    }
    if (!envPointCount) {
        CopyPoint(envPoints[0], origin);
        envFlags[0] = 0;
        envPointCount = 1;
    }
    PruneWaypointEnvironmentPoints(map);
    return 0;
}

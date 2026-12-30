#include "bot_path.h"
#include "factories/entity.h"

extern "C" __declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);

enum ChangeType {
    CHANGE_BY_RPOINT, CHANGE_BY_ENVPOINT, CHANGE_BY_POINT, CHANGE_BY_GROUNDOBJ,
    CHANGE_BY_POINT_AND_FLY, CHANGE_BY_MGM_LINK, CHANGE_BY_MGM_FRAME,
    CHANGE_BY_POINT_AND_JUMP, CHANGE_BY_GETTING_UP, CHANGE_BY_POINT_AND_ROCKETJUMP,
    CHANGE_BY_REBUILD_TRACE
};

static inline void CopyPoint(float* dest, const float* src) {
    dest[0] = src[0];
    dest[1] = src[1];
    dest[2] = src[2];
}

static inline void GetEnvironmentPoint(CWaypointNode* node, int index, float* out) {
    if (node->groundObject) {
        out[0] = node->origin[0] - node->cargoOrigin[0] + node->envPoints[index][0];
        out[1] = node->origin[1] - node->cargoOrigin[1] + node->envPoints[index][1];
        out[2] = node->origin[2] - node->cargoOrigin[2] + node->envPoints[index][2];
    } else {
        out[0] = node->envPoints[index][0];
        out[1] = node->envPoints[index][1];
        out[2] = node->envPoints[index][2];
    }
}

void GetTargetDescriptorPosition(float* out, CWaypointTargetDescriptor* target) {
    if (!out || !target) return;
    switch (target->type) {
    case CHANGE_BY_POINT:
    case CHANGE_BY_POINT_AND_FLY:
        CopyPoint(out, target->position);
        break;
    case CHANGE_BY_MGM_LINK:
    case CHANGE_BY_MGM_FRAME:
        if (!target->node) return;
        out[0] = target->node->origin[0];
        out[1] = target->node->origin[1];
        out[2] = target->node->origin[2];
        out[2] -= 30;
        break;
    default:
        if (target->flags & 1) {
            CopyPoint(out, target->position);
            return;
        }
        // Other targets use an environment point unless the trigger supplied its own.
    case CHANGE_BY_ENVPOINT:
        if (!target->node) return;
        float point[3];
        GetEnvironmentPoint(target->node, target->subIndex, point);
        CopyPoint(out, point);
        out[2] -= 30;
        float* dir = target->node->ladderDir;
        out[0] -= dir[0] * 0.25f;
        out[1] -= dir[1] * 0.25f;
        out[2] -= dir[2] * 0.25f;
        break;
    }
}

CNavPathState::CNavPathState() {
    direct = 1;
    stuck = 0;
    pathCost = 0;
    startWait = 0;
    wait = 0;
    creationTime = 0;
    flags = 0;
    creationFrame = 0;
    for (int i = 0; i < 64; ++i) {
        targets[i].subIndex = 0;
        targets[i].node = 0;
        targets[i].flags = 0;
        targets[i].type = CHANGE_BY_RPOINT;
        targets[i].position[0] = targets[i].position[1] = targets[i].position[2] = 0;
    }
    cursor = 0;
    count = 0;
}

CNavPathState::~CNavPathState() {}

void CNavPathState::DropTargetDescriptorPrefix(int prefix) {
    if (prefix > cursor || prefix > count || prefix > 64) return;
    for (int i = prefix; i < count; ++i)
        targets[i - prefix] = targets[i];
    cursor -= prefix;
    count -= prefix;
}

bool CNavPathState::InsertTargetDescriptorAt(int index, CWaypointNode* node, unsigned char subIndex,
                                              float* point, int, unsigned char type, unsigned char flags) {
    if (count >= 63 || index < 0 || count < index) return false;
    for (int i = count; i > index; --i)
        targets[i] = targets[i - 1];
    ++count;
    targets[index].subIndex = subIndex;
    targets[index].flags = flags;
    if (point) CopyPoint(targets[index].position, point);
    targets[index].node = node;
    targets[index].type = type;
    targets[index].reserved = 0;
    return true;
}

void CNavPathState::DumpTargetDescriptorListDebug(_iobuf* file) {
    if (!file) return;
    fprintf(file, "       ----------CBot_Trace----------\n");
    fprintf(file, "start_wait_time  = %f\n", startWait);
    fprintf(file, "wait             = ");
    if (wait) fprintf(file, "true\n"); else fprintf(file, "false\n");
    fprintf(file, "is_valid         = %i\n", stuck);
    fprintf(file, "bDirectPath      = ");
    if (direct) fprintf(file, "true\n"); else fprintf(file, "false\n");
    fprintf(file, "time_of_creation = %.2f\n", creationTime);
    fprintf(file, "frame_of_creation= %i\n", creationFrame);
    if (!direct && count > 0 && !stuck) {
        fprintf(file, "_______________________________________________\n");
        for (int i = 0; i < count; ++i) {
            CWaypointTargetDescriptor& t = targets[i];
            if (i == cursor) fprintf(file, "%2i.==>", i); else fprintf(file, "%2i.   ", i);
            fprintf(file, "RPoint = 0x%p ", t.node);
            if (t.node) {
                fprintf(file, "(Num=%i, Type=%i, InitPoi=(%.1f, %.1f, %.1f))", t.node->number,
                        (char)t.node->poiType, t.node->origin[0], t.node->origin[1], t.node->origin[2]);
                if (t.node->hasWater) fprintf(file, "In water; ");
                if (t.node->groundObject && t.node->groundObject->className)
                    fprintf(file, " ground_obj = %s\n", t.node->groundObject->className);
                else fprintf(file, "\n");
                int index = t.subIndex;
                if (index < t.node->envPointCount) {
                    float point[3];
                    GetEnvironmentPoint(t.node, index, point);
                    fprintf(file, "      EnvPoi = %3i (Pos = (%.1f, %.1f, %.1f), EnvPoiFlags = 0x%02X)\n",
                            index, point[0], point[1], point[2], t.node->envFlags[index]);
                }
            }
            fprintf(file, "      Flags  =0x%02X; ", t.flags);
            fprintf(file, "Poi = (%.1f, %.1f, %.1f); ", t.position[0], t.position[1], t.position[2]);
            fprintf(file, "TypeOfChange = %i (", t.type);
            switch (t.type) {
#define SHOW_TYPE(kind) case kind: fprintf(file, #kind); break
                SHOW_TYPE(CHANGE_BY_RPOINT);
                SHOW_TYPE(CHANGE_BY_ENVPOINT);
                SHOW_TYPE(CHANGE_BY_POINT);
                SHOW_TYPE(CHANGE_BY_GROUNDOBJ);
                SHOW_TYPE(CHANGE_BY_POINT_AND_FLY);
                SHOW_TYPE(CHANGE_BY_MGM_LINK);
                SHOW_TYPE(CHANGE_BY_MGM_FRAME);
                SHOW_TYPE(CHANGE_BY_POINT_AND_JUMP);
                SHOW_TYPE(CHANGE_BY_GETTING_UP);
                SHOW_TYPE(CHANGE_BY_POINT_AND_ROCKETJUMP);
                SHOW_TYPE(CHANGE_BY_REBUILD_TRACE);
#undef SHOW_TYPE
            default: fprintf(file, "UNKNOWN");
            }
            fprintf(file, ")\n");
        }
        fprintf(file, "_______________________________________________\n");
    }
    fprintf(file, "CurTracePos     = %i\n", cursor);
    fprintf(file, "TraceLength     = %i\n", count);
    fprintf(file, "       --------End CBot_Trace--------\n");
}

static inline void NormalizeHorizontal(float* v) {
    float lengthSquared = v[0] * v[0] + v[1] * v[1];
    float half = lengthSquared * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&lengthSquared >> 1);
    float scale = *(float*)&bits;
    scale *= 1.5f - half * scale * scale;
    if (scale != 0) {
        v[0] *= scale;
        v[1] *= scale;
        v[2] = 0;
    }
}

bool CNavPathState::GetActiveLadderOrJumpDir(float* out, char skipPrevious) {
    if (direct || count <= 0) return false;
#define LADDER(index) (targets[index].node && targets[index].node->poiType == 7)
#define LADDER_DIRECTION(index) \
    if (out) { \
        out[0] = targets[index].node->ladderDir[0]; \
        out[1] = targets[index].node->ladderDir[1]; \
        out[2] = 0; \
    } \
    return true
    if (LADDER(cursor)) { LADDER_DIRECTION(cursor); }
    if (cursor < count - 1 && LADDER(cursor + 1)) { LADDER_DIRECTION(cursor + 1); }
    if (cursor > 0 && LADDER(cursor - 1) && !skipPrevious) { LADDER_DIRECTION(cursor - 1); }
#undef LADDER_DIRECTION
#undef LADDER
    float a[3], b[3];
    // Each getting-up descriptor uses its predecessor, even at the start
    // of the array. The original does not add a separate lower-bound check.
#define JUMP_DIRECTION(index) \
    if (out) { \
        GetTargetDescriptorPosition(a, &targets[index]); \
        GetTargetDescriptorPosition(b, &targets[index - 1]); \
        out[0] = a[0] - b[0]; \
        out[1] = a[1] - b[1]; \
        out[2] = 0; \
        NormalizeHorizontal(out); \
    } \
    return true
    if (targets[cursor].type == CHANGE_BY_GETTING_UP) { JUMP_DIRECTION(cursor); }
    if (cursor < count - 1 && targets[cursor + 1].type == CHANGE_BY_GETTING_UP) {
        JUMP_DIRECTION(cursor + 1);
    }
    if (cursor > 0 && targets[cursor - 1].type == CHANGE_BY_GETTING_UP) {
        JUMP_DIRECTION(cursor - 1);
    }
#undef JUMP_DIRECTION
    return false;
}

int CNavPathState::PruneFlaggedTargetDescriptors() {
    if (stuck) return 0;
    if (direct) return 0;
    int removed = 0, i = 0;
    while (i < cursor) {
        if (targets[i].flags & 0x10) {
            RemoveTargetDescriptorAt(i);
            if (++removed > 10) break;
        } else ++i;
    }
    return removed;
}

bool CNavPathState::RemoveTargetDescriptorAt(int index) {
    // The original accepts index == count and still decrements count.
    if (index < 0 || index > count) return false;
    for (int i = index; i < count - 1; ++i)
        targets[i] = targets[i + 1];
    --count;
    if (cursor > index) --cursor;
    return true;
}

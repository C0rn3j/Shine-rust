#include "startup.h"

struct IdealEventRecord : CShineObject {
    float rangeA, rangeB, weight;
    short poolIndex;
    unsigned char state, flags;
    ShineIntrusiveLink link;
    unsigned char type, subtype, unknown1e, option;
    float createdAt, paramA, paramB, center[3];
    unsigned unknown38;
    CEntity* target;
    unsigned short targetType;
    short targetNumber;
    CEntity* source;
    unsigned short sourceType;
    short sourceNumber;
    int param;
    void* extraData;
    unsigned extra54, extra58;
};
typedef char CheckEventSize[sizeof(IdealEventRecord) == 0x5c ? 1 : -1];
extern "C" float g_flServer_game_time;

IdealEventRecord* CEntity::QueueEvent(CWorldEventHeap* heap, unsigned char type, unsigned char subtype,
                                      float paramA, float paramB, unsigned char flags,
                                      unsigned char option, float rangeA, float rangeB) {
    if (!heap)
        return 0;
    IdealEventRecord* event = heap->AllocateEventHeapRecord();
    if (!event)
        return 0;
    event->state = 0;
    event->target = this;
    event->targetNumber = (short)number;
    event->source = owner;
    event->targetType = (unsigned short)entityType;
    if (owner) {
        event->sourceNumber = (short)owner->number;
        event->sourceType = (unsigned short)owner->entityType;
    }
    event->paramB = paramB;
    event->extra54 = 0;
    event->extra58 = 0;
    event->flags = flags;
    event->type = type;
    event->subtype = subtype;
    event->createdAt = g_flServer_game_time;
    event->extraData = 0;
    event->param = 0;
    event->option = option;
    event->paramA = paramA;

    float center[3];
    center[0] = maxs[0] + mins[0];
    center[1] = maxs[1] + mins[1];
    center[2] = maxs[2] + mins[2];
    center[0] = origin[0] + center[0] * 0.5f;
    center[1] = origin[1] + center[1] * 0.5f;
    center[2] = origin[2] + center[2] * 0.5f;
    event->center[0] = center[0];
    event->center[1] = center[1];
    event->center[2] = center[2];
    event->rangeA = rangeA;
    event->rangeB = rangeB;
    event->weight = 0;
    heap->LinkEventHeapNodeToFreeList(event->poolIndex);
    return event;
}

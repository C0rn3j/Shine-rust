#ifndef SHINE_ENGINE_BOT_PATH_H
#define SHINE_ENGINE_BOT_PATH_H

#include "server_waypoints.h"

struct _iobuf;

struct CWaypointTargetDescriptor {
    CWaypointNode* node;
    unsigned char subIndex, type, flags, reserved;
    float position[3];
};

struct CNavPathState {
    CNavPathState();
    virtual ~CNavPathState();
    void DropTargetDescriptorPrefix(int);
    bool InsertTargetDescriptorAt(int, CWaypointNode*, unsigned char, float*, int,
                                  unsigned char, unsigned char);
    void DumpTargetDescriptorListDebug(_iobuf*);
    bool GetActiveLadderOrJumpDir(float*, char);
    int PruneFlaggedTargetDescriptors();
    bool RemoveTargetDescriptorAt(int);

    float startWait;
    unsigned char wait, direct;
    short stuck;
    float directTarget[3];
    int creationFrame;
    float creationTime;
    int flags;
    short bestHops;
    CWaypointTargetDescriptor targets[64];
    short cursor, count;
    float pathCost;
};
typedef char CheckTargetSize[sizeof(CWaypointTargetDescriptor) == 20 ? 1 : -1];
typedef char CheckNavPathSize[sizeof(CNavPathState) == 0x530 ? 1 : -1];

#endif

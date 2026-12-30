#ifndef SHINE_ANIMATION_DEFS_H
#define SHINE_ANIMATION_DEFS_H

// Client and server actions use different owner types for callbacks.
// The frame event list ends at a record whose start frame is -1.
struct CSmdActionFrameEvent {
    int start, end;
    void* move;
    void* event;
};

struct CClientAnimDescriptor {
    char* action;
    int start, end, loopStart, loopEnd;
    CSmdActionFrameEvent* events;
    unsigned flags;
    void* completion;
    int slot;
};

typedef char CheckAnimFrameEvent[sizeof(CSmdActionFrameEvent) == 16 ? 1 : -1];
typedef char CheckAnimDescriptor[sizeof(CClientAnimDescriptor) == 36 ? 1 : -1];

#endif

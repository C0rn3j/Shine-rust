#ifndef SHINE_IDEAL_DUMP_HELPERS_H
#define SHINE_IDEAL_DUMP_HELPERS_H

#include "bot_destinations.h"

struct _iobuf;
extern "C" __declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);

// The caller prints MOVE_TO_. Unknown values leave the suffix empty.
// Pass the pointer by reference so VC6 loads g_pIdealDumpFile inside each case.
static inline void WriteMoveToName(_iobuf* const& file, int moveTo) {
    switch (moveTo) {
    case MOVE_TO_NONE:     fprintf(file, "NONE"); break;
    case MOVE_TO_TARG_POI: fprintf(file, "TARG_POI"); break;
    case MOVE_TO_RPOINT:   fprintf(file, "RPOINT"); break;
    case MOVE_TO_CARRYING: fprintf(file, "CARRYING"); break;
    case MOVE_TO_ENEMY:    fprintf(file, "ENEMY"); break;
    case MOVE_TO_DEFENDED: fprintf(file, "DEFENDED"); break;
    case MOVE_TO_TARGITEM: fprintf(file, "TARGITEM"); break;
    }
}

#endif

#ifndef SHINE_ENGINE_PATH_CORNER_H
#define SHINE_ENGINE_PATH_CORNER_H

#include "factories/server_objects.h"

enum { MaxAlternateTargets = 10 };
enum AlternateTargetField { TargetName = 0, Unknown04 = 1, TargetWeight = 2 };

// Only the name and weight move. The caller decides whether to reset the count.
static inline void CompactAlternateTargets(CSPathCornerObject* path, const int* used) {
    int count = 0;
    for (int i = 0; i < MaxAlternateTargets; ++i) {
        if (used[i] == 1) {
            path->alternateTargets[count][TargetName] = path->alternateTargets[i][TargetName];
            path->alternateTargets[count][TargetWeight] = path->alternateTargets[i][TargetWeight];
            path->alternateTargetCount = ++count;
        }
    }
}

#endif

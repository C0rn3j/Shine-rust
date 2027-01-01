#include "bsp.h"

extern "C" {
extern double floor(double);
extern MapPlane g_aMapPlanes[];
extern int g_nSplitHint;
extern int FindOrCreateMapPlane(float* normal, float dist);
extern int ClassifyWindingAgainstPlane(MapWinding* w, float* normal, float dist);

int SelectBspSplitPlane(BspBuildNode* node, BspSplitFace* faces) {
    for (int axis = 0; axis < 2; axis++) {
        float dist = (floor(node->aMins[axis] / 1024) + 1) * 1024;
        if (node->aMaxs[axis] > dist) {
            float normal[3];
            normal[0] = normal[1] = normal[2] = 0;
            normal[axis] = 1;
            return FindOrCreateMapPlane(normal, dist);
        }
    }

    int bestScore = -99999;
    BspSplitFace* best = faces;
    BspSplitFace* face;
    for (face = faces; face; face = face->pNext) face->nChecked = 0;
    for (face = faces; face; face = face->pNext) {
        if (face->nChecked) continue;
        MapPlane* plane = &g_aMapPlanes[face->nPlaneIndex];
        int splits, same;
        same = splits = 0;
        for (BspSplitFace* other = faces; other; other = other->pNext) {
            if (other->nPlaneIndex == face->nPlaneIndex) {
                same++;
                other->nChecked = 1;
            } else if (ClassifyWindingAgainstPlane(other->pWinding, plane->aNormal, plane->flDistance) == -2) {
                splits++;
            }
        }
        int score = 5 * (same - splits);
        if (plane->nPlaneType < 3) score += 5;
        score += face->nPriority;
        if (score > bestScore) {
            bestScore = score;
            best = face;
        }
    }
    if (bestScore == -99999) return -1;
#ifdef SHINEMAP_V51
    g_nSplitHint = best->nHint;
#endif
    return best->nPlaneIndex;
}
}

#ifndef SHINEMAP_SLV_TREE_H
#define SHINEMAP_SLV_TREE_H

struct SlvPlane { float normal[3], distance; int type; };
struct SlvLeaf {
    int cluster, area, mins[3], maxs[3], firstFace, faceCount;
    unsigned short firstBrush, brushCount;
    unsigned int contents;
};
struct SlvNode { int plane, children[2], mins[3], maxs[3]; };
struct SlvModel {
    float mins[3], maxs[3], origin[3];
    int root, firstSurface, surfaceCount, firstBrush, brushCount;
};

extern "C" {
extern SlvPlane g_aSlvPlanes[];
extern SlvLeaf g_aSlvLeaves[];
extern SlvNode g_aSlvNodes[];
extern SlvModel g_aSlvModels[];
}
#endif

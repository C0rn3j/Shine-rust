#include "ogl_bsp.h"

extern "C" {
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
uchar DAT_2012ecb8[32000], DAT_201369b8[32000];
}

OGLBspLeaf* OGLBspModel::FindBspLeafContainingPoint(float* point) {
    if (model_type != 5)
        g_pEngine_import->methods->fatal(g_pEngine_import, "CModelBsp::mfPointInLeaf: bad object");
    OGLBspTraversalNode* node = nodes.data;
    while (1) {
        if (node->contents != -1) break;
        OGLPlane* plane = node->plane;
        float distance = plane->normal[2] * point[2] + plane->normal[1] * point[1]
                       + plane->normal[0] * point[0] - plane->distance;
        if (distance > 0) node = node->front;
        else node = node->back;
    }
    return (OGLBspLeaf*)node;
}

void OGLBspModel::DecompressBspVisibilitySet(uchar* input, uchar* output) {
    int bytes = (visibility_header->cluster_count + 7) >> 3;
    uchar* cursor = output;
    do {
        if (*input) {
            *cursor++ = *input++;
        } else {
            int count = input[1];
            if (!count)
                g_pEngine_import->methods->fatal(g_pEngine_import,
                    "CModelBsp::mfDecompressVis: 0 repeat");
            input += 2;
            if (count) {
                memset(cursor, 0, count);
                cursor += count;
            }
        }
    } while (cursor - output < bytes);
}

uchar* OGLBspModel::GetBspClusterPvs(int cluster) {
    if (cluster == -1 || !visibility_header)
        memset(DAT_201369b8, 255, (visibility_cluster_count + 7) >> 3);
    else
        DecompressBspVisibilitySet(visibility + visibility_header->offsets[cluster].pvs, DAT_201369b8);
    return DAT_201369b8;
}

uchar* OGLBspModel::GetBspClusterPhs(int cluster) {
    if (cluster == -1 || !visibility_header)
        memset(DAT_2012ecb8, 255, (visibility_cluster_count + 7) >> 3);
    else
        DecompressBspVisibilitySet(visibility + visibility_header->offsets[cluster].phs, DAT_2012ecb8);
    return DAT_2012ecb8;
}

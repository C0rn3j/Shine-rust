#include "ogl_bsp.h"

extern "C" {
int g_nBsp_pvs_cluster_stamp, DAT_204bd5cc;
}

void OGLRenderer::UpdateBspPotentialVisibility() {
    if (g_OGLViewState.flags & 4) {
        OGLBspLeaf* leaf = g_pBsp_world->FindBspLeafContainingPoint(g_OGLViewState.visibility_origin);
        int cluster = leaf->cluster;
        if (sentinel_4314 == cluster) return;
        sky_leaf = leaf;
        sentinel_4314 = cluster;
        ++DAT_204bd5cc;
        if (!g_cvar_r_NoVis.integer_value && g_pBsp_world->visibility) {
            uchar* pvs = g_pBsp_world->GetBspClusterPvs(sentinel_4314);
            leaf = g_pBsp_world->leaves.data;
            for (int i = 0; i < g_pBsp_world->leaf_count; ++i, ++leaf) {
                int cluster = leaf->cluster;
                if (cluster == -1 || !(pvs[cluster >> 3] & (1 << (cluster & 7)))) continue;
                OGLBspTraversalNode* node = leaf;
                while (node && node->alternate_visibility_stamp != DAT_204bd5cc) {
                    node->alternate_visibility_stamp = DAT_204bd5cc;
                    node = node->parent;
                }
            }
        } else {
            // The alternate no-PVS path writes the primary stamp in the shipped DLL.
            for (int i = 0; i < g_pBsp_world->leaf_count; ++i)
                g_pBsp_world->leaves[i].visibility_stamp = DAT_204bd5cc;
            for (i = 0; i < g_pBsp_world->node_count; ++i)
                g_pBsp_world->nodes[i].visibility_stamp = DAT_204bd5cc;
        }
        return;
    }

    if (g_cvar_r_LockPVS.integer_value) return;
    OGLBspLeaf* leaf = g_pBsp_world->FindBspLeafContainingPoint(g_OGLViewState.visibility_origin);
    int cluster = leaf->cluster;
    if (sentinel_430c == cluster && !(g_OGLRenderFrameInput.flags & 0x100)) return;
    view_leaf = leaf;
    sentinel_430c = cluster;
    ++g_nBsp_pvs_cluster_stamp;
    if (!g_cvar_r_NoVis.integer_value && g_pBsp_world->visibility) {
        uchar* pvs = g_pBsp_world->GetBspClusterPvs(sentinel_430c);
        leaf = g_pBsp_world->leaves.data;
        for (int i = 0; i < g_pBsp_world->leaf_count; ++i, ++leaf) {
            int cluster = leaf->cluster;
            if (cluster == -1 || !(pvs[cluster >> 3] & (1 << (cluster & 7)))) continue;
            int area = leaf->area;
            if (!(g_OGLRenderFrameInput.area_mask[area >> 3] & (1 << (area & 7)))) continue;
            OGLBspTraversalNode* node = leaf;
            while (node && node->visibility_stamp != g_nBsp_pvs_cluster_stamp) {
                node->visibility_stamp = g_nBsp_pvs_cluster_stamp;
                node = node->parent;
            }
        }
    } else {
        for (int i = 0; i < g_pBsp_world->leaf_count; ++i)
            g_pBsp_world->leaves[i].visibility_stamp = g_nBsp_pvs_cluster_stamp;
        for (i = 0; i < g_pBsp_world->node_count; ++i)
            g_pBsp_world->nodes[i].visibility_stamp = g_nBsp_pvs_cluster_stamp;
    }
}

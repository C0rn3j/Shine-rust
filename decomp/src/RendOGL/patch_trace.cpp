#include "ogl_curv_world.h"
#include "ogl_terrain.h"
#include "ogl_trace.h"

extern "C" double __cdecl fabs(double);
#pragma intrinsic(fabs)

// 0x20034fb0: CM_TraceThroughPatchCollide (Q3 cm_patch.c cached path)
void CCurvWorld::TracePatchFacetsCached(OGLTerrainTraceWork* tw, float* start, float* end,
                                      OGLTraceResult* trace, OGLPatchCollisionMesh* pc) {
    int i, j;
    int sides[2048];
    float fracs[2048];

    OGLTerrainCollisionPlane* p = pc->planes;
    int count = pc->plane_count;
    for (i = 0; i < count; i++, p++) {
        float offset = (tw->offsets[p->sign_mask][0] * p->normal[0]
                     + tw->offsets[p->sign_mask][1] * p->normal[1]
                     + tw->offsets[p->sign_mask][2] * p->normal[2]);
        float d1 = (start[0] * p->normal[0] + start[1] * p->normal[1] + start[2] * p->normal[2] - p->distance + offset);
        float d2 = end[0] * p->normal[0] + end[1] * p->normal[1] + end[2] * p->normal[2] - p->distance + offset;
        if (d1 <= 0.0f) sides[i] = 0; else sides[i] = 1;
        if (d1 == d2) {
            fracs[i] = 99999.0f;
        } else {
            fracs[i] = d1 / (d1 - d2);
            if (fracs[i] <= 0.0f) fracs[i] = 99999.0f;
        }
    }

    OGLPatchCollisionFacet* facet = pc->facets;
    for (i = 0; i < pc->facet_count; i++, facet++) {
        int si = facet->surface_plane_index;
        if (!sides[si]) continue;
        float f = fracs[si];
        if (f < 0.0f || f > trace->fraction) continue;
        for (j = 0; j < facet->border_count; j++) {
            int bi = facet->border_planes[j];
            if (sides[bi] ^ facet->border_inward[j]) {
                if (fracs[bi] > f) break;
            } else {
                if (fracs[bi] < f) break;
            }
        }
        if (j == facet->border_count) {
            p = pc->planes + si;
            float offset = tw->offsets[p->sign_mask][0] * p->normal[0]
                         + tw->offsets[p->sign_mask][1] * p->normal[1]
                         + tw->offsets[p->sign_mask][2] * p->normal[2];
            float d1 = start[0] * p->normal[0] + start[1] * p->normal[1] + start[2] * p->normal[2] - p->distance + offset;
            float d2 = end[0] * p->normal[0] + end[1] * p->normal[1] + end[2] * p->normal[2] - p->distance + offset;
            trace->fraction = (d1 - 0.125) / (d1 - d2);
            if (trace->fraction < 0.0f) trace->fraction = 0.0f;
            trace->plane.normal[0] = p->normal[0];
            trace->plane.normal[1] = p->normal[1];
            trace->plane.normal[2] = p->normal[2];
            trace->plane.distance = p->distance;
            trace->plane.normal_table_index = (uchar)p->normal_table_index;
        }
    }
}

// 0x20035260: CM_TraceThroughPatchCollide (Q3 cm_patch.c)
void CCurvWorld::TracePatchCollisionFacets(OGLTerrainTraceWork* tw, float* start, float* end,
                                           OGLTraceResult* trace, OGLPatchCollisionMesh* pc, int use_cache) {
    if (!pc) return;
    if (use_cache) {
        TracePatchFacetsCached(tw, start, end, trace, pc);
        return;
    }

    float enterFrac, leaveFrac;
    OGLPatchCollisionFacet* facet = pc->facets;
    for (int i = 0; i < pc->facet_count; i++, facet++) {
        enterFrac = -1.0f;
        leaveFrac = 1.0f;
        int hitnum = -1;
        int enterUpdated;

        OGLTerrainCollisionPlane* p = pc->planes + facet->surface_plane_index;
        OGLTerrainCollisionPlane plane, hitplane;
        plane.normal[0] = p->normal[0];
        plane.normal[1] = p->normal[1];
        plane.normal[2] = p->normal[2];
        plane.distance = p->distance - (tw->offsets[p->sign_mask][0] * plane.normal[0]
                            + tw->offsets[p->sign_mask][1] * plane.normal[1]
                            + tw->offsets[p->sign_mask][2] * plane.normal[2]);
        plane.normal_table_index = p->normal_table_index;

        if (!ClipTraceIntervalAgainstPlane(plane.normal, start, end, &enterFrac, &leaveFrac, &enterUpdated))
            continue;
        if (enterUpdated) {
            hitplane = plane;
        }

        int j;
        for (j = 0; j < facet->border_count; j++) {
            OGLTerrainCollisionPlane* bp = pc->planes + facet->border_planes[j];
            // The inverted path keeps the previous normal table index.
            if (facet->border_inward[j]) {
                plane.normal[0] = -bp->normal[0];
                plane.normal[1] = -bp->normal[1];
                plane.normal[2] = -bp->normal[2];
                plane.distance = -bp->distance;
            } else {
                plane = *bp;
            }
            plane.distance += (float)fabs(tw->offsets[bp->sign_mask][0] * plane.normal[0]
                                  + tw->offsets[bp->sign_mask][1] * plane.normal[1]
                                  + tw->offsets[bp->sign_mask][2] * plane.normal[2]);
            if (!ClipTraceIntervalAgainstPlane(plane.normal, start, end, &enterFrac, &leaveFrac, &enterUpdated))
                break;
            if (enterUpdated) {
                hitplane = plane;
                hitnum = j;
            }
        }
        if (j < facet->border_count) continue;
        if (hitnum == facet->border_count - 1) continue;
        if (enterFrac < leaveFrac && enterFrac >= 0.0f && enterFrac < trace->fraction) {
            trace->fraction = enterFrac;
            trace->plane.normal[0] = hitplane.normal[0];
            trace->plane.normal[1] = hitplane.normal[1];
            trace->plane.normal[2] = hitplane.normal[2];
            trace->plane.distance = hitplane.distance;
            trace->plane.normal_table_index = (uchar)hitplane.normal_table_index;
        }
    }
}

extern "C" OGLPlane g_sPatchBestContactPlane;

// 0x20035520: CM_PositionTestInPatchCollide (Q3 cm_patch.c)
int CCurvWorld::TestBoxAgainstPatchCollision(OGLTerrainTraceWork* tw, float* origin,
                                           OGLPatchCollisionMesh* pc,
                                           OGLPlane** out_best_plane, float* out_best_depth) {
    int i, j;
    int sides[2048];

    if (!pc) return 0;
    for (i = 0; i < 3; i++) {
        if (tw->mins[i] > pc->maxs[i]) return 0;
        if (tw->maxs[i] < pc->mins[i]) return 0;
    }

    OGLTerrainCollisionPlane* planes = pc->planes;
    int planeCount = pc->plane_count;
    for (i = 0; i < planeCount; i++) {
        int* side = &sides[i];
        OGLTerrainCollisionPlane* p = &pc->planes[i];
        float originX = origin[0];
        float yProduct = origin[1] * p->normal[1];
        const float& d = originX * p->normal[0] + yProduct + origin[2] * p->normal[2] - p->distance;
        const float& offset = (float)fabs(tw->offsets[p->sign_mask][0] * p->normal[0]
                                 + tw->offsets[p->sign_mask][1] * p->normal[1]
                                 + tw->offsets[p->sign_mask][2] * p->normal[2]);
        if (d < -offset)
            *side = 0;
        else if (d > offset)
            *side = 1;
        else
            *side = 2;
    }

    OGLPatchCollisionFacet* facet = pc->facets;
    int count = pc->facet_count;
    for (i = 0; i < count; i++, facet++) {
        if (sides[facet->surface_plane_index] != 2) continue;
        for (j = 0; j < facet->border_count; j++) {
            int side = sides[facet->border_planes[j]];
            if (side != 2 && (side ^ facet->border_inward[j]))
                break;
        }
        if (j == facet->border_count) {
            if (out_best_plane && out_best_depth) {
                int best_idx = 0;
                float best_depth = -1000000.0f;
                // Restart at the first contact and select the shallowest penetration.
                for (facet = pc->facets + i; i < count; i++, facet++) {
                    int si = facet->surface_plane_index;
                    if (sides[si] != 2) continue;
                    for (j = 0; j < facet->border_count; j++) {
                        if (sides[facet->border_planes[j]] == 1) break;
                    }
                    if (j == facet->border_count) {
                        OGLTerrainCollisionPlane* p = &planes[si];
                        float originY = origin[1];
                        const float& dist = origin[0] * p->normal[0] + originY * p->normal[1] + origin[2] * p->normal[2] - p->distance;
                        const float& offset = (float)fabs(tw->offsets[p->sign_mask][0] * p->normal[0]
                                            + tw->offsets[p->sign_mask][1] * p->normal[1]
                                            + tw->offsets[p->sign_mask][2] * p->normal[2]);
                        float d = dist - offset;
                        if (d <= 0.0f && d > best_depth) {
                            best_depth = d;
                            best_idx = si;
                        }
                    }
                }
                if (best_depth > -15.0f && (!*out_best_plane || best_depth > *out_best_depth)) {
                    g_sPatchBestContactPlane.normal_table_index = (uchar)planes[best_idx].normal_table_index;
                    g_sPatchBestContactPlane.distance = pc->planes[best_idx].distance;
                    g_sPatchBestContactPlane.sign_bits = (uchar)pc->planes[best_idx].sign_mask;
                    g_sPatchBestContactPlane.normal[0] = pc->planes[best_idx].normal[0];
                    g_sPatchBestContactPlane.normal[1] = pc->planes[best_idx].normal[1];
                    g_sPatchBestContactPlane.normal[2] = pc->planes[best_idx].normal[2];
                    *out_best_plane = &g_sPatchBestContactPlane;
                    *out_best_depth = best_depth;
                }
            }
            return 1;
        }
    }
    return 0;
}

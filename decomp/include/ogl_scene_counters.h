#ifndef SHINE_DECOMP_OGL_SCENE_COUNTERS_H
#define SHINE_DECOMP_OGL_SCENE_COUNTERS_H

struct OGLModelCounters {
    int vertices, indices, updated, queued, bones;
};
struct OGLClientPolygonCounters {
    int tested, rendered, vertices, indices;
};
struct OGLParticleCounters {
    int sprays_added, sprays_rendered, particles, vertices, indices;
};

extern "C" {
extern OGLModelCounters g_model_counters;
extern OGLClientPolygonCounters g_client_polygon_counters;
extern OGLParticleCounters g_particle_counters;
extern int DAT_203c06e0[10], DAT_203c0748[6], DAT_203c0760[4], DAT_20214668[12];
extern int g_nPoly_blend_occluding_count[6];
}

#endif

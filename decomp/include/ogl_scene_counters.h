#ifndef SHINE_DECOMP_OGL_SCENE_COUNTERS_H
#define SHINE_DECOMP_OGL_SCENE_COUNTERS_H

struct OGLModelCounters {
    int unknown_00, unknown_04, updated, queued, unknown_10;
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
}

#endif

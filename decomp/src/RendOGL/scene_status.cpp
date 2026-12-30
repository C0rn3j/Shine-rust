#include "ogl_renderer.h"
#include "ogl_scene_counters.h"

extern "C" {
extern OGLRenderer* g_pRenderer;
extern int* g_pScreen_cursor_x;
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);

// Each line resets only X. The font renderer advances the vertical cursor.
static __forceinline void StatusLine(char* text, const char* format, const int& value) {
    *g_pScreen_cursor_x = 4;
    sprintf(text, format, value);
    g_pRenderer->DrawFormattedFontText((int)text, 3, -1, 1);
}

static __forceinline void StatusTitle(const char* title) {
    *g_pScreen_cursor_x = 4;
    g_pRenderer->DrawFormattedFontText((int)title, 3, -1, 1);
}

void DrawModelStatusOverlay() {
    char text[1024];
    StatusLine(text, "Num Indices: %i\n", g_model_counters.indices);
    StatusLine(text, "Num Verts: %i\n", g_model_counters.vertices);
    StatusLine(text, "Num Rend. Bones: %i\n", g_model_counters.bones);
    StatusLine(text, "Num Rend. Models: %i\n", g_model_counters.queued);
    StatusLine(text, "Num BSP Occluded Models: %i\n", g_model_counters.updated);
    StatusTitle("\nModel status info:\n");
}

void DrawTerrainStatusOverlay() {
    char text[1024];
    StatusLine(text, "Use Pools: %i\n", DAT_20214668[8]);
    for (int lod = 4; lod >= 0; --lod) {
        *g_pScreen_cursor_x = 4;
        sprintf(text, "Num VertPools for Lod (%d): %i\n", lod, DAT_20214668[3 + lod]);
        g_pRenderer->DrawFormattedFontText((int)text, 3, -1, 1);
    }
    StatusLine(text, "Num Rendered Tris: %i\n", DAT_20214668[1]);
    StatusLine(text, "Num Visible Sectors: %i\n", DAT_20214668[2]);
    StatusTitle("\nTerrains status info:\n");
}

void DrawClientPolygonStatusOverlay() {
    char text[1024];
    StatusLine(text, "Num Indices: %i\n", g_client_polygon_counters.indices);
    StatusLine(text, "Num Verts: %i\n", g_client_polygon_counters.vertices);
    StatusLine(text, "Num Render Client Polys: %i\n", g_client_polygon_counters.rendered);
    StatusLine(text, "Num Occluded Client Polys: %i\n", g_client_polygon_counters.tested);
    StatusTitle("\nClient Polygons status info:\n");
}

void DrawCurveStatusOverlay() {
    char text[1024];
    StatusLine(text, "Num Indices: %i\n", DAT_203c06e0[3]);
    StatusLine(text, "Num Verts: %i\n", DAT_203c06e0[2]);
    StatusLine(text, "BBox Clip: %i\n", DAT_203c06e0[8]);
    StatusLine(text, "BBox In: %i\n", DAT_203c06e0[7]);
    StatusLine(text, "BBox Out: %i\n", DAT_203c06e0[9]);
    StatusLine(text, "Sphere Clip: %i\n", DAT_203c06e0[5]);
    StatusLine(text, "Sphere In: %i\n", DAT_203c06e0[4]);
    StatusLine(text, "Sphere Out: %i\n", DAT_203c06e0[6]);
    StatusLine(text, "Num Render Curves: %i\n", DAT_203c06e0[1]);
    StatusLine(text, "Num BSP Occlude Curves: %i\n", DAT_203c06e0[0]);
    StatusTitle("\nCurves status info:\n");
}

void DrawParticleStatusOverlay() {
    char text[1024];
    StatusLine(text, "Num Indices: %i\n", g_particle_counters.indices);
    StatusLine(text, "Num Verts: %i\n", g_particle_counters.vertices);
    StatusLine(text, "Num Render Particles: %i\n", g_particle_counters.particles);
    StatusLine(text, "Num Render Particle Sprays: %i\n", g_particle_counters.sprays_rendered);
    StatusLine(text, "Num Added Particle Sprays: %i\n", g_particle_counters.sprays_added);
    StatusTitle("\nParticles status info:\n");
}

void DrawBlendedPolygonStatusOverlay() {
    char text[1024];
    StatusLine(text, "Num Indices: %i\n", g_nPoly_blend_occluding_count[5]);
    StatusLine(text, "Num Verts: %i\n", g_nPoly_blend_occluding_count[4]);
    StatusLine(text, "Num Render AnimPolys: %i\n", g_nPoly_blend_occluding_count[3]);
    StatusLine(text, "Num Occluding AnimPolys: %i\n", g_nPoly_blend_occluding_count[2]);
    StatusLine(text, "Num Render Polys: %i\n", g_nPoly_blend_occluding_count[1]);
    StatusLine(text, "Num Occluding Polys: %i\n", g_nPoly_blend_occluding_count[0]);
    StatusTitle("\nBlended Polygons status info:\n");
}

void DrawPolygonDetailStatusOverlay() {
    char text[1024];
    StatusLine(text, "Num Indices: %i\n", DAT_203c0748[5]);
    StatusLine(text, "Num Verts: %i\n", DAT_203c0748[4]);
    StatusLine(text, "Num Rend. Details: %i\n", DAT_203c0748[3]);
    StatusLine(text, "Num Calc. Details: %i\n", DAT_203c0748[2]);
    StatusLine(text, "Num Rend Polys: %i\n", DAT_203c0748[1]);
    StatusLine(text, "Num BSP Occluded Polys: %i\n", DAT_203c0748[0]);
    StatusTitle("\nPolys status info:\n");
}

void DrawTriangleMeshStatusOverlay() {
    char text[1024];
    StatusLine(text, "Num Indices: %i\n", DAT_203c0760[3]);
    StatusLine(text, "Num Verts: %i\n", DAT_203c0760[2]);
    StatusLine(text, "Num Rend. Meshs: %i\n", DAT_203c0760[1]);
    StatusLine(text, "Num Occlude Meshs: %i\n", DAT_203c0760[0]);
    StatusTitle("\nTriMeshs status info:\n");
}
}

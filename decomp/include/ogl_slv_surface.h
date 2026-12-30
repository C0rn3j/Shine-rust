#ifndef SHINE_DECOMP_OGL_SLV_SURFACE_H
#define SHINE_DECOMP_OGL_SLV_SURFACE_H

struct SlvDiskSurfaceKeyFields {
    int texture_info, fog, surface_type;
    int first_vertex, vertex_count, first_index, index_count;
    int alternate_first_vertex, alternate_vertex_count, alternate_first_index, alternate_index_count;
    int lightmap, lightmap_x, lightmap_y, lightmap_width, lightmap_height;
    float origin[3], vector0[3], vector1[3], normal[3];
    int style_count, light_style_index, set_surface_flag, plane_index;
    // Flare surfaces reuse the patch dimensions as light style indices.
    int patch_width, patch_height;
};
typedef char CheckSlvSurfaceSize[sizeof(SlvDiskSurfaceKeyFields) == 136 ? 1 : -1];

#endif

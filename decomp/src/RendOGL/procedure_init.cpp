#define OGL_INLINE_PROC_INIT
#include "ogl_proc_init.h"
#include "ogl_water_init.h"

OGLSparksProcedure::OGLSparksProcedure() {
    cached_heat = -1;
    bFirst_frame_flag = 1;
    nSpark_kind = 0;
    aSpark_template_params[0] = 0;
    aSpark_template_params[1] = 0;
    aSpark_template_params[2] = 0;
    aSpark_template_params[3] = 0;
    aSpark_template_params[4] = 0;
    aSpark_template_params[5] = 0;
    aSpark_template_params[6] = 0;
    aSpark_template_params[7] = 0;
    nSpark_symmetry_count = 0;
    active_limit = 0;
    active_count = 0;
    start_x = 0;
    start_y = 0;
    heat = 0;
    nFilter_variant = 0;
}

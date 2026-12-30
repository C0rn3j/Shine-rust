#include "ogl_lightmap.h"
#include "ogl_flare.h"
#include "ogl_scene_object.h"
#include "ogl_slv_surface.h"
#include "ogl_tagged_new.h"

extern "C" void (__cdecl *g_pfnEngine_copy_lightstyle)(int, int);

void* OGLLightFlareElement::EmitInstance(int effect, int surface, int source) {
    OGLLightFlareInstance* flare = new OGLLightFlareInstance;
    SlvDiskSurfaceKeyFields* disk = (SlvDiskSurfaceKeyFields*)source;
    float origin[3];
    origin[0] = disk->origin[0];
    origin[1] = disk->origin[1];
    origin[2] = disk->origin[2];
    flare->normal[0] = disk->normal[0];
    flare->normal[1] = disk->normal[1];
    flare->normal[2] = disk->normal[2];
    flare->color[0] = disk->vector0[0];
    flare->color[1] = disk->vector0[1];
    flare->color[2] = disk->vector0[2];
    flare->color[3] = 1;
    flare->light_style = disk->patch_height;
    if (!(((OGLEffector*)effect)->flags & 0x20) && disk->patch_height >= 128) {
        if (disk->patch_height != disk->patch_width)
            g_pfnEngine_copy_lightstyle(disk->patch_width, disk->patch_height);
        flare->secondary_light_style = disk->patch_height;
    }
    flare->fade_start = 0;
    flare->fade_end = 0;
    for (int i = 0; i < 8; ++i) {
        flare->views[i].visible = 0;
        flare->views[i].transition = 0;
        flare->views[i].frame = -1;
    }
    OGLSceneObject* object = new ("new CCObject") OGLSceneObject;
    object->origin[0] = origin[0];
    object->origin[1] = origin[1];
    object->origin[2] = origin[2];
    object->render_flags = 0x80;
    object->aRender_axis[8] = object->aRender_axis[4] = object->aRender_axis[0] = 1;
    object->light_flare = flare;
    ((OGLBspSurfaceLightmap*)surface)->client = object;
    return flare;
}

#include "ogl_proc.h"
#include "ogl_texture.h"

extern "C" double __cdecl sin(double);
extern "C" double __cdecl cos(double);
#pragma intrinsic(sin, cos)

void OGLGlassProcedure::UpdateGlassPanningAndWarp(float dt) {
    if (!glass_texture || !texture || width != texture->width || height != texture->height) return;
    AdvanceGlassPanning(dt);
    int x = (int)effective_x, y = (int)effective_y;
    if (x != last_x || y != last_y || force_update) {
        last_x = (float)x;
        last_y = (float)y;
        if (!move_glass) WarpGlassTextureStaticOffsets();
        else WarpGlassTextureMovingOffsets();
        force_update = 0;
    }
}

void OGLGlassProcedure::AdvanceGlassPanning(float dt) {
    elapsed += dt * 1200.0f;
    pan_x -= (horizontal_speed + 128) * dt * 2;
    pan_y += (vertical_speed + 128) * dt * 2;
    switch (panning_style) {
    case 0:
        effective_x = pan_x;
        effective_y = pan_y;
        break;
    case 1:
        effective_x = pan_x + (int)((float)sin((frequency + 1) * elapsed * 0.0012) * (amplitude + 1));
        effective_y = pan_y + (int)((float)cos((frequency + 1) * elapsed * 0.0012) * (amplitude + 1));
        break;
    case 2:
        effective_x = pan_x + (int)((float)sin((frequency + 1) * elapsed * 0.0012) * (amplitude + 1));
        effective_y = pan_y + (int)((float)cos((frequency + 1) * elapsed * 0.0011) * (amplitude + 1));
        break;
    case 3:
        effective_x = pan_x + (int)((float)sin((frequency + 1) * elapsed * 0.0012) * (amplitude + 1) * 0.5f);
        effective_y = pan_y;
        break;
    case 4:
        effective_x = pan_x;
        effective_y = pan_y + (int)((float)cos((frequency + 1) * elapsed * 0.0012) * (amplitude + 1) * 0.5f);
        break;
    }
}

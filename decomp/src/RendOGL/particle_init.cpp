#include "ogl_types.h"

// Inferred owner of the empty CRT initializer between the particle movement
// and spawn routines. Collision calls OGLVec3::CopyThreeWordsProcedural on it.
extern "C" {
OGLVec3 g_afParticle_collision_pos;
}

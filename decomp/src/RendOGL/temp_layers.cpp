#include "ogl_array.h"

struct OGLTextureLayer;
struct OGLEffectorLayer {
    OGLTArray<OGLTextureLayer> texture_layers;
    uchar remaining_fields[44];
};
typedef char CheckLayerSize[sizeof(OGLEffectorLayer) == 56 ? 1 : -1];

extern "C" {
OGLEffectorLayer g_aTemp_effector_layers[32];
}

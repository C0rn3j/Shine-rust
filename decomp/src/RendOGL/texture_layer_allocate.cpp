#include "ogl_texture.h"
#include "ogl_tagged_new.h"

OGLTextureLayer::OGLTextureLayer() {}

void OGLTextureLayerArray::AppendNewTextureLayers(int n) {
    for (int i = 0; i < n; ++i) Append(new ("new STexLayer") OGLTextureLayer);
    Shrink();
}

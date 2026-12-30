#include "ogl_grid.h"

extern "C" double __cdecl sqrt(double);
#pragma intrinsic(sqrt)

struct OGLHeightGrid {
    int width, height;
    uchar* pixels;
    int operator()(int x, int y) const { return pixels[y * width + x]; }
};

inline OGLStride12Grid::Cell OGLStride12Grid::Cell::Normalized() const {
    Cell result = *this;
    float sum = 0;
    for (int i = 0; i < 3; ++i) sum += values[i] * values[i];
    float length = (float)sqrt(sum);
    if (length > .00001f)
        for (i = 0; i < 3; ++i) result.values[i] /= length;
    return result;
}

static inline void ResizeNormals(OGLStride12Grid& grid, int w, int h) {
    if (grid.width == w && grid.height == h) return;
    delete[] grid.items;
    grid.width = w;
    grid.height = h;
    grid.items = new OGLStride12Grid::Cell[w * h];
}

extern "C" void __cdecl BuildHeightmapNormalVectorMipChain(
    OGLHeightGrid& input, OGLStride12Grid** output, int* levels, float sx, float sy, float sz) {
    int w = input.width, h = input.height;
    OGLStride12Grid normals;
    if (!sx || !sy || !sz) {
        sx = (float)w / h;
        if (sx < 1) {
            sy = 1 / sx;
            sx = 1;
        } else sy = 1;
        sz = 1;
    }
    ResizeNormals(normals, w, h);
    for (int x = 1; x < w - 1; ++x) {
        for (int y = 1; y < h - 1; ++y) {
            float dx = (input(x + 1, y) - input(x - 1, y)) * (1.f / 255);
            float dy = (input(x, y + 1) - input(x, y - 1)) * (1.f / 255);
            OGLStride12Grid::Cell n;
            n.values[0] = -2 * dx;
            n.values[1] = -2 * dy;
            n.values[2] = 4;
            n.values[0] *= sx;
            n.values[1] *= sy;
            n.values[2] *= sz;
            normals(x, y) = n.Normalized();
        }
    }
    for (x = 0; x < w; ++x) {
        normals(x, 0) = normals(x, 1);
        normals(x, h - 1) = normals(x, h - 2);
    }
    for (int y = 0; y < h; ++y) {
        normals(0, y) = normals(1, y);
        normals(w - 1, y) = normals(w - 2, y);
    }
    if (w != h || (w != 1 && w != 2 && w != 4 && w != 8 && w != 16 && w != 32 &&
                   w != 64 && w != 128 && w != 256 && w != 512 && w != 1024)) {
        *levels = 1;
        *output = new OGLStride12Grid[1];
        ResizeNormals(**output, w, h);
        **output = normals;
        // 0x2006d352: the original falls through and replaces this allocation.
    }
    *levels = 0;
    for (int size = w; size; size >>= 1) ++*levels;
    *output = new OGLStride12Grid[*levels];
    **output = normals;
    for (int level = 1; level < *levels; ++level) {
        size = w >> level;
        OGLStride12Grid& grid = (*output)[level];
        OGLStride12Grid& prev = (*output)[level - 1];
        ResizeNormals(grid, size, size);
        for (y = 0; y < size; ++y) {
            for (x = 0; x < size; ++x) {
                grid(x, y) = (prev(2*x, 2*y) + prev(2*x+1, 2*y) +
                              prev(2*x+1, 2*y+1) + prev(2*x, 2*y+1)).Normalized();
            }
        }
    }
}

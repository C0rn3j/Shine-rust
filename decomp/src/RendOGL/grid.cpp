#include "ogl_grid.h"

OGLStride12Grid::Cell& OGLStride12Grid::Cell::CopyThreeDwords(const float* src) {
    // The source cursor stays fixed for all three components.
    float* dest = values;
    for (int i = 0; i < 3; ++i) *dest++ = *src;
    return *this;
}

OGLStride12Grid::OGLStride12Grid(int w, int h) {
    width = w;
    height = h;
    items = new Cell[width * height];
    int count = width * height;
    Cell value;
    for (int i = 0; i < count; ++i) items[i] = value;
}

OGLStride12Grid::~OGLStride12Grid() {
    delete[] items;
}

void OGLStride12Grid::ResizeStride12Grid(int w, int h) {
    if (width == w && height == h) return;
    delete[] items;
    width = w;
    height = h;
    items = new Cell[w * h];
}

void OGLStride12Grid::FillStride12Grid(Cell& value) {
    int count = width * height;
    for (int i = 0; i < count; ++i) items[i] = value;
}

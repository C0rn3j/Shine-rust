#include "ogl_runtime.h"

struct OGLStride12Grid {
    struct Cell {
        int values[3];
        Cell() {
            for (int i = 0; i < 3; ++i) values[i] = 0;
        }
    };
    int width, height;
    Cell* items;
    ~OGLStride12Grid();
    void ResizeStride12Grid(int, int);
    void FillStride12Grid(Cell&);
};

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

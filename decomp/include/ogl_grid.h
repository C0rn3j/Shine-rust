#ifndef SHINE_DECOMP_OGL_GRID_H
#define SHINE_DECOMP_OGL_GRID_H

#include "ogl_runtime.h"

struct OGLStride12Grid {
    struct Cell {
        float values[3];
        Cell& CopyThreeDwords(const float*);
        Cell() {
            float zero = 0;
            CopyThreeDwords(&zero);
        }
        Cell operator+(const Cell& other) const {
            Cell result = *this;
            for (int i = 0; i < 3; ++i) result.values[i] += other.values[i];
            return result;
        }
        Cell Normalized() const;
    };
    int width, height;
    Cell* items;
    OGLStride12Grid(int = 1, int = 1);
    ~OGLStride12Grid();
    void ResizeStride12Grid(int, int);
    void FillStride12Grid(Cell&);
    Cell& operator()(int x, int y) { return items[y * width + x]; }
    OGLStride12Grid& operator=(const OGLStride12Grid& other) {
        if (width != other.width || height != other.height)
            ResizeStride12Grid(other.width, other.height);
        int count = width * height;
        for (int i = 0; i < count; ++i) items[i] = other.items[i];
        return *this;
    }
};

#endif

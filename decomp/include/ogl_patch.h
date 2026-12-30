#ifndef SHINE_DECOMP_OGL_PATCH_H
#define SHINE_DECOMP_OGL_PATCH_H

struct OGLPatchGrid {
    // The width index is the outer subscript (stride 0x60c).
    int width, height, wrap_width, wrap_height;
    float points[129][129][3];
};
typedef char CheckPatchGridSize[sizeof(OGLPatchGrid) == 199708 ? 1 : -1];

struct OGLWinding {
    int point_count;
    float points[1][3]; // Allocation extends to the requested point capacity.
};

extern "C" {
void __stdcall TransposePatchCollisionGrid(OGLPatchGrid*);
void __stdcall SubdividePatchCollisionGridRows(OGLPatchGrid*);
void __stdcall RemoveCoincidentPatchGridRows(OGLPatchGrid*);
int __stdcall ComparePatchPlanesWithFlip(float*, float*, int*);
void __stdcall ComputeWindingBounds(OGLWinding*, float*, float*);
}

#endif

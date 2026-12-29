#ifndef SHINE_DECOMP_OGL_TYPES_H
#define SHINE_DECOMP_OGL_TYPES_H

typedef unsigned char uchar;
typedef unsigned int uint;

struct OGLPlane {
    float normal[3];
    float distance;
    uchar axial_type;
    uchar sign_bits;
    uchar normal_table_index;
    uchar _pad;
};

// VC6-compatible compile-time size check for OGLPlane (20 bytes).
typedef char OGLPlane_size_check[(sizeof(OGLPlane) == 20) ? 1 : -1];

#endif

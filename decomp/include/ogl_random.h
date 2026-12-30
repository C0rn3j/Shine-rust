#ifndef SHINE_DECOMP_OGL_RANDOM_H
#define SHINE_DECOMP_OGL_RANDOM_H

struct OGLProceduralRandom {
    double seed;
    OGLProceduralRandom() : seed(1.0) {}
    double Next();
};

#endif

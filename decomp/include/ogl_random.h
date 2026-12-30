#ifndef SHINE_DECOMP_OGL_RANDOM_H
#define SHINE_DECOMP_OGL_RANDOM_H

struct OGLProceduralRandom {
    double seed;
    OGLProceduralRandom() : seed(1.0) {}
    double Next();
};

struct OGLProceduralRandomTreeNode {
    float value;
    OGLProceduralRandomTreeNode* child[2];
    OGLProceduralRandomTreeNode();
    ~OGLProceduralRandomTreeNode();
    OGLProceduralRandomTreeNode* Child0();
    OGLProceduralRandomTreeNode* Child1();
};

#endif

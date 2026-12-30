#include "ogl_runtime.h"
#include "ogl_random.h"

OGLProceduralRandom g_proceduralRandom;

struct OGLProceduralRandomTreeNode {
    float value;
    OGLProceduralRandomTreeNode* child[2];
    OGLProceduralRandomTreeNode();
    ~OGLProceduralRandomTreeNode();
    OGLProceduralRandomTreeNode* Child0();
    OGLProceduralRandomTreeNode* Child1();
};

OGLProceduralRandomTreeNode::OGLProceduralRandomTreeNode() {
    child[0] = 0;
    child[1] = 0;
    value = (float)g_proceduralRandom.Next();
}

OGLProceduralRandomTreeNode::~OGLProceduralRandomTreeNode() {
    delete child[0];
    delete child[1];
}

OGLProceduralRandomTreeNode* OGLProceduralRandomTreeNode::Child0() {
    if (!child[0]) child[0] = new OGLProceduralRandomTreeNode;
    return child[0];
}

OGLProceduralRandomTreeNode* OGLProceduralRandomTreeNode::Child1() {
    if (!child[1]) child[1] = new OGLProceduralRandomTreeNode;
    return child[1];
}

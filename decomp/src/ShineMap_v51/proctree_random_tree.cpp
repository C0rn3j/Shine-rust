#define PROCTREE_USE_CRT_NEW
#include "../ShineMap/proctree.h"

// @va sym=_$E2 name=FUN_004472a0 v51=0x004472a0
ProcRandom g_proceduralRandom;

// @va name=ProcTree_SeedRandom v51=0x004472c0
ProcRandomTreeNode::ProcRandomTreeNode() {
    child[0] = 0;
    child[1] = 0;
    value = (float)g_proceduralRandom.Next();
}

// @va name=ProcTree_FreeSubtree v51=0x004472e0
ProcRandomTreeNode::~ProcRandomTreeNode() {
    delete child[0];
    delete child[1];
}

// @va name=ProcTree_SpawnChildBranchA v51=0x00447320
ProcRandomTreeNode* ProcRandomTreeNode::Child0() {
    if (!child[0]) child[0] = new ProcRandomTreeNode;
    return child[0];
}

// @va name=ProcTree_SpawnChildBranchB v51=0x004473c0
ProcRandomTreeNode* ProcRandomTreeNode::Child1() {
    if (!child[1]) child[1] = new ProcRandomTreeNode;
    return child[1];
}

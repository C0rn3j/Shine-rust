#include "../ShineMap/smd.h"

CSmdBase::~CSmdBase() {
}

#ifdef SHINEMAP_V51
void CSmdBase::LoadModel(int, int, int, int) {
}
#else
void CSmdBase::LoadModel(int, int) {
}
#endif

CSmdModel::CSmdModel() : CSmdBase(1) {
    scale = 0;
    default_effector = 0;
}

CSmdModel::~CSmdModel() {
    if (loaded) {
        for (int i = 0; i < bones.Count(); ++i)
            delete bones[i];
        for (i = 0; i < joints.Count(); ++i)
            delete joints[i];
        if (root) delete root;
        joints.Free();
        bones.Free();
        vertices.Free();
        depends.Free();
        texcoords.Free();
    }
}

CSmdBone::~CSmdBone() {
    for (int i = 0; i < parents.Count(); ++i)
        if (parents[i]) delete parents[i];
    for (i = 0; i < children.Count(); ++i)
        if (children[i]) delete children[i];
    for (i = 0; i < influences.Count(); ++i)
        if (influences[i].weights) delete[] influences[i].weights;
    influences.Free();
    depend_groups.Free();
    parents.Free();
    children.Free();
    render_items.Free();
    faces.Free();
    materials.Free();
}

#ifndef SHINEMAP_V51
#pragma auto_inline(off)
#endif
CSmdJoint::~CSmdJoint() {
    weights[0].Free();
    weights[1].Free();
}
#ifndef SHINEMAP_V51
#pragma auto_inline(on)
#endif

// Explicit template instantiations for ShineMap SMD TArray helpers
template struct TArray<SmdWeight>;
template struct TArray<SmdVertex>;
template struct TArray<SmdTexCoord>;
template struct TArray<SmdFace>;
template struct TArray<SmdDependencyGroup>;
template struct TArray<SmdDepend>;
template struct TArray<SmdAlias>;
template struct TArray<void*>;

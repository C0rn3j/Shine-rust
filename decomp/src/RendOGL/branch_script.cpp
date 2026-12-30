#include "ogl_branch.h"
#include "ogl_script.h"
#include "ogl_effector.h"

extern "C" {
__declspec(dllimport) int __cdecl rand();
__declspec(dllimport) int __cdecl sscanf(const char*, const char*, ...);
OGLScriptKeyword DAT_2009f848[] = {
    {1, "EfBark"}, {2, "EfLeaves"}, {3, "LeafSize"}, {4, "BranchSize"},
    {5, "Fullness"}, {6, "Depth"}, {7, "Spread"}, {8, "Balance"},
    {9, "Twist"}, {10, "Scale"}, {12, "Character"}, {11, "TreeDepth"}, {0, 0}
};
}

// Each arm has its own pair of bounds. A single bound still consumes rand().
#define TREE_RANGE(type, setter) { \
    float range[2]; \
    range[0] = 0.5f; \
    if (sscanf(arg, "%f %f", &range[0], &range[1]) <= 1) range[1] = range[0]; \
    type result = (type)(rand() * (range[1] - range[0]) * (1.0f / 32767) + range[0]); \
    setter(&result); \
    break; \
}

int OGLProceduralBranch::ParseParameters(OGLEffector*, char* text) {
    char *name, *value;
    try {
        int token;
        while ((token = ParseScriptNamedToken(&text, DAT_2009f848, &name, &value)) > 0) {
            char* arg = 0;
            if (name) arg = name;
            else if (value) arg = value;
            switch (token) {
            case 1:
                SetProceduralCircularParam(g_Effector_manager.EffectorFindOrCreate(arg, -1, 9, 0));
                break;
            case 2:
                SetProceduralDetailParam(g_Effector_manager.EffectorFindOrCreate(arg, -1, 8, 0));
                break;
            case 3: TREE_RANGE(float, SetProceduralDetailSubdivisions)
            case 4: TREE_RANGE(float, SetProceduralBranchStep)
            case 5: TREE_RANGE(float, SetProceduralBranchPitch)
            case 6: TREE_RANGE(float, SetProceduralSmoothness)
            case 11: TREE_RANGE(int, SetProceduralDetailLevel)
            case 7: TREE_RANGE(float, SetProceduralBranchScale)
            case 8: TREE_RANGE(float, SetProceduralBranchParam38)
            case 9: TREE_RANGE(float, SetProceduralBranchAngle)
            case 12: TREE_RANGE(int, SetProceduralBranchCharacter)
            case 10: TREE_RANGE(float, SetProceduralBranchParam48)
            }
        }
        RebuildProceduralBranchGeometry();
        return 1;
    } OGL_CATCH("CRETree::mfCompile")
}
#undef TREE_RANGE

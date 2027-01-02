#include "ogl_branch.h"
#include "ogl_trig.h"

extern "C" {
double __cdecl sqrt(double);
double __cdecl sin(double);
double __cdecl cos(double);
#pragma intrinsic(sqrt, sin, cos)
OGLMatrix4x4* __cdecl MultiplyMatrix4x4Procedural(OGLMatrix4x4*, const OGLMatrix4x4*,
                                                const OGLMatrix4x4*);
}

inline OGLMeshBranch::OGLMeshBranch(OGLProceduralBranch* settings, OGLStripMesh* mesh,
    OGLProceduralBranchDetailMesh* leaves, OGLProceduralRandomTreeNode* random_node,
    const OGLMatrix4x4& transform, float tex_v, float twist, float weight, int depth)
    : first(0), second(0) {
    children[0] = 0;
    children[1] = 0;
    BuildProceduralBranchMeshRecursive(settings, mesh, leaves, random_node, transform,
                                       tex_v, twist, weight, depth);
}

static inline float ChildScale(float balance, float variation) {
    float scale = (float)sqrt(balance) + variation;
    if (scale < 0) return 0;
    if (scale >= 1) return 1;
    return scale;
}

static inline OGLProceduralQuaternion Rotation(const OGLVec3& axis, float degrees) {
    double angle = 3.141592653589793 * degrees * (1.0f / 180) * 0.5;
    float sine = (float)sin(angle);
    float length = axis.Vector3LengthProcedural();
    OGLProceduralQuaternion q;
    if (length == 0) {
        q.x = q.y = q.z = 0;
        q.w = 1;
    } else {
        float factor = sine / length;
        q.x = factor * axis.flX;
        q.y = factor * axis.flY;
        q.z = factor * axis.flZ;
        q.w = (float)cos(angle);
    }
    return q;
}

static inline OGLMatrix4x4 UniformScale(float scale) {
    OGLMatrix4x4 result;
    result.SetMatrix4x4Words(scale, 0, 0, 0, 0, scale, 0, 0,
                             0, 0, scale, 0, 0, 0, 0, 1);
    return result;
}

static inline OGLVec3 RingNormal(const OGLMatrix4x4& m, const OGLMeshUV& point) {
    return OGLVec3(m.v[0] * point.u + m.v[4] * point.v,
                   m.v[1] * point.u + m.v[5] * point.v,
                   m.v[2] * point.u + m.v[6] * point.v);
}

void OGLMeshBranch::BuildProceduralBranchMeshRecursive(
    OGLProceduralBranch* settings, OGLStripMesh* mesh, OGLProceduralBranchDetailMesh* leaves,
    OGLProceduralRandomTreeNode* random_node, const OGLMatrix4x4& transform,
    float tex_v, float twist, float weight, int depth) {
    int segments = mesh->strip_width;
    int count = segments + 1;
    float step = settings->step;
    first = new uint[count];
    second = new uint[count];
    float next_twist = twist + settings->twist;
    float balance = settings->balance, spread = settings->spread;
    OGLProceduralRandomTreeNode* left = random_node->Child0();
    OGLProceduralRandomTreeNode* right = random_node->Child1();
    float jitter0 = (float)((left->value * 0.3 - 0.1) * settings->fullness);
    float jitter1 = (float)((right->value * 0.3 - 0.1) * settings->fullness);
    float left_scale = ChildScale((float)(1.0 - balance), jitter0);
    float left_angle = (float)(spread * balance * 90.0);
    float right_scale = ChildScale(balance, jitter1);
    float right_angle = (float)(spread * (1.0 - balance) * -90.0);
    float taper = left_scale < right_scale ? right_scale : left_scale;
    for (int i = 0; i < count; ++i) {
        OGLMeshUV uv;
        uv.u = (float)(i * (1.0 / segments));
        uv.v = tex_v;
        OGLMeshUV sample = mesh->circle_samples[i];
        OGLVec3 normal = RingNormal(transform, sample);
        OGLVec3 point(sample.u * step, sample.v * step, step);
        first[i] = mesh->AppendProceduralMeshVertex(normal, uv,
            transform.TransformPointMatrix4x4Procedural(point), settings->tree_scale);
    }
    tex_v += (float)(1.0 - 2 * step);
    for (i = 0; i < count; ++i) {
        OGLMeshUV uv;
        uv.u = (float)(i * (1.0 / segments));
        uv.v = tex_v;
        OGLMeshUV sample = mesh->circle_samples[i];
        OGLVec3 normal = RingNormal(transform, sample);
        OGLVec3 point(sample.u * taper * step, sample.v * taper * step, (float)(1.0 - step));
        second[i] = mesh->AppendProceduralMeshVertex(normal, uv,
            transform.TransformPointMatrix4x4Procedural(point), settings->tree_scale);
    }
    tex_v += 2 * step;
    OGLMatrix4x4 translation, end;
    translation.SetMatrix4x4Words(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 1, 1);
    MultiplyMatrix4x4Procedural(&end, &translation, &transform);
    OGLTrigPair pair = InterpolateProceduralSinCos(next_twist);
    OGLVec3 axis((float)pair.s, (float)pair.c, 0);
    OGLRotationMatrix rotation0 = Rotation(axis, left_angle).QuaternionToMatrix4x4Procedural();
    OGLMatrix4x4 scale0 = UniformScale(left_scale);
    OGLMatrix4x4 local0, transform0;
    MultiplyMatrix4x4Procedural(&transform0,
        MultiplyMatrix4x4Procedural(&local0, &scale0, &rotation0), &end);
    float weight0 = left_scale * weight;
    if (++depth >= settings->detail_level || weight0 < settings->decay)
        leaves->AppendProceduralBranchTipGeometry(transform0, settings->tree_scale);
    else
        children[0] = new OGLMeshBranch(settings, mesh, leaves, left, transform0,
                                         tex_v, next_twist, weight0, depth);

    OGLRotationMatrix rotation1 = Rotation(axis, right_angle).QuaternionToMatrix4x4Procedural();
    OGLMatrix4x4 scale1 = UniformScale(right_scale);
    OGLMatrix4x4 local1, transform1;
    MultiplyMatrix4x4Procedural(&transform1,
        MultiplyMatrix4x4Procedural(&local1, &scale1, &rotation1), &end);
    float weight1 = right_scale * weight;
    if (depth >= settings->detail_level || weight1 < settings->decay)
        leaves->AppendProceduralBranchTipGeometry(transform1, settings->tree_scale);
    else
        children[1] = new OGLMeshBranch(settings, mesh, leaves, right, transform1,
                                         tex_v, next_twist, weight1, depth);

    for (i = 0; i < count; ++i) {
        mesh->AppendProceduralMeshIndex(second[i]);
        mesh->AppendProceduralMeshIndex(first[i]);
    }
    if (children[1])
        for (i = 0; i < count; ++i) {
            mesh->AppendProceduralMeshIndex(children[1]->first[i]);
            mesh->AppendProceduralMeshIndex(second[i]);
        }
    if (children[0])
        for (i = 0; i < count; ++i) {
            mesh->AppendProceduralMeshIndex(children[0]->first[i]);
            mesh->AppendProceduralMeshIndex(second[i]);
        }
}

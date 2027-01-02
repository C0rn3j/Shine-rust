#include "../ShineMap/proctree.h"

// @va name=ProcTree_BuildRootBranch v51=0x00445da0
ProcMeshBranch::ProcMeshBranch(ProcTree* settings, ProcStripMesh* mesh,
    ProcDetailMesh* leaves, ProcRandomTreeNode* random_node)
    : first(0), second(0) {
    children[0] = 0;
    children[1] = 0;
    ProcMatrix4x4 identity;
    identity.v[0] = 1; identity.v[1] = 0; identity.v[2] = 0; identity.v[3] = 0;
    identity.v[4] = 0; identity.v[5] = 1; identity.v[6] = 0; identity.v[7] = 0;
    identity.v[8] = 0; identity.v[9] = 0; identity.v[10] = 1; identity.v[11] = 0;
    identity.v[12] = 0; identity.v[13] = 0; identity.v[14] = 0; identity.v[15] = 1;
    BuildRecursive(settings, mesh, leaves, random_node, identity, 0, 0, 1, 0);

    int segments = mesh->strip_width;
    float step = settings->step;
    for (int i = 0; i < segments + 1; ++i) {
        ProcUV sample;
        sample.u = mesh->circle_samples[i].u;
        sample.v = mesh->circle_samples[i].v;
        ProcVec3 normal(sample.u, sample.v, 0.5f);
        ProcVec3 position((float)(sample.u * step * 1.5), (float)(sample.v * step * 1.5), -0.5f);
        ProcUV uv;
        uv.u = (float)(i * (1.0 / segments));
        uv.v = (float)(-step - 0.5);
        mesh->AppendIndex(first[i]);
        mesh->AppendIndex(mesh->AppendVertex(normal, uv, position, settings->tree_scale));
    }
}

inline ProcMeshBranch::ProcMeshBranch(ProcTree* settings, ProcStripMesh* mesh,
    ProcDetailMesh* leaves, ProcRandomTreeNode* random_node,
    const ProcMatrix4x4& transform, float tex_v, float twist, float weight, int depth)
    : first(0), second(0) {
    children[0] = 0;
    children[1] = 0;
    BuildRecursive(settings, mesh, leaves, random_node, transform,
                   tex_v, twist, weight, depth);
}

static inline float ChildScale(float balance, float variation) {
    float scale = (float)sqrt(balance) + variation;
    if (scale < 0) return 0;
    if (scale >= 1) return 1;
    return scale;
}

static inline ProcQuaternion Rotation(const ProcVec3& axis, float degrees) {
    double angle = 3.141592653589793 * degrees * (1.0f / 180) * 0.5;
    float sine = (float)sin(angle);
    float length = axis.Length();
    ProcQuaternion q;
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

static inline ProcMatrix4x4 UniformScale(float scale) {
    ProcMatrix4x4 result;
    result.SetMatrix4x4Words(scale, 0, 0, 0, 0, scale, 0, 0,
                             0, 0, scale, 0, 0, 0, 0, 1);
    return result;
}

static inline ProcVec3 RingNormal(const ProcMatrix4x4& m, const ProcUV& point) {
    return ProcVec3(m.v[0] * point.u + m.v[4] * point.v,
                    m.v[1] * point.u + m.v[5] * point.v,
                    m.v[2] * point.u + m.v[6] * point.v);
}

// @va name=ProcTree_BuildBranchRecursive v51=0x00445f50
void ProcMeshBranch::BuildRecursive(
    ProcTree* settings, ProcStripMesh* mesh, ProcDetailMesh* leaves,
    ProcRandomTreeNode* random_node, const ProcMatrix4x4& transform,
    float tex_v, float twist, float weight, int depth) {
    int segments = mesh->strip_width;
    int count = segments + 1;
    float step = settings->step;
    first = new uint[count];
    second = new uint[count];
    float next_twist = twist + settings->twist;
    float balance = settings->balance, spread = settings->spread;
    ProcRandomTreeNode* left = random_node->Child0();
    ProcRandomTreeNode* right = random_node->Child1();
    float jitter0 = (float)((left->value * 0.3 - 0.1) * settings->fullness);
    float jitter1 = (float)((right->value * 0.3 - 0.1) * settings->fullness);
    float left_scale = ChildScale((float)(1.0 - balance), jitter0);
    float left_angle = (float)(spread * balance * 90.0);
    float right_scale = ChildScale(balance, jitter1);
    float right_angle = (float)(spread * (1.0 - balance) * -90.0);
    float taper = left_scale < right_scale ? right_scale : left_scale;
    for (int i = 0; i < count; ++i) {
        ProcUV uv;
        uv.u = (float)(i * (1.0 / segments));
        uv.v = tex_v;
        ProcUV sample = mesh->circle_samples[i];
        ProcVec3 normal = RingNormal(transform, sample);
        ProcVec3 point(sample.u * step, sample.v * step, step);
        first[i] = mesh->AppendVertex(normal, uv,
            transform.TransformPoint(point), settings->tree_scale);
    }
    tex_v += (float)(1.0 - 2 * step);
    for (i = 0; i < count; ++i) {
        ProcUV uv;
        uv.u = (float)(i * (1.0 / segments));
        uv.v = tex_v;
        ProcUV sample = mesh->circle_samples[i];
        ProcVec3 normal = RingNormal(transform, sample);
        ProcVec3 point(sample.u * taper * step, sample.v * taper * step, (float)(1.0 - step));
        second[i] = mesh->AppendVertex(normal, uv,
            transform.TransformPoint(point), settings->tree_scale);
    }
    tex_v += 2 * step;
    ProcMatrix4x4 translation, end;
    translation.SetMatrix4x4Words(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 1, 1);
    MultiplyMatrix4x4Procedural(&end, &translation, &transform);
    ProcTrigPair pair = InterpolateProceduralSinCos(next_twist);
    ProcVec3 axis((float)pair.s, (float)pair.c, 0);
    ProcRotationMatrix rotation0 = Rotation(axis, left_angle).ToMatrix();
    ProcMatrix4x4 scale0 = UniformScale(left_scale);
    ProcMatrix4x4 local0, transform0;
    MultiplyMatrix4x4Procedural(&transform0,
        MultiplyMatrix4x4Procedural(&local0, &scale0, &rotation0), &end);
    float weight0 = left_scale * weight;
    if (++depth >= settings->detail_level || weight0 < settings->decay)
        leaves->AppendTipGeometry(transform0, settings->tree_scale);
    else
        children[0] = new ProcMeshBranch(settings, mesh, leaves, left, transform0,
                                         tex_v, next_twist, weight0, depth);

    ProcRotationMatrix rotation1 = Rotation(axis, right_angle).ToMatrix();
    ProcMatrix4x4 scale1 = UniformScale(right_scale);
    ProcMatrix4x4 local1, transform1;
    MultiplyMatrix4x4Procedural(&transform1,
        MultiplyMatrix4x4Procedural(&local1, &scale1, &rotation1), &end);
    float weight1 = right_scale * weight;
    if (depth >= settings->detail_level || weight1 < settings->decay)
        leaves->AppendTipGeometry(transform1, settings->tree_scale);
    else
        children[1] = new ProcMeshBranch(settings, mesh, leaves, right, transform1,
                                         tex_v, next_twist, weight1, depth);

    for (i = 0; i < count; ++i) {
        mesh->AppendIndex(second[i]);
        mesh->AppendIndex(first[i]);
    }
    if (children[1])
        for (i = 0; i < count; ++i) {
            mesh->AppendIndex(children[1]->first[i]);
            mesh->AppendIndex(second[i]);
        }
    if (children[0])
        for (i = 0; i < count; ++i) {
            mesh->AppendIndex(children[0]->first[i]);
            mesh->AppendIndex(second[i]);
        }
}

// @va name=ProcTree_BranchHelperA v51=0x00446b40
float ProcVec3::Length() const {
    return (float)sqrt(flZ * flZ + flY * flY + flX * flX);
}

// @va name=ProcTree_BranchHelperB v51=0x00446b70
ProcMatrix4x4& ProcMatrix4x4::SetMatrix4x4Words(
    float a, float b, float c, float d, float e, float f, float g, float h,
    float i, float j, float k, float l, float m, float n, float o, float p) {
    v[0] = a; v[1] = b; v[2] = c; v[3] = d;
    v[4] = e; v[5] = f; v[6] = g; v[7] = h;
    v[8] = i; v[9] = j; v[10] = k; v[11] = l;
    v[12] = m; v[13] = n; v[14] = o; v[15] = p;
    return *this;
}

// @va name=ProcTree_BranchHelperC v51=0x00446bf0
extern "C" ProcMatrix4x4* __cdecl MultiplyMatrix4x4Procedural(
    ProcMatrix4x4* result, const ProcMatrix4x4* a, const ProcMatrix4x4* b) {
    ProcMatrix4x4 product;
    for (int i = 0; i < 4; ++i) {
        for (int j = 0; j < 4; ++j) {
            float sum = 0;
            for (int k = 0; k < 4; ++k)
                sum += a->v[i * 4 + k] * b->v[k * 4 + j];
            product.v[i * 4 + j] = sum;
        }
    }
    *result = product;
    return result;
}

// @va name=ProcTree_BranchHelperD v51=0x00446c70
ProcRotationMatrix ProcQuaternion::ToMatrix() const {
    return ProcRotationMatrix(
        (float)(1.0 + 2.0 * (-y*y - z*z)), (float)(2.0 * (z*w + y*x)), (float)(2.0 * (z*x - y*w)),
        (float)(2.0 * (y*x - z*w)), (float)(1.0 + 2.0 * (-x*x - z*z)), (float)(2.0 * (w*x + z*y)),
        (float)(2.0 * (y*w + z*x)), (float)(2.0 * (z*y - w*x)), (float)(1.0 + 2.0 * (-x*x - y*y)));
}

// @va name=ProcTree_FreeBranchList v51=0x00446d90
ProcMeshBranch::~ProcMeshBranch() {
    delete children[0];
    delete children[1];
    delete[] first;
    delete[] second;
}

// @va name=ProcTree_InitLeafTable v51=0x00446de0
ProcStripMesh::ProcStripMesh(BakeEffector* effect, int segments) : bark(effect), strip_width(segments) {
    circle_samples = new ProcUV[segments + 1];
    kind = 14;
    active = 1;
    display_list = 0;
    for (int i = 0; i < strip_width + 1; ++i) {
        double angle = (1.0 / strip_width) * i * 6.283185307179586;
        circle_samples[i].u = (float)cos(angle);
        circle_samples[i].v = (float)sin(angle);
    }
}

// @va name=FUN_00446ef0 v51=0x00446ef0
void ProcRendElement::Slot04() {}
// @va name=FUN_00446f10 v51=0x00446f10
int ProcRendElement::Slot08(uint, uint) { return 0; }
// @va name=FUN_00446f00 v51=0x00446f00
int ProcRendElement::Slot0c(uint) { return 0; }
int ProcRendElement::Slot10(void*, void*) { return 0; }
int ProcRendElement::Slot14(void*, void*) { return 0; }
// @va name=FUN_00446fa0 v51=0x00446fa0
void ProcRendElement::Slot18(uint, uint) {}
// @va name=FUN_00446f20 v51=0x00446f20
void ProcRendElement::Slot1c(uint, uint, uint) {}
// @va name=ProcTree_AllocLeafState v51=0x00446f30
ProcRendElement* ProcRendElement::CopyConstruct() {
    ProcRendElement* copy = new ProcRendElement;
    copy->kind = kind;
    copy->active = active;
    copy->field_0c = field_0c;
    return copy;
}
// @va name=FUN_00446f90 v51=0x00446f90
int ProcRendElement::Slot24(uint, uint, uint) { return 1; }
void ProcRendElement::Slot28(void*, void*) {}
void ProcRendElement::Slot2c() {}

// @va name=ProcTree_FreeBranchNoise v51=0x004471b0
ProcStripMesh::~ProcStripMesh() {
    delete[] circle_samples;
}

void ProcStripMesh::Slot04() {}
void ProcStripMesh::Slot28(void*, void*) {}
void ProcStripMesh::Slot2c() {}

// @va name=BuildProcTreeBranches v51=0x00446ff0
int ProcStripMesh::AppendVertex(const ProcVec3& normal, const ProcUV& uv,
                                const ProcVec3& position, float scale) {
    int index = positions.count;
    if (normals.count != index || texcoords.count != index)
        AbortCompiler(
            "Assert: ShineMap fatal error <%s>. Module: <%s>. Line: %d",
            "(normals.Num()==index)&&(texcoords.Num()==index)",
            "I:\\MyProj\\Engine3D\\Shine\\Utils\\SMap\\Effectors\\RendElements\\ProcTree\\Branches.cpp", 46);
    positions.Append(ProcVec3(scale * position.flX, scale * position.flY, scale * position.flZ));
    normals.Append(normal);
    texcoords.Append(uv);
    return index;
}

// @va name=ProcTree_AppendBranchEntry v51=0x00447150
void ProcStripMesh::AppendIndex(int index) {
    indices.Append(index);
}

#ifndef SHINEMAP_PROCTREE_H
#define SHINEMAP_PROCTREE_H

typedef unsigned char uchar;
typedef unsigned short ushort;
typedef unsigned int uint;

struct BakeEffector;

extern "C" {
void* __cdecl AllocateCompilerMemory(unsigned int size);
void* __cdecl ReallocateCompilerMemory(void* ptr, unsigned int size, const char* tag);
void __cdecl FreeCompilerMemory(void* ptr);
void __cdecl AbortCompiler(const char* format, ...);
void* __cdecl memset(void*, int, unsigned int);
void* __cdecl memcpy(void*, const void*, unsigned int);
double __cdecl sqrt(double);
double __cdecl sin(double);
double __cdecl cos(double);
#pragma intrinsic(memset, memcpy, sqrt, sin, cos)
}

#ifndef PROCTREE_USE_CRT_NEW
inline void* __cdecl operator new(unsigned int size) {
    void* p = AllocateCompilerMemory(size);
    memset(p, 0, size);
    return p;
}
inline void __cdecl operator delete(void* p) {
    FreeCompilerMemory(p);
}
#endif

template <class T>
struct ProcTArray {
    T* data;
    int count;
    int capacity;

    ProcTArray() {
        data = 0;
        capacity = 0;
        count = 0;
    }
    ~ProcTArray() { Free(); }

    void Free() {
        if (data) {
            FreeCompilerMemory(data);
            data = 0;
        }
        count = capacity = 0;
    }

    int Count() const { return count; }
    T& operator[](int index) { return data[index]; }
    void Realloc() {
        data = (T*)ReallocateCompilerMemory(data, capacity * (int)sizeof(T), "TArray");
    }
    void Shrink() {
        if (count > 0) {
            if (capacity < count) {
                AbortCompiler(
                    "Assert: ShineMap fatal error <%s>. Module: <%s>. Line: %d",
                    "mnMax>=mnUse",
                    "I:\\MyProj\\Engine3D\\Shine\\Utils\\SMap\\Effectors\\RendElements\\ProcTree\\../../../sbsp/../Effectors/TArray.h",
                    0x30);
            }
            if (capacity != count) {
                capacity = count;
                Realloc();
            }
        }
    }
    void Grow(int additional_count) {
        count += additional_count;
        if (count > capacity) {
            capacity = count + (count >> 2) + 0x20;
            data = (T*)ReallocateCompilerMemory(data, capacity * (int)sizeof(T), "TArray");
        }
    }
    void Append(T item) {
        int index = count;
        Grow(1);
        data[index] = item;
    }
};
typedef char CheckProcTArraySize[sizeof(ProcTArray<int>) == 12 ? 1 : -1];

struct ProcVec3 {
    float flX, flY, flZ;

    ProcVec3() {}
    ProcVec3(float x, float y, float z) : flX(x), flY(y), flZ(z) {}
    float Length() const;
    ProcVec3& Set(float x, float y, float z);
    ProcVec3& Copy(const ProcVec3& src);
};

struct ProcUV {
    float u, v;
};

struct ProcMatrix4x4 {
    float v[16];

    ProcMatrix4x4& SetMatrix4x4Words(
        float a, float b, float c, float d,
        float e, float f, float g, float h,
        float i, float j, float k, float l,
        float m, float n, float o, float p);
    ProcVec3 TransformPoint(const ProcVec3& p) const;
};

struct ProcRotationMatrix : ProcMatrix4x4 {
    ProcRotationMatrix(float xx, float xy, float xz,
                       float yx, float yy, float yz,
                       float zx, float zy, float zz) {
        v[0] = xx; v[1] = xy; v[2] = xz;
        v[4] = yx; v[5] = yy; v[6] = yz;
        v[8] = zx; v[9] = zy; v[10] = zz;
        v[15] = 1;
        v[14] = v[13] = v[12] = v[11] = v[7] = v[3] = 0;
    }
};
typedef char CheckProcRotationMatrixSize[sizeof(ProcRotationMatrix) == 64 ? 1 : -1];

struct ProcQuaternion {
    float w, x, y, z;
    ProcRotationMatrix ToMatrix() const;
};

extern "C" {
ProcMatrix4x4* __cdecl MultiplyMatrix4x4Procedural(
    ProcMatrix4x4* result, const ProcMatrix4x4* a, const ProcMatrix4x4* b);
void __cdecl ScaleVector3Procedural(float* src, float scale, float* dst);
}

struct ProcTrigPair {
    double s, c;
    ProcTrigPair(const double& first, const double& second) : s(first), c(second) {}
};

ProcTrigPair __cdecl InterpolateProceduralSinCos(double degrees);
ProcTrigPair __cdecl LookupProceduralSinCosQuadrant(int angle);

struct ProcRandom {
    double seed;
    ProcRandom() : seed(1.0) {}
    double Next();
};

struct ProcRandomTreeNode {
    float value;
    ProcRandomTreeNode* child[2];
    ProcRandomTreeNode();
    ~ProcRandomTreeNode();
    ProcRandomTreeNode* Child0();
    ProcRandomTreeNode* Child1();
};

struct ProcRendElement {
    int kind;
    int active;
    int field_0c;

    ProcRendElement() { kind = 0; active = 0; field_0c = 0; }
    virtual ~ProcRendElement() {}
    virtual void Slot04();
    virtual int Slot08(uint, uint);
    virtual int Slot0c(uint);
    virtual int Slot10(void*, void*);
    virtual int Slot14(void*, void*);
    virtual void Slot18(uint, uint);
    virtual void Slot1c(uint, uint, uint);
    virtual ProcRendElement* CopyConstruct();
    virtual int Slot24(uint, uint, uint);
    virtual void Slot28(void*, void*);
    virtual void Slot2c();
};
typedef char CheckProcRendElementSize[sizeof(ProcRendElement) == 0x10 ? 1 : -1];

struct ProcStripMesh : ProcRendElement {
    ProcTArray<ProcVec3> positions;
    ProcTArray<ProcVec3> normals;
    ProcTArray<ProcUV> texcoords;
    ProcTArray<uint> indices;
    ProcTArray<uint> extra;
    BakeEffector* bark;
    uint display_list;
    int strip_width;
    ProcUV* circle_samples;

    ProcStripMesh(BakeEffector* bark, int segments);
    virtual ~ProcStripMesh();
    virtual void Slot04();
    virtual void Slot28(void*, void*);
    virtual void Slot2c();
    int AppendVertex(const ProcVec3& normal, const ProcUV& uv,
                     const ProcVec3& position, float scale);
    void AppendIndex(int index);
};
typedef char CheckProcStripMeshSize[sizeof(ProcStripMesh) == 0x5c ? 1 : -1];

struct ProcDetailMesh : ProcRendElement {
    BakeEffector* leaves;
    int unknown14;
    float leaf_size;
    int param1c;
    int quad_count;
    uint display_list;
    ProcTArray<ProcVec3> positions;
    ProcTArray<ProcVec3> normals;
    ProcTArray<uint> colors;
    ProcTArray<ProcUV> texcoords;
    ProcTArray<uint> extra;
    int pad64;
    double scale;

    ProcDetailMesh(BakeEffector* leaves, int param, float size);
    virtual ~ProcDetailMesh();
    virtual void Slot04();
    virtual void Slot28(void*, void*);
    virtual void Slot2c();
    void AppendTipGeometry(const ProcMatrix4x4& transform, float tree_scale);
};
typedef char CheckProcDetailMeshSize[sizeof(ProcDetailMesh) == 0x70 ? 1 : -1];

struct ProcTree : ProcRendElement {
    int detail_level;
    float step;
    BakeEffector* leaves;
    BakeEffector* bark;
    int iterations;
    float leaf_size;
    float pad28;
    float fullness;
    float spread;
    float balance;
    float twist;
    float decay;
    float tree_scale;
    int needs_rebuild;
    ProcDetailMesh* detail_mesh;
    ProcStripMesh* circular_mesh;
    ProcRandomTreeNode* random_tree;
    int unknown_54, unknown_58, unknown_5c, unknown_60, unknown_64;
    float radius;
    float center[3];
    float mins[3];
    float maxs[3];

    ProcTree();
    virtual ~ProcTree();
    virtual int Slot08(uint, uint);
    virtual int Slot0c(uint);
    virtual int Slot10(void*, void*);
    virtual int Slot14(void*, void*);
    void Generate();
    void SetParamA(BakeEffector* value);
    void SetParamB(BakeEffector* value);
    void SetParamC(float* value);
    void SetParamD(int* value);
    void SetParamE(float* value);
    void SetParamF(float* value);
    void SetParamG(float* value);
    void SetParamH(float* value);
    void SetParamI(int* value);
    void SetParamJ(float* value);
    void SetParamK(float* value);
    void SetParamL(float* value);
};
typedef char CheckProcTreeSize[sizeof(ProcTree) == 0x90 ? 1 : -1];

struct ProcMeshBranch {
    uint *first, *second;
    ProcMeshBranch* children[2];

    ProcMeshBranch() : first(0), second(0) { children[0] = children[1] = 0; }
    ProcMeshBranch(ProcTree*, ProcStripMesh*, ProcDetailMesh*, ProcRandomTreeNode*);
    ProcMeshBranch(ProcTree*, ProcStripMesh*, ProcDetailMesh*, ProcRandomTreeNode*,
                   const ProcMatrix4x4&, float, float, float, int);
    void BuildRecursive(ProcTree*, ProcStripMesh*, ProcDetailMesh*, ProcRandomTreeNode*,
                        const ProcMatrix4x4&, float, float, float, int);
    ~ProcMeshBranch();
};
typedef char CheckProcMeshBranchSize[sizeof(ProcMeshBranch) == 16 ? 1 : -1];

#endif

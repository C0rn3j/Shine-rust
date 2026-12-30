#include "ogl_bsp.h"
#include "ogl_calls.h"

extern "C" {
double __cdecl sqrt(double);
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(sqrt, memset)

void __cdecl SetMatrix4x4IdentitySmd(float* matrix) {
    memset(matrix, 0, 16 * sizeof(float));
    matrix[0] = matrix[5] = matrix[10] = matrix[15] = 1;
}

void __cdecl ScaleVector3Procedural(float* vector, float scale, float* out) {
    out[0] = vector[0] * scale;
    out[1] = vector[1] * scale;
    out[2] = vector[2] * scale;
}
}

float OGLVec3::Vector3LengthProcedural() const {
    return (float)sqrt(flX * flX + flY * flY + flZ * flZ);
}

OGLVec3& OGLVec3::CopyThreeWordsProcedural(const OGLVec3& src) {
    flX = src.flX;
    flY = src.flY;
    flZ = src.flZ;
    return *this;
}

OGLVec3 OGLVec3::SubtractVector3ToOutput(const OGLVec3& rhs) const {
    return OGLVec3(flX - rhs.flX, flY - rhs.flY, flZ - rhs.flZ);
}

OGLVec3 OGLVec3::AddVector3ToOutput(const OGLVec3& rhs) const {
    return OGLVec3(flX + rhs.flX, flY + rhs.flY, flZ + rhs.flZ);
}

void OGLBspModel::SetBspNodeParents(OGLBspTraversalNode* node, OGLBspTraversalNode* parent) {
    while (1) {
        node->parent = parent;
        if (node->contents != -1) return;
        SetBspNodeParents(node->front, node);
        parent = node;
        node = node->back;
    }
}

int OGLRenderer::MakeWindowsRendererContextCurrent() {
    return ((int (__stdcall *)(void*, void*))g_pfnActive_LogWglMakeCurrent)(
        device_context, rendering_context) != 0;
}

void OGLByteStorage::ReallocateTArrayByStride(int stride) {
    data = (uchar*)ReallocateMemory(data, capacity * stride, "TArray");
}

OGLByteStorage::OGLByteStorage(int size, int stride) {
    data = 0;
    count = size;
    capacity = size;
    ReallocateTArrayByStride(stride);
}

void* OGLTextureLayer::DeleteTextureLayer(uchar flags) {
    this->~OGLTextureLayer();
    if (flags & 1) operator delete(this);
    return this;
}

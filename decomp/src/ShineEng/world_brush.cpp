#include "world_collision.h"

extern "C" {
extern int g_nTraceCheckCount;
void* __cdecl memcpy(void*, const void*, unsigned);
double __cdecl sqrt(double);
}

struct DecalFragment {
    int firstPoint, pointCount;
    BspMaterial* material;
    BspFace* face;
};

static __forceinline float Dot(const float* a, const float* b) {
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

static inline void Copy(const float* a, float* out) {
    out[0] = a[0];
    out[1] = a[1];
    out[2] = a[2];
}

static __forceinline void ClipWinding(int count, Vector3* input, const float* normal,
                                      const float& distance, float epsilon, int* result, Vector3* output) {
    float distances[64];
    int sides[64], counts[3];
    if (count >= 62) {
        *result = 0;
        return;
    }
    counts[0] = counts[1] = counts[2] = 0;
    for (int i = 0; i < count; ++i) {
        float d = Dot(input[i], normal) - distance;
        distances[i] = d;
        if (d > epsilon)
            sides[i] = 0;
        else if (d < -epsilon)
            sides[i] = 1;
        else
            sides[i] = 2;
        ++counts[sides[i]];
    }
    sides[i] = sides[0];
    distances[i] = distances[0];
    *result = 0;
    if (!counts[0])
        return;
    if (!counts[1]) {
        *result = count;
        memcpy(output, input, count * sizeof(Vector3));
        return;
    }
    for (i = 0; i < count; ++i) {
        if (sides[i] == 2) {
            Copy(input[i], output[*result]);
            ++*result;
            continue;
        }
        if (sides[i] == 0) {
            Copy(input[i], output[*result]);
            ++*result;
        }
        if (sides[i + 1] == 2 || sides[i + 1] == sides[i])
            continue;
        float d = distances[i] - distances[i + 1];
        if (d == 0)
            d = 0;
        else
            d = distances[i] / d;
        int next = (i + 1) % count;
        for (int j = 0; j < 3; ++j)
            output[*result][j] = input[i][j] + d * (input[next][j] - input[i][j]);
        ++*result;
    }
}

void CWorldCollision::BuildClippedBrushWinding(int count, Vector3 (*points)[256], int planeCount,
                                               const Vector3* normals, const float* distances,
                                               int maxPoints, Vector3* out, int, DecalFragment* fragments,
                                               int* pointCount, int* fragmentCount, const float*, const float*) {
    int buffer = 0;
    for (int i = 0; i < planeCount; ++i) {
        Vector3* input = points[buffer];
        ClipWinding(count, input, normals[i], distances[i], 0.5f, &count, points[!buffer]);
        buffer ^= 1;
        if (!count)
            return;
    }
    if (!count)
        return;
    if (*pointCount + count > maxPoints)
        return;
    int start = *pointCount;
    int index = *fragmentCount;
    fragments[index].firstPoint = start;
    fragments[index].pointCount = count;
    memcpy(out + start, points[buffer], count * sizeof(Vector3));
    *fragmentCount = index + 1;
    *pointCount = start + count;
}

struct DecalVertex {
    Vector3 position;
    float fields0c[5];
};

struct PatchVertex {
    Vector3 position;
    float fields0c[7];
};

struct DecalFace : BspFace {
    int fields2c[2], indexCount;
    DecalVertex* vertices;
    int field3c;
    int* indices;
    int fields44[5];
    PatchVertex* grid;
    int width, height;
};

static __forceinline void AddPoint(const float* p, float* mins, float* maxs) {
    for (int i = 0; i < 3; ++i) {
        float value = p[i];
        if (value < mins[i])
            mins[i] = value;
        if (value > maxs[i])
            maxs[i] = value;
    }
}

#define COPY_POINT(a, b) ((b)[0] = (a)[0], (b)[1] = (a)[1], (b)[2] = (a)[2])
#define SUB_POINT(a, b, c) ((c)[0] = (a)[0] - (b)[0], (c)[1] = (a)[1] - (b)[1], (c)[2] = (a)[2] - (b)[2])

static __forceinline void ProjectionDir(const float* projection, float* direction) {
    float length = (float)sqrt(Dot(projection, projection));
    if (!length)
        direction[0] = direction[1] = direction[2] = 0;
    else {
        float inv = (float)(1.0 / length);
        direction[0] = projection[0] * inv;
        direction[1] = projection[1] * inv;
        direction[2] = projection[2] * inv;
    }
}

static __forceinline void Edge(const float* a, const float* b, float* c) {
    SUB_POINT(a, b, c);
}

static __forceinline void NormalizeSide(float* p) {
    float length = (float)sqrt((p[0] * p[0] + p[1] * p[1] + p[2] * p[2]));
    if (length) {
        float inv = 1.0f / length;
        p[0] *= inv;
        p[1] *= inv;
        p[2] *= inv;
    }
}

static __forceinline void AddScaled(const float* p, float scale, const float* v, float* out) {
    out[0] = p[0] + scale * v[0];
    out[1] = p[1] + scale * v[1];
    out[2] = p[2] + scale * v[2];
}

int CWorldCollision::ProjectClippedDecalOntoWorld(int sides, const Vector3* vertices, const float* projection,
                                                  int maxPoints, Vector3* out, int limit,
                                                  DecalFragment* fragments) {
    int side;
    Vector3 points[2][256], normals[64];
    BspFace* faces[64];
    BspMaterial* materials[64];
    float distances[64];
    Vector3 low, high, direction, edge, depth, normal;
    ++g_nTraceCheckCount;
    ProjectionDir(projection, direction);
    Vector3 temp;
    low[0] = low[1] = low[2] = 99999;
    high[0] = high[1] = high[2] = -99999;
    int i;
    for (side = 0; side < sides; ++side) {
        AddPoint(vertices[side], low, high);
        temp[0] = (double)vertices[side][0] + projection[0];
        temp[1] = vertices[side][1] + projection[1];
        temp[2] = vertices[side][2] + projection[2];
        AddPoint(temp, low, high);
        AddScaled(vertices[side], -20, direction, temp);
        AddPoint(temp, low, high);
    }

    // Keep the original cap and the two extra depth planes. The caller supplies a quad.
    if (sides > 64)
        sides = 64;
    for (side = 0; side < sides; ++side) {
        // The split expressions and promotions preserve VC6 x87 evaluation order.
        double projectX = projection[0];
        double projectY = projection[1];
        double projectZ = projection[2];
        edge[0] = vertices[(side + 1) % sides][0] - vertices[side][0];
        edge[1] = (double)vertices[(side + 1) % sides][1] - vertices[side][1];
        edge[2] = vertices[(side + 1) % sides][2] - vertices[side][2];
        depth[0] = projectX + vertices[side][0];
        depth[1] = projectY + vertices[side][1];
        depth[2] = projectZ + vertices[side][2];
        depth[0] = vertices[side][0] - depth[0];
        depth[1] = vertices[side][1] - depth[1];
        depth[2] = (double)vertices[side][2] - depth[2];
        normals[side][0] = edge[1] * depth[2] - edge[2] * depth[1];
        normals[side][1] = edge[2] * depth[0] - edge[0] * depth[2];
        normals[side][2] = edge[0] * depth[1] - edge[1] * depth[0];
        NormalizeSide(normals[side]);
        float vertexX = vertices[side][0];
        float normalY = normals[side][1];
        float normalZ = normals[side][2];
        distances[side] =
            normals[side][0] * vertexX + normalY * vertices[side][1] + normalZ * vertices[side][2];
    }

    COPY_POINT(direction, normals[side]);
    distances[side] = (normals[side][0] * vertices[0][0] + normals[side][1] * vertices[0][1] +
                       normals[side][2] * vertices[0][2]) -
                      32;
    COPY_POINT(direction, normals[side + 1]);
    normals[side + 1][0] = -normals[side + 1][0];
    normals[side + 1][1] = -normals[side + 1][1];
    normals[side + 1][2] = -normals[side + 1][2];
    distances[side + 1] = (normals[side + 1][0] * vertices[0][0] + normals[side + 1][1] * vertices[0][1] +
                           normals[side + 1][2] * vertices[0][2]) -
                          20;
    sides += 2;

    int faceCount = 0;
    CollectBspNodesInBoxRecursive(bsp->nodes, low, high, faces, 64, &faceCount, direction, materials);
    int fragmentCount = 0, pointCount = 0;
    for (i = 0; i < faceCount; ++i) {
        DecalFace* face = (DecalFace*)faces[i];
        int first = fragmentCount;
        if (face->type == 2) {
            for (int row = 0; row < face->height - 1; ++row) {
                for (int col = 0; col < face->width - 1; ++col) {
                    PatchVertex* v = &face->grid[row * face->width + col];
                    COPY_POINT(v[0].position, points[0][0]);
                    COPY_POINT(v[face->width].position, points[0][1]);
                    COPY_POINT(v[1].position, points[0][2]);
                    Edge(points[0][0], points[0][1], edge);
                    Edge(points[0][2], points[0][1], depth);
                    normal[0] = edge[1] * depth[2] - edge[2] * depth[1];
                    normal[1] = edge[2] * depth[0] - edge[0] * depth[2];
                    normal[2] = edge[0] * depth[1] - edge[1] * depth[0];
                    {
                        float length = (float)sqrt(
                            (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]));
                        if (length) {
                            float inv = 1.0f / length;
                            normal[0] *= inv;
                            normal[1] *= inv;
                            normal[2] *= inv;
                        }
                    }
                    if ((normal[0] * direction[0] + normal[1] * direction[1] + normal[2] * direction[2]) <
                        -0.1) {
                        BuildClippedBrushWinding(3, points, sides, normals, distances, maxPoints, out, limit,
                                                 fragments, &pointCount, &fragmentCount, low, high);
                        if (fragmentCount == limit)
                            break;
                    }
                    COPY_POINT(v[1].position, points[0][0]);
                    COPY_POINT(v[face->width].position, points[0][1]);
                    COPY_POINT(v[face->width + 1].position, points[0][2]);
                    Edge(points[0][0], points[0][1], edge);
                    Edge(points[0][2], points[0][1], depth);
                    normal[0] = edge[1] * depth[2] - edge[2] * depth[1];
                    normal[1] = edge[2] * depth[0] - edge[0] * depth[2];
                    normal[2] = edge[0] * depth[1] - edge[1] * depth[0];
                    {
                        float length = (float)sqrt(
                            (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]));
                        if (length) {
                            float inv = 1.0f / length;
                            normal[0] *= inv;
                            normal[1] *= inv;
                            normal[2] *= inv;
                        }
                    }
                    if ((normal[0] * direction[0] + normal[1] * direction[1] + normal[2] * direction[2]) <
                        -0.05) {
                        BuildClippedBrushWinding(3, points, sides, normals, distances, maxPoints, out, limit,
                                                 fragments, &pointCount, &fragmentCount, low, high);
                        if (fragmentCount == limit)
                            break;
                    }
                }
                if (fragmentCount == limit)
                    break;
            }
        } else if (face->type == 1) {
            if ((direction[0] * face->plane.normal[0] + direction[1] * face->plane.normal[1] +
                 direction[2] * face->plane.normal[2]) > -0.5)
                continue;
            for (int j = 0; j < face->indexCount; j += 3) {
                for (int k = 0; k < 3; ++k)
                    COPY_POINT(face->vertices[face->indices[j + k]].position, points[0][k]);
                BuildClippedBrushWinding(3, points, sides, normals, distances, maxPoints, out, limit,
                                         fragments, &pointCount, &fragmentCount, low, high);
            }
        }
        while (first != fragmentCount) {
            fragments[first].material = materials[i];
            fragments[first].face = face;
            ++first;
        }
        if (fragmentCount >= limit)
            return fragmentCount;
    }
    return fragmentCount;
}

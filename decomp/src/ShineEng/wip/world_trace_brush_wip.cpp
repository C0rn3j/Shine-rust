#include "world_collision.h"

static __forceinline float Dot(const float* a, const float* b) {
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

extern "C" {
extern ShineCollisionPlane* g_pSelectedBrushClipPlane;
extern unsigned g_aFastSqrtMantissaTable[];
__declspec(dllimport) double __cdecl floor(double);
}

// Only the dimensions and alpha buffer are read by this trace.
struct CollisionTexture {
    int fields00[38];
    int width, height;
    int fieldsA0[16];
    unsigned char* alpha;
};

struct CollisionMap {
    CollisionTexture* texture;
    int field04;
    CollisionTexture** indirect;
    unsigned char fields0c[2], disabled, masked;
};

struct CollisionLayer {
    CollisionMap** maps;
    int count, fields08[12];
};

struct CollisionMaterial {
    int fields00[3];
    unsigned flags;
    int fields10[25];
    CollisionLayer* layers;
    int count;
};

static __forceinline void HitPoint(const float* from, const float* to, double enter, float* p) {
    p[0] = from[0] + enter * (to[0] - from[0]);
    p[1] = from[1] + enter * (to[1] - from[1]);
    p[2] = from[2] + enter * (to[2] - from[2]);
}

static __forceinline int Texel(float u, float w) {
    return (int)((u - floor(u)) * w);
}

static __forceinline float TraceBoxRadius(float x, float y, float z) {
    float squared = x * x + y * y + z * z;
    unsigned bits = *(unsigned*)&squared;
    if (!bits)
        return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff]
           | ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return *(float*)&bits;
}

void CWorldCollision::WorldClipBoxTraceToBrush(const float* from, const float* to, ServerTraceResult* result,
                                               ShineBspBrush* brush) {
    if (!brush->sideCount)
        return;
    double enter = -1, leave = 1;
    g_pSelectedBrushClipPlane = 0;
    ShineBspBrushSide* lead = 0;
    int exits = 0, outside = 0;
    ShineBspBrushSide* side = &bsp->brushSides[brush->firstSide];
    for (int i = 0; i < brush->sideCount; ++i, ++side) {
        ShineCollisionPlane* plane = side->plane;
        double dist;
        if (!isPointTrace) {
            const float* offset = moveClip.offsets[plane->signBits];
            dist = (double)plane->distance - Dot(offset, plane->normal);
        } else
            dist = plane->distance;
        double d1 =
            (plane->normal[0] * from[0] + plane->normal[1] * from[1] + plane->normal[2] * from[2]) - dist;
        float endZ = to[2];
        double d2 =
            (plane->normal[0] * to[0] + (double)plane->normal[1] * to[1] + plane->normal[2] * endZ) - dist;
        if (d2 > 0)
            exits = 1;
        if (d1 > 0) {
            outside = 1;
            if (d2 >= d1)
                return;
        }
        if (d1 <= 0 && d2 <= 0)
            continue;
        if (d1 > d2) {
            double f = (d1 - 0.0125) / (d1 - d2);
            if (f > enter) {
                enter = f;
                g_pSelectedBrushClipPlane = plane;
                lead = side;
            }
        } else if (d1 < d2) {
            double f = (d1 + 0.0125) / (d1 - d2);
            if (f < leave)
                leave = f;
        }
    }
    if (!outside) {
        result->startSolid = 1;
        if (!exits)
            result->allSolid = 1;
        return;
    }
    if (enter < leave && enter > -1 && enter < result->fraction) {
        if (enter < 0)
            enter = 0.0009299999999999999;
        if (!moveClip.isPlayerMove && (lead->surface->flags & 0x2000000))
            return;
        ShineCollisionSurface* surface = lead->surface;
        if (surface->flags & 0x800000) {
            float radius = TraceBoxRadius(maxs[0], maxs[1], maxs[2]);
            if (radius < 10) {
                CollisionMaterial* material = (CollisionMaterial*)surface->material;
                if (!material) {
                    surface->flags &= ~0x800000;
                    return;
                }
                int layer, map = -1;
                int masked = material->flags & 0x40;
                for (layer = 0; layer < material->count; ++layer) {
                    for (map = 0; map < material->layers[layer].count; ++map) {
                        if (masked) {
                            if (material->layers[layer].maps[map]->masked)
                                goto found;
                        } else if (material->layers[layer].maps[map]->texture
                                   || (material->layers[layer].maps[map]->indirect
                                       && !material->layers[layer].maps[map]->disabled))
                            goto found;
                    }
                }
            found:
                if (layer != material->count) {
                    CollisionLayer* pass = &((CollisionMaterial*)surface->material)->layers[layer];
                    if (map != pass->count) {
                        CollisionMap* entry = pass->maps[map];
                        if (entry->texture || entry->indirect) {
                            CollisionTexture* texture = entry->texture ? entry->texture : *entry->indirect;
                            if (texture && texture->alpha) {
                                int width = texture->width;
                                float w = (float)width, h = (float)texture->height;
                                Vector3 p;
                                HitPoint(from, to, enter, p);
                                float u = ((p[0] * surface->texU[0] + p[1] * surface->texU[1]
                                            + p[2] * surface->texU[2])
                                           + surface->texU[3])
                                          / w;
                                float v = ((p[0] * surface->texV[0] + p[1] * surface->texV[1]
                                            + p[2] * surface->texV[2])
                                           + surface->texV[3])
                                          / h;
                                int x = Texel(u, w);
                                float vFraction = v - floor(v);
                                int y = (int)(vFraction * h);
                                int r = (int)radius;
                                int x1 = x + r;
                                int y0 = y - r;
                                int y1 = y + r;
                                int sum = 0;
                                // Wrap each coordinate by at most one texture extent.
                                for (int column = x - r; column <= x1; ++column) {
                                    unsigned char* alpha = texture->alpha;
                                    const int& height = texture->height;
                                    int wrappedX;
                                    if (column < 0) {
                                        width = texture->width;
                                        wrappedX = column + width;
                                    } else {
                                        width = texture->width;
                                        if (column >= width)
                                            wrappedX = column - width;
                                        else
                                            wrappedX = column;
                                    }

                                    for (int row = y0; row <= y1; ++row) {
                                        int wrappedY;
                                        if (row < 0)
                                            wrappedY = row + height;
                                        else if (row >= height)
                                            wrappedY = row - height;
                                        else
                                            wrappedY = row;
                                        sum += alpha[wrappedY * width + wrappedX];
                                        if (sum > 120)
                                            goto hit;
                                    }
                                }
                                // A sum of exactly 120 is accepted after the full scan.
                                if (sum < 120)
                                    return;
                            }
                        }
                    }
                }
            }
        }
    hit:
        result->fraction = (float)enter;
        result->plane = *g_pSelectedBrushClipPlane;
        result->surface = lead->surface;
        result->contents = brush->contents;
    }
}

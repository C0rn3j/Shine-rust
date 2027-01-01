#include "../ShineMap/lightmap.h"

extern "C" {
extern void* AllocateCompilerMemory(int);
extern void FreeCompilerMemory(void*);
extern void* memcpy(void*, const void*, unsigned);

// v50 0x00428020, v51 0x004282d0
void FreeBakeMesh(BakeMesh* mesh) {
    FreeCompilerMemory(mesh->vertices);
    FreeCompilerMemory(mesh);
}

// v50 0x00428040, v51 0x004282f0
MapPatch* AllocatePatchGrid(int width, int height) {
    MapPatch* patch = (MapPatch*)AllocateCompilerMemory(sizeof(MapPatch));
    MapDrawVertex* vertices = (MapDrawVertex*)AllocateCompilerMemory(width * height * sizeof(MapDrawVertex));
    patch->mesh.width = width;
    patch->mesh.vertices = vertices;
    patch->mesh.height = height;
    return patch;
}

#ifndef SHINEMAP_V51
// v50 0x00428080
BakeMesh* CopyBakeMesh(BakeMesh* source) {
    BakeMesh* copy = (BakeMesh*)AllocateCompilerMemory(sizeof(BakeMesh));
    copy->width = source->width;
    copy->height = source->height;
    MapDrawVertex* vertices = (MapDrawVertex*)AllocateCompilerMemory(source->width * source->height * sizeof(MapDrawVertex));
    memcpy(vertices, source->vertices, source->width * source->height * sizeof(MapDrawVertex));
    copy->vertices = vertices;
    return copy;
}
#endif

// v50 0x004280e0, v51 0x00428330
BakeMesh* TransposeBakeMesh(BakeMesh* source) {
    BakeMesh* result = (BakeMesh*)AllocateCompilerMemory(sizeof(BakeMesh));
    result->width = source->height;
    result->height = source->width;
    MapDrawVertex* vertices = (MapDrawVertex*)AllocateCompilerMemory(source->height * source->width * sizeof(MapDrawVertex));
    result->vertices = vertices;
    for (int y = 0; y < source->height; y++)
        for (int x = 0; x < source->width; x++)
            vertices[x * result->width + y] = source->vertices[y * source->width + x];
    FreeBakeMesh(source);
    return result;
}

// v50 0x00428190, v51 0x004283e0
void InvertBakeMeshRows(BakeMesh* mesh) {
    for (int y = 0; y < mesh->height; y++) {
        for (int x = 0; x < mesh->width / 2; x++) {
            int left = y * mesh->width + x;
            MapDrawVertex temp = mesh->vertices[left];
            int right = (y + 1) * mesh->width - x - 1;
            mesh->vertices[left] = mesh->vertices[right];
            mesh->vertices[right] = temp;
        }
    }
}

// v50 0x00428710, v51 0x00428960
// Patch grids have odd dimensions. Smooth the odd controls vertically first.
void SmoothPatchMeshCorners(BakeMesh mesh) {
    for (int x = 0; x < mesh.width; x++) {
        for (int y = 1; y < mesh.height; y += 2) {
            for (int k = 0; k < 3; k++) {
                double previous = mesh.vertices[(y-1)*mesh.width+x].position[k];
                mesh.vertices[y*mesh.width+x].position[k] =
                    ((previous + mesh.vertices[y*mesh.width+x].position[k]) * 0.5 +
                     (mesh.vertices[(y+1)*mesh.width+x].position[k] + mesh.vertices[y*mesh.width+x].position[k]) * 0.5) * 0.5;
            }
        }
    }
    for (int y = 0; y < mesh.height; y++) {
        for (int x = 1; x < mesh.width; x += 2) {
            for (int k = 0; k < 3; k++) {
                double previous = mesh.vertices[y*mesh.width+x-1].position[k];
                mesh.vertices[y*mesh.width+x].position[k] =
                    ((previous + mesh.vertices[y*mesh.width+x].position[k]) * 0.5 +
                     (mesh.vertices[y*mesh.width+x+1].position[k] + mesh.vertices[y*mesh.width+x].position[k]) * 0.5) * 0.5;
            }
        }
    }
}

// v50 0x00428e30, v51 0x00429080
void LerpBakeVertex(MapDrawVertex* a, MapDrawVertex* b, MapDrawVertex* out) {
    out->position[0] = (a->position[0] + b->position[0]) * 0.5;
    out->position[1] = (a->position[1] + b->position[1]) * 0.5;
    out->position[2] = (a->position[2] + b->position[2]) * 0.5;
    out->uv[0] = (a->uv[0] + b->uv[0]) * 0.5;
    out->uv[1] = (a->uv[1] + b->uv[1]) * 0.5;
    out->lightmap[0] = (a->lightmap[0] + b->lightmap[0]) * 0.5;
    out->lightmap[1] = (a->lightmap[1] + b->lightmap[1]) * 0.5;
    out->color[0] = (a->color[0] + b->color[0]) >> 1;
    out->color[1] = (a->color[1] + b->color[1]) >> 1;
    out->color[2] = (a->color[2] + b->color[2]) >> 1;
    out->color[3] = (a->color[3] + b->color[3]) >> 1;
}
}

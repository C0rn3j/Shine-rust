extern "C" {
extern double sqrt(double);
extern double fabs(double);
extern void* __cdecl memcpy(void*, const void*, unsigned);
#pragma intrinsic(sqrt, fabs, memcpy)

extern void qsort(void*, unsigned, unsigned, int (__cdecl *)(const void*, const void*));
extern void* AllocateCompilerMemory(unsigned);
extern void FreeCompilerMemory(void*);
extern void AbortCompiler(const char*, ...);
extern void PrintVerboseMessage(const char*, ...);
extern void BuildOrthonormalBasis(float*, float*, float*);

#define Dot(a, b) ((a)[0]*(b)[0] + (a)[1]*(b)[1] + (a)[2]*(b)[2])

struct DrawVert {
    float xyz[3];
    float st[2];
    float lightmap[2];
    float normal[3];
    unsigned char color[4];
};

struct MapDrawSurface {
    unsigned char pad00[0x2c];
    int numVerts;
    DrawVert* verts;
    unsigned char pad34[0x3c];
    int patch;
    int patchWidth;
    int patchHeight;
    int miscModel;
    int field_80;
    int pad84;
};

struct MapEntity {
    unsigned char pad00[0x18];
    int firstDrawSurf;
};

struct TJunctionVertex {
    float intercept;
    float xyz[3];
    TJunctionVertex* prev;
    TJunctionVertex* next;
};

struct TJunctionEdge {
    float normal1[3];
    float dist1;
    float normal2[3];
    float dist2;
    float origin[3];
    float dir[3];
    TJunctionVertex chain;
};

struct OriginalEdge {
    DrawVert* dv[2];
    float length;
};

extern int g_nMapDrawSurfaces;
extern MapDrawSurface g_aMapDrawSurfaces[];

extern int g_nNumOriginalEdges;
extern OriginalEdge g_aOriginalEdges[0x10000];
extern int g_nNumEdgeLines;
extern TJunctionEdge g_aEdgeLines[0x10000];

extern int g_nDegenerateEdges;
extern int g_nAddedVerts;
extern int g_nTotalVerts;
extern int g_nNaturalVerts;
extern int g_nRotatedVerts;
extern int g_nCantOrderVerts;

static inline float NormalizeCopy(float* in, float* out) {
    double length = sqrt(in[0]*in[0] + in[1]*in[1] + in[2]*in[2]);
    if (length == 0.0) {
        out[0] = out[1] = out[2] = 0;
        return 0;
    }
    double ilength = 1.0 / length;
    out[0] = in[0] * ilength;
    out[1] = in[1] * ilength;
    out[2] = in[2] * ilength;
    return length;
}

static inline float Dot3(const float* a, const float* b) {
    return a[0]*b[0] + a[1]*b[1] + a[2]*b[2];
}

void InsertTJunctionVertex(float* point, TJunctionEdge* edge) {
    float delta[3];
    delta[0] = point[0] - edge->origin[0];
    delta[1] = point[1] - edge->origin[1];
    delta[2] = point[2] - edge->origin[2];
    float d = delta[0]*edge->dir[0] + (delta[1]*edge->dir[1] + delta[2]*edge->dir[2]);
    TJunctionVertex* v = (TJunctionVertex*)AllocateCompilerMemory(sizeof(TJunctionVertex));
    v->intercept = d;
    v->xyz[0] = point[0];
    v->xyz[1] = point[1];
    v->xyz[2] = point[2];

    if (edge->chain.next == &edge->chain) {
        edge->chain.prev = v;
        edge->chain.next = v;
        v->prev = &edge->chain;
        v->next = &edge->chain;
        return;
    }

    TJunctionVertex* j;
    for (j = edge->chain.next; j != &edge->chain; j = j->next) {
        d = v->intercept - j->intercept;
        if (d > -0.25 && d < 0.25) {
            FreeCompilerMemory(v);
            return;
        }
        if (v->intercept < j->intercept) {
            break;
        }
    }

    v->next = j;
    v->prev = j->prev;
    j->prev->next = v;
    j->prev = v;
}

int FindOrCreateTJunctionEdge(float* start, float* end, int nonAxial) {
    float dir[3];
    dir[0] = end[0] - start[0];
    dir[1] = end[1] - start[1];
    dir[2] = end[2] - start[2];
    float len = NormalizeCopy(dir, dir);
    if (len < 0.1) {
        g_nDegenerateEdges++;
        return -1;
    }

    if (!nonAxial && fabs(dir[0] + dir[1] + dir[2]) != 1.0) {
        if (g_nNumOriginalEdges == 0x10000) {
            AbortCompiler("MAX_ORIGINAL_EDGES");
        }
        g_aOriginalEdges[g_nNumOriginalEdges].length = len;
        g_aOriginalEdges[g_nNumOriginalEdges].dv[0] = (DrawVert*)start;
        g_aOriginalEdges[g_nNumOriginalEdges].dv[1] = (DrawVert*)end;
        g_nNumOriginalEdges++;
        return -1;
    }

    for (int i = 0; i < g_nNumEdgeLines; i++) {
        TJunctionEdge* e = &g_aEdgeLines[i];
        float d = e->normal1[1]*start[1] + e->normal1[0]*start[0] + e->normal1[2]*start[2] - e->dist1;
        if (d < -0.25 || d > 0.25) continue;
        d = Dot(e->normal2, start) - e->dist2;
        if (d < -0.25 || d > 0.25) continue;
        d = e->normal1[1]*end[1] + e->normal1[0]*end[0] + e->normal1[2]*end[2] - e->dist1;
        if (d < -0.25 || d > 0.25) continue;
        d = Dot(e->normal2, end) - e->dist2;
        if (d < -0.25 || d > 0.25) continue;
        InsertTJunctionVertex(start, e);
        InsertTJunctionVertex(end, e);
        return i;
    }

#ifdef SHINEMAP_V51
    if (g_nNumEdgeLines >= 0x10000) {
#else
    if (g_nNumEdgeLines == 0x10000) {
#endif
        AbortCompiler("MAX_EDGE_LINES");
    }
    TJunctionEdge* e = &g_aEdgeLines[g_nNumEdgeLines++];
    e->chain.prev = &e->chain;
    e->chain.next = &e->chain;
    e->origin[0] = start[0];
    e->origin[1] = start[1];
    e->origin[2] = start[2];
    e->dir[0] = dir[0];
    e->dir[1] = dir[1];
    e->dir[2] = dir[2];
    BuildOrthonormalBasis(e->dir, e->normal1, e->normal2);
    e->dist1 = Dot(e->normal1, e->origin);
    e->dist2 = Dot(e->normal2, e->origin);
    InsertTJunctionVertex(start, e);
    InsertTJunctionVertex(end, e);
    return g_nNumEdgeLines - 1;
}

static inline float NormalizeInPlace(float* v) {
    float length = sqrt(v[0]*v[0] + v[1]*v[1] + v[2]*v[2]);
    if (length == 0.0) {
        v[0] = v[1] = v[2] = 0.0f;
        return 0.0f;
    }
    float ilength = 1.0 / length;
    v[0] *= ilength;
    v[1] *= ilength;
    v[2] *= ilength;
    return length;
}

int CheckPointsCollinear(float* p0, float* p1, float* p2) {
    float v[3], dir[3];
    v[0] = p1[0] - p0[0];
    v[1] = p1[1] - p0[1];
    v[2] = p1[2] - p0[2];
    dir[0] = p2[0] - p0[0];
    dir[1] = p2[1] - p0[1];
    dir[2] = p2[2] - p0[2];
    if (NormalizeCopy(dir, dir) == 0.0f) {
        return 0;
    }
    float d = v[0]*dir[0] + v[1]*dir[1] + v[2]*dir[2];
    float scaled[3];
    scaled[0] = dir[0] * d;
    scaled[1] = dir[1] * d;
    scaled[2] = dir[2] * d;
    dir[0] = v[0] - scaled[0];
    dir[1] = v[1] - scaled[1];
    dir[2] = v[2] - scaled[2];
    float dist = sqrt(dir[0]*dir[0] + dir[1]*dir[1] + dir[2]*dir[2]);
    if (dist < 0.1) {
        return 1;
    }
    return 0;
}

void RegisterPatchTJunctionEdges(MapDrawSurface* ds) {
    int i, j;
    for (i = 0; i < ds->patchWidth - 2; i += 2) {
        DrawVert* dv1 = &ds->verts[i];
        DrawVert* dv2 = &ds->verts[i + 1];
        DrawVert* dv3 = &ds->verts[i + 2];
        if (CheckPointsCollinear(dv1->xyz, dv2->xyz, dv3->xyz)) {
            FindOrCreateTJunctionEdge(dv1->xyz, dv3->xyz, 0);
        }
        dv1 = &ds->verts[(ds->patchHeight - 1) * ds->patchWidth + i];
        dv2 = &ds->verts[(ds->patchHeight - 1) * ds->patchWidth + i + 1];
        dv3 = &ds->verts[(ds->patchHeight - 1) * ds->patchWidth + i + 2];
        if (CheckPointsCollinear(dv1->xyz, dv2->xyz, dv3->xyz)) {
            FindOrCreateTJunctionEdge(dv1->xyz, dv3->xyz, 0);
        }
    }
    for (j = 0; j < ds->patchHeight - 2; j += 2) {
        DrawVert* dv1 = &ds->verts[j * ds->patchWidth];
        DrawVert* dv2 = &ds->verts[(j + 1) * ds->patchWidth];
        DrawVert* dv3 = &ds->verts[(j + 2) * ds->patchWidth];
        if (CheckPointsCollinear(dv1->xyz, dv2->xyz, dv3->xyz)) {
            FindOrCreateTJunctionEdge(dv1->xyz, dv3->xyz, 0);
        }
        dv1 = &ds->verts[(j + 1) * ds->patchWidth - 1];
        dv2 = &ds->verts[(j + 2) * ds->patchWidth - 1];
        dv3 = &ds->verts[(j + 3) * ds->patchWidth - 1];
        if (CheckPointsCollinear(dv1->xyz, dv2->xyz, dv3->xyz)) {
            FindOrCreateTJunctionEdge(dv1->xyz, dv3->xyz, 0);
        }
    }
}

void FixSurfaceTJunctions(MapDrawSurface* ds) {
    int numVerts = 0;
    DrawVert verts[256];
    int originalVerts[256];
    int edgeCounts[256];
    int startIndex[256];

    for (int i = 0; i < ds->numVerts; i++) {
        edgeCounts[i] = 0;
        startIndex[i] = numVerts;
        if (numVerts == 256) {
            AbortCompiler("MAX_SURFACE_VERTS");
        }
        DrawVert* dv = &ds->verts[i];
        verts[numVerts] = *dv;
        originalVerts[numVerts] = i;
        numVerts++;

        DrawVert* dv2 = &ds->verts[(i + 1) % ds->numVerts];
        int edgeIdx = (int)dv->lightmap[0];
        if (edgeIdx == -1) continue;
        TJunctionEdge* e = &g_aEdgeLines[edgeIdx];

        float delta[3];
        delta[0] = dv->xyz[0] - e->origin[0];
        delta[1] = dv->xyz[1] - e->origin[1];
        delta[2] = dv->xyz[2] - e->origin[2];
        float s = Dot(delta, e->dir);
        delta[0] = dv2->xyz[0] - e->origin[0];
        delta[1] = dv2->xyz[1] - e->origin[1];
        delta[2] = dv2->xyz[2] - e->origin[2];
        float t = Dot(delta, e->dir);

        TJunctionVertex* j;
        if (s < t) {
            j = e->chain.next;
        } else {
            j = e->chain.prev;
        }
        while (j != &e->chain) {
            if (s < t) {
                if (j->intercept > t - 0.1) break;
            } else {
                if (j->intercept < t + 0.1) break;
            }
            if ((s < t && j->intercept > s + 0.1) || (s > t && j->intercept < s - 0.1)) {
                if (numVerts == 256) {
                    AbortCompiler("MAX_SURFACE_VERTS");
                }
                DrawVert* out = &verts[numVerts];
                out->xyz[0] = j->xyz[0];
                out->xyz[1] = j->xyz[1];
                out->xyz[2] = j->xyz[2];
                out->normal[0] = dv->normal[0];
                out->normal[1] = dv->normal[1];
                out->normal[2] = dv->normal[2];
                for (int k = 0; k < 2; k++) {
                    out->st[k] = dv->st[k] + ((j->intercept - s) / (t - s)) * (dv2->st[k] - dv->st[k]);
                }
                originalVerts[numVerts] = i;
                numVerts++;
                edgeCounts[i]++;
            }
            if (s < t) {
                j = j->next;
            } else {
                j = j->prev;
            }
        }
    }

    g_nAddedVerts += (numVerts - ds->numVerts);
    g_nTotalVerts += numVerts;

    int best;
    for (best = 0; best < numVerts; best++) {
        if (originalVerts[best] != originalVerts[(best + 1) % numVerts] &&
            originalVerts[(best + numVerts - 1) % numVerts] != originalVerts[(best + numVerts - 2) % numVerts]) {
            break;
        }
    }

    if (best == 0) {
        g_nNaturalVerts++;
        ds->numVerts = numVerts;
        ds->verts = (DrawVert*)AllocateCompilerMemory(numVerts * sizeof(DrawVert));
        memcpy(ds->verts, verts, ds->numVerts * sizeof(DrawVert));
        return;
    }

    if (best == numVerts) {
        g_nCantOrderVerts++;
    } else {
        g_nRotatedVerts++;
    }

    ds->numVerts = numVerts;
    ds->verts = (DrawVert*)AllocateCompilerMemory(numVerts * sizeof(DrawVert));
#ifdef SHINEMAP_V51
    for (i = 0; i < ds->numVerts; i++) {
        ds->verts[i] = verts[(i + best) % ds->numVerts];
    }
#else
    memcpy(ds->verts, verts, ds->numVerts * sizeof(DrawVert));
    for (i = 0; i > ds->numVerts; i++) {
        ds->verts[i] = verts[(i + best) % ds->numVerts];
    }
#endif
}

int __cdecl CompareTJunctionVertices(const void* a, const void* b) {
    const OriginalEdge* ea = (const OriginalEdge*)a;
    const OriginalEdge* eb = (const OriginalEdge*)b;
    if (ea->length < eb->length) return -1;
    return 0;
}

void FixTJunctions(MapEntity* ent) {
    PrintVerboseMessage("----- FixTJunctions -----\n");
    g_nNumEdgeLines = 0;
    g_nNumOriginalEdges = 0;

    int i, j;
    for (i = ent->firstDrawSurf; i < g_nMapDrawSurfaces; i++) {
        MapDrawSurface* ds = &g_aMapDrawSurfaces[i];
        if (ds->patch) {
            RegisterPatchTJunctionEdges(ds);
        }
#ifdef SHINEMAP_V51
        else if (!ds->miscModel && !ds->field_80) {
#else
        else if (!ds->miscModel) {
#endif
            for (j = 0; j < ds->numVerts; j++) {
                DrawVert* dv1 = &ds->verts[j];
                DrawVert* dv2 = &ds->verts[(j + 1) % ds->numVerts];
                dv1->lightmap[0] = (float)FindOrCreateTJunctionEdge(dv1->xyz, dv2->xyz, 0);
            }
        }
    }

    int axial = g_nNumEdgeLines;
    qsort(g_aOriginalEdges, g_nNumOriginalEdges, sizeof(OriginalEdge), CompareTJunctionVertices);
    for (i = 0; i < g_nNumOriginalEdges; i++) {
        OriginalEdge* oe = &g_aOriginalEdges[i];
        oe->dv[0]->lightmap[0] = (float)FindOrCreateTJunctionEdge(oe->dv[0]->xyz, oe->dv[1]->xyz, 1);
    }

    PrintVerboseMessage("%6i axial edge lines\n", axial);
    PrintVerboseMessage("%6i non-axial edge lines\n", g_nNumEdgeLines - axial);
    PrintVerboseMessage("%6i degenerate edges\n", g_nDegenerateEdges);

    for (i = ent->firstDrawSurf; i < g_nMapDrawSurfaces; i++) {
        MapDrawSurface* ds = &g_aMapDrawSurfaces[i];
#ifdef SHINEMAP_V51
        if (!ds->patch && !ds->miscModel && !ds->field_80) {
#else
        if (!ds->patch && !ds->miscModel) {
#endif
            FixSurfaceTJunctions(ds);
        }
    }

#ifdef SHINEMAP_V51
    PrintVerboseMessage("%6i verts added for tjunctions\n", g_nAddedVerts);
#else
    PrintVerboseMessage("%6i verts added fot tjunctions\n", g_nAddedVerts);
#endif
    PrintVerboseMessage("%6i total verts\n", g_nTotalVerts);
    PrintVerboseMessage("%6i naturally ordered verts\n", g_nNaturalVerts);
    PrintVerboseMessage("%6i rotated ordered verts\n", g_nRotatedVerts);
    PrintVerboseMessage("%6i can't order verts\n", g_nCantOrderVerts);
}
}

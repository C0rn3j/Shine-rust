extern MapPlane g_aMapPlanes[];
extern float ComputeWindingArea(MapWinding* w);
extern MapWinding* CreateBasePlaneWinding(float* normal, float dist);
extern void ClipWindingInPlace(MapWinding** w, float* normal, float dist, float epsilon);

float ComputeBrushVolume(MapBrush* brush) {
    if (!brush)
        return 0;
    int i;
    MapWinding* w = 0;
    for (i = 0; i < brush->nSideCount; i++) {
        w = brush->pSides[i].pWinding;
        if (w) break;
    }
    if (!w)
        return 0;

    float corner[3];
    corner[0] = w->p[0][0];
    corner[1] = w->p[0][1];
    corner[2] = w->p[0][2];
    float volume = 0;
    for (; i < brush->nSideCount; i++) {
        MapBrushSide* side = &brush->pSides[i];
        w = brush->pSides[i].pWinding;
        if (!w) continue;
        MapPlane* plane = &g_aMapPlanes[side->nPlaneIndex];
        float height = -(corner[0] * plane->aNormal[0]
                       + corner[1] * plane->aNormal[1]
                       + corner[2] * plane->aNormal[2] - plane->flDistance);
        volume += height * ComputeWindingArea(w);
    }
    return volume / 3;
}

static inline void ClearBounds(float* mins, float* maxs) {
    mins[0] = mins[1] = mins[2] = 99999;
    maxs[0] = maxs[1] = maxs[2] = -99999;
}

static inline void AddPointToBounds(float* point, float* mins, float* maxs) {
    for (int k = 0; k < 3; k++) {
        float value = point[k];
        if (value < mins[k]) mins[k] = value;
        if (value > maxs[k]) maxs[k] = value;
    }
}

int ComputeBrushBounds(MapBrush* brush) {
    ClearBounds(brush->aMins, brush->aMaxs);
    int i;
    for (i = 0; i < brush->nSideCount; i++) {
        MapWinding* w = brush->pSides[i].pWinding;
        if (!w) continue;
        for (int j = 0; j < w->numpoints; j++) {
            AddPointToBounds(w->p[j], brush->aMins, brush->aMaxs);
        }
    }
    for (i = 0; i < 3; i++) {
        if (brush->aMins[i] < -32768 || brush->aMins[i] > 32768 ||
            brush->aMaxs[i] < -32768 || brush->aMaxs[i] > 32768)
            return 0;
    }
    return 1;
}

int BuildBrushWindings(MapBrush* brush) {
    for (int i = 0; i < brush->nSideCount; i++) {
        MapBrushSide* side = &brush->pSides[i];
        MapPlane* plane = &g_aMapPlanes[side->nPlaneIndex];
        MapWinding* w = CreateBasePlaneWinding(plane->aNormal, plane->flDistance);
        for (int j = 0; j < brush->nSideCount && w; j++) {
            if (i == j) continue;
            if ((brush->pSides[i].nPlaneIndex ^ 1) == brush->pSides[j].nPlaneIndex)
                continue;
            if (brush->pSides[j].nField24 || brush->pSides[j].nSkipEmission)
                continue;
            plane = &g_aMapPlanes[brush->pSides[j].nPlaneIndex ^ 1];
            ClipWindingInPlace(&w, plane->aNormal, plane->flDistance, 0);
        }
        side->pWinding = w;
    }
    return ComputeBrushBounds(brush);
}

extern void SplitBrushByPlane(MapBrush* brush, int plane, MapBrush** front, MapBrush** back);

int FilterBrushIntoTreeRecursive(MapBrush* brush, BspBuildNode* node) {
    if (!brush)
        return 0;
    if (node->nPlaneIndex == -1) {
        brush->pNext = node->pBrushes;
        node->pBrushes = brush;
        if (!brush->nDetail) {
            if (brush->nSolid) {
                node->nAreaportal = 0;
                node->nOpaque = 1;
            } else if ((brush->dwContents & 0x8000) && !node->nOpaque) {
                node->nAreaportal = 1;
            }
        }
        return 1;
    }

    MapBrush *front, *back;
    SplitBrushByPlane(brush, node->nPlaneIndex, &front, &back);
    FreeMapBrush(brush);
    int count = FilterBrushIntoTreeRecursive(front, node->pFront);
    count += FilterBrushIntoTreeRecursive(back, node->pBack);
    return count;
}

extern void PrintVerboseMessage(const char* format, ...);

static inline void FilterBrushList(MapObject* object, BspBuildTree* tree, int detail) {
    int brushes = 0, references = 0;
    for (MapBrush* brush = object->pBrushes; brush; brush = brush->pNext) {
        if (!!brush->nDetail != detail) continue;
        brushes++;
        MapBrush* copy = CopyMapBrush(brush);
        int count = FilterBrushIntoTreeRecursive(copy, tree->pRoot);
        references += count;
        if (count) {
            for (int i = 0; i < brush->nSideCount; i++) {
                if (brush->pSides[i].pWinding)
                    brush->pSides[i].nVisible = 1;
            }
        }
    }
    PrintVerboseMessage(detail ? "%5i detail brushes\n" : "%5i structural brushes\n", brushes);
    PrintVerboseMessage("%5i cluster references\n", references);
}

void FilterStructuralBrushesIntoTree(MapObject* object, BspBuildTree* tree) {
    PrintVerboseMessage("----- FilterStructuralBrushesIntoTree -----\n");
    FilterBrushList(object, tree, 0);
}

void FilterDetailBrushesIntoTree(MapObject* object, BspBuildTree* tree) {
    PrintVerboseMessage("----- FilterDetailBrushesIntoTree -----\n");
    FilterBrushList(object, tree, 1);
}

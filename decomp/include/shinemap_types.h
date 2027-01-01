#ifndef SHINEMAP_TYPES_H
#define SHINEMAP_TYPES_H

struct MapPlane {
    float aNormal[3];
    float flDistance;
    int nPlaneType;
    void* pHashNext;
};

struct MapWinding {
    int numpoints;
    float p[4][3];
};

struct MapBrushSide50 {
    int nPlaneIndex;
    int nTextureInfo;
    MapWinding* pWinding;
    MapWinding* pVisibleWinding;
    int nField10;
    unsigned int dwContents;
    unsigned int dwSurfaceFlags;
    int nField1c;
    int nVisible;
    int nField24;
    int nSkipEmission;
    int nField2c;
    unsigned char aTextureDefinition[60];
};

struct MapBrushSide51 {
    int nPlaneIndex;
    int nTextureInfo;
    MapWinding* pWinding;
    MapWinding* pVisibleWinding;
    int nField10;
    unsigned int dwContents;
    unsigned int dwSurfaceFlags;
    int nField1c;
    int nVisible;
    int nField24;
    int nSkipEmission;
    int nField2c;
    unsigned char aTextureDefinition[60];
    unsigned char aReserved6c_v51[28];
};

struct MapBrush50 {
    MapBrush50* pNext;
    int nObjectIndex;
    int nBrushIndex;
    unsigned int dwContents;
    int nSolid;
    int nDetail;
    int nOutputIndex;
    int aPortalAreas[2];
    MapBrush50* pOriginalBrush;
    float aMins[3];
    float aMaxs[3];
    short nSideCount;
    short nField42;
    MapBrushSide50* pSides;
};

struct MapBrush51 {
    MapBrush51* pNext;
    int nObjectIndex;
    int nBrushIndex;
    unsigned int dwContents;
    int nSolid;
    int nDetail;
    int nOutputIndex;
    int aPortalAreas[2];
    MapBrush51* pOriginalBrush;
    float aMins[3];
    float aMaxs[3];
    short nSideCount;
    short nField42;
    MapBrushSide51* pSides;
};

typedef char _check_MapPlane_size[sizeof(MapPlane) == 24 ? 1 : -1];
typedef char _check_MapBrushSide50_size[sizeof(MapBrushSide50) == 108 ? 1 : -1];
typedef char _check_MapBrushSide51_size[sizeof(MapBrushSide51) == 136 ? 1 : -1];
typedef char _check_MapBrush50_size[sizeof(MapBrush50) == 72 ? 1 : -1];
typedef char _check_MapBrush51_size[sizeof(MapBrush51) == 72 ? 1 : -1];

#endif

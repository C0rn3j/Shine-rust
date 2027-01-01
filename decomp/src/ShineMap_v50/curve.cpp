struct CurveVertex {
    float aPosition[3];
    float aUv[2];
};

extern "C" {

extern CurveVertex g_aCurveVertices[];
extern double __cdecl sqrt(double);
#pragma intrinsic(sqrt)

// v50 0x00402840, v51 0x00402a40
void __cdecl AverageFourPoints(float* p0, float* p1, float* p2, float* p3, float* out) {
    out[0] = p0[0] + p1[0];
    out[1] = p0[1] + p1[1];
    out[2] = p0[2] + p1[2];
    out[0] = p2[0] + out[0];
    out[1] = p2[1] + out[1];
    out[2] = p2[2] + out[2];
    out[0] = p3[0] + out[0];
    out[1] = p3[1] + out[1];
    out[2] = p3[2] + out[2];
    out[0] *= 0.25f;
    out[1] *= 0.25f;
    out[2] *= 0.25f;
}

static inline float CurveLength(float* d) {
    return (float)sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
}

static inline void SetCurvePositionAndU(float* pos, int index) {
    g_aCurveVertices[index].aPosition[0] = pos[0];
    g_aCurveVertices[index].aPosition[1] = pos[1];
    g_aCurveVertices[index].aPosition[2] = pos[2];

    float d[3];
    d[0] = g_aCurveVertices[index - 1].aPosition[0] - g_aCurveVertices[index].aPosition[0];
    d[1] = g_aCurveVertices[index - 1].aPosition[1] - g_aCurveVertices[index].aPosition[1];
    d[2] = g_aCurveVertices[index - 1].aPosition[2] - g_aCurveVertices[index].aPosition[2];
    g_aCurveVertices[index].aUv[0] = g_aCurveVertices[index - 1].aUv[0] + CurveLength(d);
}

// v50 0x004028c0, v51 0x00402ac0
void __cdecl WriteCurveVertexArcU(float* pos, int index, float v) {
    SetCurvePositionAndU(pos, index);
    g_aCurveVertices[index].aUv[1] = v;
}

// v50 0x00402950, v51 0x00402b50
void __cdecl WriteCurveVertexArcUV(float* pos, int index, int stride) {
    SetCurvePositionAndU(pos, index);

    float d[3];
    d[0] = g_aCurveVertices[index - stride].aPosition[0] - g_aCurveVertices[index].aPosition[0];
    d[1] = g_aCurveVertices[index - stride].aPosition[1] - g_aCurveVertices[index].aPosition[1];
    d[2] = g_aCurveVertices[index - stride].aPosition[2] - g_aCurveVertices[index].aPosition[2];
    g_aCurveVertices[index].aUv[1] = g_aCurveVertices[index - stride].aUv[1] + CurveLength(d);
}

// v50 0x00402a30, v51 0x00402c30
void __cdecl WriteCurveMidpointArcU(float* a, float* b, int index, float v) {
    float mid[3];
    for (int i = 0; i < 3; ++i)
        mid[i] = (a[i] + b[i]) * 0.5;
    WriteCurveVertexArcU(mid, index, v);
}

// v50 0x00402ae0, v51 0x00402ce0
void __cdecl WriteCurveMidpointArcUV(float* a, float* b, int index, int stride) {
    float mid[3];
    for (int i = 0; i < 3; ++i)
        mid[i] = (a[i] + b[i]) * 0.5;
    WriteCurveVertexArcUV(mid, index, stride);
}

// v50 0x00402be0, v51 0x00402de0
void __cdecl WriteCurveQuadCenterArcUV(float* p0, float* p1, float* p2, float* p3,
                                      int index, int stride) {
    float center[3];
    AverageFourPoints(p0, p1, p2, p3, center);
    WriteCurveVertexArcUV(center, index, stride);
}

}

#include "ogl_tess.h"
#include "ogl_curve_math.h"

// 0x200a58c0: Q3 tr_curve.c neighbors[8][2]
static const int g_curveNeighbors[8][2] = {
    {0, 1}, {1, 1}, {1, 0}, {1, -1}, {0, -1}, {-1, -1}, {-1, 0}, {-1, 1}
};

// 0x2004cc80: MakeMeshNormals (Q3 tr_curve.c)
void CTess::ComputeCurveGridVertexNormals(int width, int height, OGLCurveVertex grid[65][65]) {
    int i, j, k, dist;
    float normal[3];
    float sum[3];
    float base[3];
    float delta[3];
    int x, y;
    float around[8][3];
    int good[8];
    int wrapWidth, wrapHeight;
    float len;

    wrapWidth = 0;
    for (i = 0; i < height; i++) {
        delta[0] = grid[i][0].components[0] - grid[i][width - 1].components[0];
        delta[1] = grid[i][0].components[1] - grid[i][width - 1].components[1];
        delta[2] = grid[i][0].components[2] - grid[i][width - 1].components[2];
        len = (float)sqrt(delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]);
        if (len > 1.0)
            break;
    }
    if (i == height) wrapWidth = 1;

    wrapHeight = 0;
    for (i = 0; i < width; i++) {
        delta[0] = grid[0][i].components[0] - grid[height - 1][i].components[0];
        delta[1] = grid[0][i].components[1] - grid[height - 1][i].components[1];
        delta[2] = grid[0][i].components[2] - grid[height - 1][i].components[2];
        len = (float)sqrt(delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]);
        if (len > 1.0)
            break;
    }
    if (i == width) wrapHeight = 1;

    for (i = 0; i < width; i++) {
        for (j = 0; j < height; j++) {
            OGLCurveVertex* dv = &grid[j][i];
            base[0] = grid[j][i].components[0];
            base[1] = grid[j][i].components[1];
            base[2] = grid[j][i].components[2];
            for (k = 0; k < 8; k++) {
                around[k][0] = around[k][1] = around[k][2] = 0.0f;
                good[k] = 0;
                for (dist = 1; dist <= 3; dist++) {
                    x = i + g_curveNeighbors[k][0] * dist;
                    y = j + g_curveNeighbors[k][1] * dist;
                    if (wrapWidth) {
                        if (x < 0) x = width - 1 + x;
                        else if (x >= width) x = 1 + x - width;
                    }
                    if (wrapHeight) {
                        if (y < 0) y = height - 1 + y;
                        else if (y >= height) y = 1 + y - height;
                    }
                    if (x < 0 || x >= width || y < 0 || y >= height)
                        break;
                    delta[0] = grid[y][x].components[0] - base[0];
                    delta[1] = grid[y][x].components[1] - base[1];
                    delta[2] = grid[y][x].components[2] - base[2];
                    if (CurveVecNormalize(delta) != 0.0f) {
                        around[k][0] = delta[0];
                        around[k][1] = delta[1];
                        around[k][2] = delta[2];
                        good[k] = 1;
                        break;
                    }
                }
            }

            // Reuse the finished neighbor coordinate as the face count.
            // VC6 drops the tally, but a separate local changes x87 load order.
            x = 0;
            sum[0] = sum[1] = sum[2] = 0.0f;
            for (k = 0; k < 8; k++) {
                if (!good[k] || !good[(k + 1) & 7])
                    continue;
                const float* here = around[k];
                const float* next = around[(k + 1) & 7];
                normal[0] = next[1] * here[2] - next[2] * here[1];
                normal[1] = next[2] * here[0] - next[0] * here[2];
                normal[2] = next[0] * here[1] - next[1] * here[0];
                if (CurveVecNormalize(normal) == 0.0f)
                    continue;
                sum[0] += normal[0];
                sum[1] += normal[1];
                sum[2] += normal[2];
                x++;
            }
            float* dst = grid[j][i].components + 7;
            len = (float)sqrt(sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]);
            if (len == 0.0f) {
                dv->components[7] = dv->components[8] = dv->components[9] = 0.0f;
            } else {
                float inv = (float)(1.0 / len);
                dst[0] = sum[0] * inv;
                dst[1] = sum[1] * inv;
                dst[2] = sum[2] * inv;
            }
        }
    }
}

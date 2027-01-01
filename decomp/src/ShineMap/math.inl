extern "C" {
extern double sqrt(double);
extern void* __cdecl memcpy(void*, const void*, unsigned);
#pragma intrinsic(sqrt, memcpy)

static const float g_aIdentity4x4[16] = {
    1.0f, 0.0f, 0.0f, 0.0f,
    0.0f, 1.0f, 0.0f, 0.0f,
    0.0f, 0.0f, 1.0f, 0.0f,
    0.0f, 0.0f, 0.0f, 1.0f
};

#define Dot(a,b) ((a)[0]*(b)[0] + (a)[1]*(b)[1] + (a)[2]*(b)[2])

static inline void Cross(float* a, float* b, float* out) {
    out[0] = a[1]*b[2] - a[2]*b[1];
    out[1] = a[2]*b[0] - a[0]*b[2];
    out[2] = a[0]*b[1] - a[1]*b[0];
}

static inline float Normalize(float* v) {
    float length = sqrt(Dot(v, v));
    if (!length) return 0;
    float scale = 1.0f / length;
    v[0] *= scale;
    v[1] *= scale;
    v[2] *= scale;
    return scale;
}

void BuildOrthonormalBasis(float* normal, float* right, float* up) {
    right[1] = -normal[0];
    right[2] = normal[1];
    right[0] = normal[2];
    float d = -Dot(right, normal);
    right[0] += d * normal[0];
    right[1] += d * normal[1];
    right[2] += d * normal[2];
    Normalize(right);
    Cross(right, normal, up);
}

float NormalizeRgbByPeak(float* rgb, float* output) {
    float peak = rgb[0];
    if (rgb[1] > peak) peak = rgb[1];
    if (rgb[2] > peak) peak = rgb[2];
    if (!peak) {
        output[0] = output[1] = output[2] = 0;
    } else {
        output[0] = rgb[0] / peak;
        output[1] = rgb[1] / peak;
        output[2] = rgb[2] / peak;
    }
    return peak;
}

int ComputePlaneFromTriangle(float* plane, float* a, float* b, float* c) {
    float ab[3], ac[3];
    ab[0] = b[0] - a[0];
    ab[1] = b[1] - a[1];
    ab[2] = b[2] - a[2];
    ac[0] = c[0] - a[0];
    ac[1] = c[1] - a[1];
    ac[2] = c[2] - a[2];
    Cross(ac, ab, plane);
    if (!Normalize(plane)) return 0;
    plane[3] = Dot(a, plane);
    return 1;
}

void MultiplyMatrix4x4(float* a, float* b, float* out) {
    for (int i = 0; i < 4; i++) {
        float x = a[i], y = a[i+4], z = a[i+8], w = a[i+12];
        out[i]    = x*b[0]  + y*b[1]  + z*b[2]  + w*b[3];
        out[i+4]  = x*b[4]  + y*b[5]  + z*b[6]  + w*b[7];
        out[i+8]  = x*b[8]  + y*b[9]  + z*b[10] + w*b[11];
        out[i+12] = x*b[12] + y*b[13] + z*b[14] + w*b[15];
    }
}

void InvertMatrix4x4(float* in_matrix, float* out_matrix) {
    if (in_matrix[3] == 0.0 && in_matrix[7] == 0.0 && in_matrix[11] == 0.0 && in_matrix[15] == 1.0) {
        float tmp[16];
        tmp[0] = in_matrix[5] * in_matrix[10] - in_matrix[9] * in_matrix[6];
        tmp[1] = in_matrix[9] * in_matrix[2] - in_matrix[1] * in_matrix[10];
        tmp[2] = in_matrix[1] * in_matrix[6] - in_matrix[2] * in_matrix[5];
        float det = tmp[0] * in_matrix[0] + tmp[1] * in_matrix[4] + tmp[2] * in_matrix[8];
        if (det == 0.0f) {
            memcpy(out_matrix, g_aIdentity4x4, sizeof(g_aIdentity4x4));
            return;
        }
        float invDet = 1.0f / det;
        tmp[0] = invDet * tmp[0];
        tmp[1] = invDet * tmp[1];
        tmp[2] = invDet * tmp[2];
        tmp[3] = 0.0f;
        float s0 = invDet * in_matrix[0];
        float s1 = invDet * in_matrix[4];
        float s2 = invDet * in_matrix[8];
        float s3 = invDet * in_matrix[12];
        tmp[4] = s2 * in_matrix[6] - s1 * in_matrix[10];
        tmp[5] = s0 * in_matrix[10] - s2 * in_matrix[2];
        tmp[6] = s1 * in_matrix[2] - s0 * in_matrix[6];
        tmp[7] = 0.0f;
        float m01 = s0 * in_matrix[5] - s1 * in_matrix[1];
        float m02 = s0 * in_matrix[9] - s2 * in_matrix[1];
        float m12 = s1 * in_matrix[9] - s2 * in_matrix[5];
        float t0 = s1 * in_matrix[13] - s3 * in_matrix[5];
        float t1 = s2 * in_matrix[13] - s3 * in_matrix[9];
        float t2 = s3 * in_matrix[1] - s0 * in_matrix[13];
        tmp[8] = m12;
        tmp[9] = -m02;
        tmp[10] = m01;
        tmp[11] = 0.0f;
        tmp[12] = -(m12 * in_matrix[14] + (t1 * in_matrix[6] - t0 * in_matrix[10]));
        tmp[13] = t2 * in_matrix[10] + (t1 * in_matrix[2] + m02 * in_matrix[14]);
        tmp[14] = -(t2 * in_matrix[6] + (t0 * in_matrix[2] + m01 * in_matrix[14]));
        tmp[15] = 1.0f;
        memcpy(out_matrix, tmp, sizeof(tmp));
        return;
    }

    float invDet = 1.0f / (in_matrix[5] * in_matrix[0] - in_matrix[4] * in_matrix[1]);
    float a[4];
    a[0] = invDet * in_matrix[5];
    a[1] = -(invDet * in_matrix[4]);
    a[2] = -(invDet * in_matrix[1]);
    a[3] = invDet * in_matrix[0];

    float p[4];
    p[0] = a[0] * in_matrix[2] + a[2] * in_matrix[6];
    p[1] = a[1] * in_matrix[2] + a[3] * in_matrix[6];
    p[2] = a[0] * in_matrix[3] + a[2] * in_matrix[7];
    p[3] = a[1] * in_matrix[3] + a[3] * in_matrix[7];

    float q[4];
    q[0] = a[0] * in_matrix[8] + a[1] * in_matrix[9];
    q[1] = a[1] * in_matrix[13] + a[0] * in_matrix[12];
    q[2] = a[2] * in_matrix[8] + a[3] * in_matrix[9];
    q[3] = a[3] * in_matrix[13] + a[2] * in_matrix[12];

    float r[4];
    r[0] = q[0] * in_matrix[2] + q[2] * in_matrix[6];
    r[1] = q[1] * in_matrix[2] + q[3] * in_matrix[6];
    r[2] = q[0] * in_matrix[3] + q[2] * in_matrix[7];
    r[3] = q[1] * in_matrix[3] + q[3] * in_matrix[7];

    float d[4];
    d[0] = r[0] - in_matrix[10];
    d[1] = r[1] - in_matrix[14];
    d[2] = r[2] - in_matrix[11];
    d[3] = r[3] - in_matrix[15];
    invDet = 1.0f / (d[3] * d[0] - d[2] * d[1]);
    float s[4];
    s[0] = d[3] * invDet;
    s[1] = -(d[1] * invDet);
    s[2] = -(d[2] * invDet);
    s[3] = d[0] * invDet;

    out_matrix[8]  = s[0] * q[0] + s[2] * q[1];
    out_matrix[12] = s[1] * q[0] + s[3] * q[1];
    out_matrix[9]  = s[0] * q[2] + s[2] * q[3];
    out_matrix[13] = s[1] * q[2] + s[3] * q[3];

    float o2 = s[0] * p[0] + s[1] * p[2];
    out_matrix[2] = o2;
    float o6 = s[0] * p[1] + s[1] * p[3];
    out_matrix[6] = o6;
    float o3 = s[2] * p[0] + s[3] * p[2];
    out_matrix[3] = o3;
    float o7 = s[2] * p[1] + s[3] * p[3];
    out_matrix[7] = o7;

    float h[4];
    h[0] = o2 * q[0] + o3 * q[1];
    h[1] = o6 * q[0] + o7 * q[1];
    h[2] = o2 * q[2] + o3 * q[3];
    h[3] = o6 * q[2] + o7 * q[3];

    out_matrix[0] = a[0] - h[0];
    out_matrix[4] = a[1] - h[1];
    out_matrix[1] = a[2] - h[2];
    out_matrix[5] = a[3] - h[3];
    out_matrix[10] = -s[0];
    out_matrix[14] = -s[1];
    out_matrix[11] = -s[2];
    out_matrix[15] = -s[3];
}
}

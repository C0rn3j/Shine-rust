extern "C" {
extern double sqrt(double);
#pragma intrinsic(sqrt)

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
}

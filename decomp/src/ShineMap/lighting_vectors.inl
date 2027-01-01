extern "C" {
extern double sqrt(double);
#pragma intrinsic(sqrt)

void CrossLightingVectors(float* a, float* b, float* out) {
    out[0] = a[1]*b[2] - a[2]*b[1];
    out[1] = a[2]*b[0] - a[0]*b[2];
    out[2] = a[0]*b[1] - a[1]*b[0];
}

float NormalizeLightingVector(float* v, float* out) {
    double length = sqrt(v[0]*v[0] + v[1]*v[1] + v[2]*v[2]);
    if (length == 0.0) {
        out[0] = out[1] = out[2] = 0;
        return 0;
    }
    double scale = 1.0 / length;
    out[0] = v[0]*scale;
    out[1] = v[1]*scale;
    out[2] = v[2]*scale;
    return length;
}
}

extern "C" {
extern void* memset(void*, int, unsigned int);
extern double cos(double);
extern double sin(double);
#pragma intrinsic(memset, cos, sin)

extern void MultiplyMatrix4x4(float* a, float* b, float* out);

void SetMatrix4x4Identity(float* mat) {
    memset(mat, 0, sizeof(float[16]));
    mat[0] = mat[5] = mat[10] = mat[15] = 1.0f;
}

void TranslateMatrix4x4(float* mat, float* offset) {
    float translation[16];
    SetMatrix4x4Identity(translation);
    translation[12] = offset[0];
    translation[13] = offset[1];
    translation[14] = offset[2];
    MultiplyMatrix4x4(mat, translation, mat);
}

void RotateMatrix4x4X(float* mat, float angle) {
    float rotation[16];
    angle *= 3.14159265f;
    angle /= 180.0f;
    SetMatrix4x4Identity(rotation);
    float c = (float)cos(angle);
    float s = (float)sin(angle);
    rotation[5] = c;
    rotation[6] = s;
    rotation[9] = -s;
    rotation[10] = c;
    MultiplyMatrix4x4(mat, rotation, mat);
}

void RotateMatrix4x4Y(float* mat, float angle) {
    float rotation[16];
    angle *= 3.14159265f;
    angle /= 180.0f;
    SetMatrix4x4Identity(rotation);
    float c = (float)cos(angle);
    float s = (float)sin(angle);
    rotation[0] = c;
    rotation[2] = -s;
    rotation[8] = s;
    rotation[10] = c;
    MultiplyMatrix4x4(mat, rotation, mat);
}

void RotateMatrix4x4Z(float* mat, float angle) {
    float rotation[16];
    angle *= 3.14159265f;
    angle /= 180.0f;
    SetMatrix4x4Identity(rotation);
    float c = (float)cos(angle);
    float s = (float)sin(angle);
    rotation[0] = c;
    rotation[1] = s;
    rotation[4] = -s;
    rotation[5] = c;
    MultiplyMatrix4x4(mat, rotation, mat);
}
}

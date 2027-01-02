extern "C" {
extern void* memset(void*, int, unsigned int);
extern double cos(double);
extern double sin(double);
#pragma intrinsic(memset, cos, sin)

extern void MultiplyMatrix4x4(float* a, float* b, float* out);
extern void DecomposeMatrixToEuler(float* mat, float* out, const char* order);

void ConvertSmdVecToShine(float* vec) {
    float x = vec[0];
    float y = vec[1];
    vec[0] = -vec[2];
    vec[1] = -x;
    vec[2] = y;
}

void ConvertSmdVecAltToShine(float* vec) {
    double y = vec[1];
    vec[1] = (float)y;
    vec[0] = -vec[0];
    vec[2] = -vec[2];
}

void NormalizeSmdBoneBounds(float* minBounds, float* maxBounds) {
    for (int i = 0; i < 3; i++) {
        if (minBounds[i] > maxBounds[i]) {
            float tmp = minBounds[i];
            minBounds[i] = maxBounds[i];
            maxBounds[i] = tmp;
        }
    }
}

struct MatrixDecomposition {
    float translation[3];
    float scale[3];
    float euler[3];
    float quaternion[4];
    float matrix[9];
};

int DecomposeMatrixTransform(float* mat, float* outTranslation, float* outScale, float* outQuat, float* outEuler) {
    MatrixDecomposition decomp;
    if (mat != 0) {
        DecomposeMatrixToEuler(mat, (float*)&decomp, "xyz");
        if (outTranslation != 0) {
            outTranslation[0] = decomp.translation[0];
            outTranslation[1] = decomp.translation[1];
            outTranslation[2] = decomp.translation[2];
        }
        if (outScale != 0) {
            outScale[0] = decomp.scale[0];
            outScale[1] = decomp.scale[1];
            outScale[2] = decomp.scale[2];
        }
        if (outQuat != 0) {
            outQuat[0] = decomp.quaternion[0];
            outQuat[1] = decomp.quaternion[1];
            outQuat[2] = decomp.quaternion[2];
            outQuat[3] = decomp.quaternion[3];
        }
        if (outEuler != 0) {
            outEuler[0] = decomp.euler[0];
            outEuler[1] = decomp.euler[1];
            outEuler[2] = decomp.euler[2];
        }
        return 1;
    }
    return 0;
}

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

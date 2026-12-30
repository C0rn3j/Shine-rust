extern "C" {
double __cdecl sqrt(double);
double __cdecl fabs(double);
double __cdecl sin(double);
double __cdecl cos(double);
double __cdecl atan2(double, double);
double __cdecl acos(double);
void* __cdecl memcpy(void*, const void*, unsigned int);
void* __cdecl memset(void*, int, unsigned int);
}

typedef float Vector3[3];
typedef Vector3 Matrix3[3];

extern Vector3 g_byteNormals[162];
extern Vector3 g_vectorOrigin;

// The reverse conversion uses single-precision pi in the denominator.
#define PI 3.14159265358979323846
#define DEGREES_PER_RADIAN (180.0 * (1.0 / 3.14159265358979323846f))

static inline void CopyVector(const float* in, float* out) {
    out[0] = in[0];
    out[1] = in[1];
    out[2] = in[2];
}

static inline float Dot(const float* a, const float* b) {
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

static inline void Cross(const float* a, const float* b, float* out) {
    out[0] = a[1] * b[2] - a[2] * b[1];
    out[1] = a[2] * b[0] - a[0] * b[2];
    out[2] = a[0] * b[1] - a[1] * b[0];
}

static inline void Normalize(float* v) {
    float length = sqrt(Dot(v, v));
    if (length) {
        float scale = 1.0f / length;
        v[0] *= scale;
        v[1] *= scale;
        v[2] *= scale;
    }
}

void VectorConstructPerpendicular(float* out, const float* normal);
void MatrixMultiply3x3(const Matrix3 a, const Matrix3 b, Matrix3 out);

void LookupByteNormalVector(int index, float* out) {
    if (index < 0 || index >= 162) {
        CopyVector(g_vectorOrigin, out);
        return;
    }
    out[0] = g_byteNormals[index][0];
    out[1] = g_byteNormals[index][1];
    out[2] = g_byteNormals[index][2];
}

void RotatePointAroundAxisDegrees(float* out, const float* axis, const float* point, float degrees) {
    Matrix3 basis, inverse, rotation, temp, transform;
    Vector3 forward, right, up;
    forward[0] = axis[0];
    forward[1] = axis[1];
    forward[2] = axis[2];
    VectorConstructPerpendicular(right, axis);
    up[0] = right[1] * forward[2] - right[2] * forward[1];
    up[1] = right[2] * forward[0] - right[0] * forward[2];
    up[2] = right[0] * forward[1] - right[1] * forward[0];

    // The local Z axis is the supplied rotation axis. Transpose the
    // orthonormal basis to convert points into this frame.
    basis[0][0] = right[0];
    basis[1][0] = right[1];
    basis[2][0] = right[2];
    basis[0][1] = up[0];
    basis[1][1] = up[1];
    basis[2][1] = up[2];
    basis[0][2] = forward[0];
    basis[1][2] = forward[1];
    basis[2][2] = forward[2];
    memcpy(inverse, basis, sizeof(basis));
    inverse[0][1] = basis[1][0];
    inverse[0][2] = basis[2][0];
    inverse[1][0] = basis[0][1];
    inverse[1][2] = basis[2][1];
    inverse[2][0] = basis[0][2];
    inverse[2][1] = basis[1][2];

    memset(rotation, 0, sizeof(rotation));
    rotation[2][2] = 1.0f;
    rotation[0][0] = cos((degrees * PI) / 180.0);
    rotation[0][1] = sin((degrees * PI) / 180.0);
    rotation[1][0] = -sin((degrees * PI) / 180.0);
    rotation[1][1] = cos((degrees * PI) / 180.0);
    MatrixMultiply3x3(basis, rotation, temp);
    MatrixMultiply3x3(temp, inverse, transform);
    for (int i = 0; i < 3; ++i)
        out[i] = transform[i][0] * point[0] + transform[i][1] * point[1] + transform[i][2] * point[2];
}

void BuildPerpendicularAxisWithRoll(Matrix3 axis, float roll) {
    VectorConstructPerpendicular(axis[1], axis[0]);
    if (roll) {
        Vector3 original;
        original[0] = axis[1][0];
        original[1] = axis[1][1];
        original[2] = axis[1][2];
        RotatePointAroundAxisDegrees(axis[1], axis[0], original, roll);
    }
    Cross(axis[0], axis[1], axis[2]);
}

void AnglesToForwardRightUpVectors(const float* angles, float* forward, float* right, float* up) {
    double angle = angles[1] * (PI / 180.0);
    double sy = sin(angle), cy = cos(angle);
    angle = angles[0] * (PI / 180.0);
    double sp = sin(angle), cp = cos(angle);
    angle = angles[2] * (PI / 180.0);
    double sr = sin(angle), cr = cos(angle);
    if (forward) {
        forward[0] = cp * cy;
        forward[1] = cp * sy;
        forward[2] = -sp;
    }
    if (right) {
        right[0] = cr * sy - sr * sp * cy;
        right[1] = -1 * (sr * sp * sy + cr * cy);
        right[2] = -1 * (sr * cp);
    }
    if (up) {
        up[0] = cr * sp * cy + sr * sy;
        up[1] = cr * sp * sy - sr * cy;
        up[2] = cr * cp;
    }
}

void BuildPerpendicularVectorPair(const float* normal, float* right, float* up) {
    right[1] = -normal[0];
    right[2] = normal[1];
    right[0] = normal[2];
    float scale = -Dot(right, normal);
    right[0] += scale * normal[0];
    right[1] += scale * normal[1];
    right[2] += scale * normal[2];
    Normalize(right);
    Cross(right, normal, up);
}

void VectorToPitchYawAngles(const float* dir, float* angles) {
    double yaw, pitch;
    if (dir[1] == 0 && dir[0] == 0) {
        yaw = 0;
        if (dir[2] > 0)
            pitch = 90;
        else
            pitch = 270;
    } else {
        yaw = atan2(dir[1], dir[0]) * DEGREES_PER_RADIAN;
        if (yaw < 0)
            yaw += 360;
        double forward = sqrt(dir[0] * dir[0] + dir[1] * dir[1]);
        pitch = atan2(dir[2], forward) * DEGREES_PER_RADIAN;
        if (pitch < 0)
            pitch += 360;
    }
    angles[0] = -pitch;
    angles[1] = yaw;
    angles[2] = 0;
}

void ComputeAxisAngleBetweenVectors(const float* a, const float* b, float* result) {
    Vector3 angles, forward, right, up;
    VectorToPitchYawAngles(a, angles);
    AnglesToForwardRightUpVectors(angles, forward, right, up);
    Cross(up, b, forward);
    Normalize(forward);
    angles[2] = acos(Dot(up, b)) * (forward[0] * a[0] + forward[1] * a[1] + forward[2] * a[2])
              * DEGREES_PER_RADIAN;
    CopyVector(angles, result);
}

void VectorSubtractScaledProjection(float* out, const float* point, const float* normal) {
    // The original applies the reciprocal squared length to both factors.
    float inverse = 1.0f / Dot(normal, normal);
    float distance = Dot(normal, point) * inverse;
    Vector3 scaled;
    scaled[0] = normal[0] * inverse;
    scaled[1] = normal[1] * inverse;
    scaled[2] = normal[2] * inverse;
    out[0] = point[0] - distance * scaled[0];
    out[1] = point[1] - distance * scaled[1];
    out[2] = point[2] - distance * scaled[2];
}

void VectorConstructPerpendicular(float* out, const float* normal) {
    int axis = 0;
    float smallest = 1.0f;
    for (int i = 0; i < 3; ++i) {
        if (fabs(normal[i]) < smallest) {
            smallest = fabs(normal[i]);
            axis = i;
        }
    }
    Vector3 unit;
    unit[0] = unit[1] = unit[2] = 0;
    unit[axis] = 1;
    VectorSubtractScaledProjection(out, unit, normal);
    Normalize(out);
}

void MatrixMultiply3x3(const Matrix3 a, const Matrix3 b, Matrix3 out) {
    out[0][0] = a[0][0] * b[0][0] + a[0][1] * b[1][0] + a[0][2] * b[2][0];
    out[0][1] = a[0][0] * b[0][1] + a[0][1] * b[1][1] + a[0][2] * b[2][1];
    out[0][2] = a[0][0] * b[0][2] + a[0][1] * b[1][2] + a[0][2] * b[2][2];
    out[1][0] = a[1][0] * b[0][0] + a[1][1] * b[1][0] + a[1][2] * b[2][0];
    out[1][1] = a[1][0] * b[0][1] + a[1][1] * b[1][1] + a[1][2] * b[2][1];
    out[1][2] = a[1][0] * b[0][2] + a[1][1] * b[1][2] + a[1][2] * b[2][2];
    out[2][0] = a[2][0] * b[0][0] + a[2][1] * b[1][0] + a[2][2] * b[2][0];
    out[2][1] = a[2][0] * b[0][1] + a[2][1] * b[1][1] + a[2][2] * b[2][1];
    out[2][2] = a[2][0] * b[0][2] + a[2][1] * b[1][2] + a[2][2] * b[2][2];
}

float InterpolateWrappedAngle(float from, float to, float fraction) {
    if (to - from > 180)
        to -= 360;
    if (to - from < -180)
        to += 360;
    return from + fraction * (to - from);
}

float UnpackAngle16BitToDegrees(float angle) {
    // Quantize the input in degrees to an unsigned 16-bit turn first.
    return (unsigned short)(int)(angle * (65536.0 / 360.0)) * (360.0 / 65536.0);
}

float WrapAngle360(float angle) {
    // Exactly +/-360 survives. Larger positive multiples reduce to zero.
    if (angle > 360) {
        do {
            angle -= 360;
        } while (angle >= 360);
    } else {
        while (angle < -360)
            angle += 360;
    }
    return angle;
}

void NormalizeThreeAngles(float* angles) {
    for (int i = 0; i < 3; ++i)
        angles[i] = WrapAngle360(angles[i]);
}

struct ShineCollisionPlane {
    Vector3 normal;
    float distance;
    unsigned char axisType, signBits, directionIndex;
};

int ClassifyBoxAgainstPlane(const float* mins, const float* maxs, const ShineCollisionPlane* plane) {
    if (plane->axisType < 3) {
        if (plane->distance <= mins[plane->axisType])
            return 1;
        return plane->distance >= maxs[plane->axisType] ? 2 : 3;
    }
    float farDist, nearDist;
    const float* n = plane->normal;
    switch (plane->signBits) {
    case 0:
        farDist = n[0] * maxs[0] + n[1] * maxs[1] + n[2] * maxs[2];
        nearDist = n[0] * mins[0] + n[1] * mins[1] + n[2] * mins[2];
        break;
    case 1:
        farDist = n[0] * mins[0] + n[1] * maxs[1] + n[2] * maxs[2];
        nearDist = n[0] * maxs[0] + n[1] * mins[1] + n[2] * mins[2];
        break;
    case 2:
        farDist = n[0] * maxs[0] + n[1] * mins[1] + n[2] * maxs[2];
        nearDist = n[0] * mins[0] + n[1] * maxs[1] + n[2] * mins[2];
        break;
    case 3:
        farDist = n[0] * mins[0] + n[1] * mins[1] + n[2] * maxs[2];
        nearDist = n[0] * maxs[0] + n[1] * maxs[1] + n[2] * mins[2];
        break;
    case 4:
        // Keep the Y and Z products grouped as in the original x87 sum.
        farDist = n[0] * maxs[0] + (n[1] * maxs[1] + n[2] * mins[2]);
        nearDist = n[0] * mins[0] + n[1] * mins[1] + n[2] * maxs[2];
        break;
    case 5:
        farDist = n[0] * mins[0] + n[1] * maxs[1] + n[2] * mins[2];
        nearDist = n[0] * maxs[0] + n[1] * mins[1] + n[2] * maxs[2];
        break;
    case 6:
        farDist = n[0] * maxs[0] + n[1] * mins[1] + n[2] * mins[2];
        nearDist = n[0] * mins[0] + n[1] * maxs[1] + n[2] * maxs[2];
        break;
    case 7:
        farDist = n[0] * mins[0] + n[1] * mins[1] + n[2] * mins[2];
        nearDist = n[0] * maxs[0] + n[1] * maxs[1] + n[2] * maxs[2];
        break;
    default:
        farDist = nearDist = 0;
    }
    int sides = 0;
    if (farDist >= plane->distance)
        sides = 1;
    if (nearDist < plane->distance)
        sides |= 2;
    return sides;
}

void PlaneComputeNormalSignBits(ShineCollisionPlane* plane) {
    int bits = 0;
    for (int i = 0; i < 3; ++i)
        if (plane->normal[i] < 0)
            bits |= 1 << i;
    plane->signBits = bits;
}

int CheckBspPlaneSphereHalfspace(const float* center, float radius, const ShineCollisionPlane* plane) {
    if (plane->axisType < 3) {
        if (plane->distance - center[plane->axisType] <= radius)
            return 1;
        return 2;
    } else {
        if (plane->distance - Dot(plane->normal, center) <= radius)
            return 1;
        return 2;
    }
}

// The byte index selects a unit normal in this fixed order.
Vector3 g_byteNormals[162] = {
    { -0.525731f,  0.000000f,  0.850651f },
    { -0.442863f,  0.238856f,  0.864188f },
    { -0.295242f,  0.000000f,  0.955423f },
    { -0.309017f,  0.500000f,  0.809017f },
    { -0.162460f,  0.262866f,  0.951056f },
    {  0.000000f,  0.000000f,  1.000000f },
    {  0.000000f,  0.850651f,  0.525731f },
    { -0.147621f,  0.716567f,  0.681718f },
    {  0.147621f,  0.716567f,  0.681718f },
    {  0.000000f,  0.525731f,  0.850651f },
    {  0.309017f,  0.500000f,  0.809017f },
    {  0.525731f,  0.000000f,  0.850651f },
    {  0.295242f,  0.000000f,  0.955423f },
    {  0.442863f,  0.238856f,  0.864188f },
    {  0.162460f,  0.262866f,  0.951056f },
    { -0.681718f,  0.147621f,  0.716567f },
    { -0.809017f,  0.309017f,  0.500000f },
    { -0.587785f,  0.425325f,  0.688191f },
    { -0.850651f,  0.525731f,  0.000000f },
    { -0.864188f,  0.442863f,  0.238856f },
    { -0.716567f,  0.681718f,  0.147621f },
    { -0.688191f,  0.587785f,  0.425325f },
    { -0.500000f,  0.809017f,  0.309017f },
    { -0.238856f,  0.864188f,  0.442863f },
    { -0.425325f,  0.688191f,  0.587785f },
    { -0.716567f,  0.681718f, -0.147621f },
    { -0.500000f,  0.809017f, -0.309017f },
    { -0.525731f,  0.850651f,  0.000000f },
    {  0.000000f,  0.850651f, -0.525731f },
    { -0.238856f,  0.864188f, -0.442863f },
    {  0.000000f,  0.955423f, -0.295242f },
    { -0.262866f,  0.951056f, -0.162460f },
    {  0.000000f,  1.000000f,  0.000000f },
    {  0.000000f,  0.955423f,  0.295242f },
    { -0.262866f,  0.951056f,  0.162460f },
    {  0.238856f,  0.864188f,  0.442863f },
    {  0.262866f,  0.951056f,  0.162460f },
    {  0.500000f,  0.809017f,  0.309017f },
    {  0.238856f,  0.864188f, -0.442863f },
    {  0.262866f,  0.951056f, -0.162460f },
    {  0.500000f,  0.809017f, -0.309017f },
    {  0.850651f,  0.525731f,  0.000000f },
    {  0.716567f,  0.681718f,  0.147621f },
    {  0.716567f,  0.681718f, -0.147621f },
    {  0.525731f,  0.850651f,  0.000000f },
    {  0.425325f,  0.688191f,  0.587785f },
    {  0.864188f,  0.442863f,  0.238856f },
    {  0.688191f,  0.587785f,  0.425325f },
    {  0.809017f,  0.309017f,  0.500000f },
    {  0.681718f,  0.147621f,  0.716567f },
    {  0.587785f,  0.425325f,  0.688191f },
    {  0.955423f,  0.295242f,  0.000000f },
    {  1.000000f,  0.000000f,  0.000000f },
    {  0.951056f,  0.162460f,  0.262866f },
    {  0.850651f, -0.525731f,  0.000000f },
    {  0.955423f, -0.295242f,  0.000000f },
    {  0.864188f, -0.442863f,  0.238856f },
    {  0.951056f, -0.162460f,  0.262866f },
    {  0.809017f, -0.309017f,  0.500000f },
    {  0.681718f, -0.147621f,  0.716567f },
    {  0.850651f,  0.000000f,  0.525731f },
    {  0.864188f,  0.442863f, -0.238856f },
    {  0.809017f,  0.309017f, -0.500000f },
    {  0.951056f,  0.162460f, -0.262866f },
    {  0.525731f,  0.000000f, -0.850651f },
    {  0.681718f,  0.147621f, -0.716567f },
    {  0.681718f, -0.147621f, -0.716567f },
    {  0.850651f,  0.000000f, -0.525731f },
    {  0.809017f, -0.309017f, -0.500000f },
    {  0.864188f, -0.442863f, -0.238856f },
    {  0.951056f, -0.162460f, -0.262866f },
    {  0.147621f,  0.716567f, -0.681718f },
    {  0.309017f,  0.500000f, -0.809017f },
    {  0.425325f,  0.688191f, -0.587785f },
    {  0.442863f,  0.238856f, -0.864188f },
    {  0.587785f,  0.425325f, -0.688191f },
    {  0.688191f,  0.587785f, -0.425325f },
    { -0.147621f,  0.716567f, -0.681718f },
    { -0.309017f,  0.500000f, -0.809017f },
    {  0.000000f,  0.525731f, -0.850651f },
    { -0.525731f,  0.000000f, -0.850651f },
    { -0.442863f,  0.238856f, -0.864188f },
    { -0.295242f,  0.000000f, -0.955423f },
    { -0.162460f,  0.262866f, -0.951056f },
    {  0.000000f,  0.000000f, -1.000000f },
    {  0.295242f,  0.000000f, -0.955423f },
    {  0.162460f,  0.262866f, -0.951056f },
    { -0.442863f, -0.238856f, -0.864188f },
    { -0.309017f, -0.500000f, -0.809017f },
    { -0.162460f, -0.262866f, -0.951056f },
    {  0.000000f, -0.850651f, -0.525731f },
    { -0.147621f, -0.716567f, -0.681718f },
    {  0.147621f, -0.716567f, -0.681718f },
    {  0.000000f, -0.525731f, -0.850651f },
    {  0.309017f, -0.500000f, -0.809017f },
    {  0.442863f, -0.238856f, -0.864188f },
    {  0.162460f, -0.262866f, -0.951056f },
    {  0.238856f, -0.864188f, -0.442863f },
    {  0.500000f, -0.809017f, -0.309017f },
    {  0.425325f, -0.688191f, -0.587785f },
    {  0.716567f, -0.681718f, -0.147621f },
    {  0.688191f, -0.587785f, -0.425325f },
    {  0.587785f, -0.425325f, -0.688191f },
    {  0.000000f, -0.955423f, -0.295242f },
    {  0.000000f, -1.000000f,  0.000000f },
    {  0.262866f, -0.951056f, -0.162460f },
    {  0.000000f, -0.850651f,  0.525731f },
    {  0.000000f, -0.955423f,  0.295242f },
    {  0.238856f, -0.864188f,  0.442863f },
    {  0.262866f, -0.951056f,  0.162460f },
    {  0.500000f, -0.809017f,  0.309017f },
    {  0.716567f, -0.681718f,  0.147621f },
    {  0.525731f, -0.850651f,  0.000000f },
    { -0.238856f, -0.864188f, -0.442863f },
    { -0.500000f, -0.809017f, -0.309017f },
    { -0.262866f, -0.951056f, -0.162460f },
    { -0.850651f, -0.525731f,  0.000000f },
    { -0.716567f, -0.681718f, -0.147621f },
    { -0.716567f, -0.681718f,  0.147621f },
    { -0.525731f, -0.850651f,  0.000000f },
    { -0.500000f, -0.809017f,  0.309017f },
    { -0.238856f, -0.864188f,  0.442863f },
    { -0.262866f, -0.951056f,  0.162460f },
    { -0.864188f, -0.442863f,  0.238856f },
    { -0.809017f, -0.309017f,  0.500000f },
    { -0.688191f, -0.587785f,  0.425325f },
    { -0.681718f, -0.147621f,  0.716567f },
    { -0.442863f, -0.238856f,  0.864188f },
    { -0.587785f, -0.425325f,  0.688191f },
    { -0.309017f, -0.500000f,  0.809017f },
    { -0.147621f, -0.716567f,  0.681718f },
    { -0.425325f, -0.688191f,  0.587785f },
    { -0.162460f, -0.262866f,  0.951056f },
    {  0.442863f, -0.238856f,  0.864188f },
    {  0.162460f, -0.262866f,  0.951056f },
    {  0.309017f, -0.500000f,  0.809017f },
    {  0.147621f, -0.716567f,  0.681718f },
    {  0.000000f, -0.525731f,  0.850651f },
    {  0.425325f, -0.688191f,  0.587785f },
    {  0.587785f, -0.425325f,  0.688191f },
    {  0.688191f, -0.587785f,  0.425325f },
    { -0.955423f,  0.295242f,  0.000000f },
    { -0.951056f,  0.162460f,  0.262866f },
    { -1.000000f,  0.000000f,  0.000000f },
    { -0.850651f,  0.000000f,  0.525731f },
    { -0.955423f, -0.295242f,  0.000000f },
    { -0.951056f, -0.162460f,  0.262866f },
    { -0.864188f,  0.442863f, -0.238856f },
    { -0.951056f,  0.162460f, -0.262866f },
    { -0.809017f,  0.309017f, -0.500000f },
    { -0.864188f, -0.442863f, -0.238856f },
    { -0.951056f, -0.162460f, -0.262866f },
    { -0.809017f, -0.309017f, -0.500000f },
    { -0.681718f,  0.147621f, -0.716567f },
    { -0.681718f, -0.147621f, -0.716567f },
    { -0.850651f,  0.000000f, -0.525731f },
    { -0.688191f,  0.587785f, -0.425325f },
    { -0.587785f,  0.425325f, -0.688191f },
    { -0.425325f,  0.688191f, -0.587785f },
    { -0.425325f, -0.688191f, -0.587785f },
    { -0.587785f, -0.425325f, -0.688191f },
    { -0.688191f, -0.587785f, -0.425325f },
};

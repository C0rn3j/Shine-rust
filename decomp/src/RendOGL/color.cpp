#include "ogl_color.h"

extern "C" float ClampFloatToRange(float value, float lo, float hi) {
    return ClampColorChannel(value, lo, hi);
}

OGLColorRGBA OGLColorRGBA::operator+(const OGLColorRGBA& rhs) const {
    return OGLColorRGBA(r + rhs.r, g + rhs.g, b + rhs.b, a + rhs.a);
}

OGLColorRGBA OGLColorRGBA::operator-(const OGLColorRGBA& rhs) const {
    return OGLColorRGBA(r - rhs.r, g - rhs.g, b - rhs.b, a - rhs.a);
}

OGLColorRGBA OGLColorRGBA::operator/(float divisor) const {
    divisor = 1.0f / divisor;
    return OGLColorRGBA(r * divisor, g * divisor, b * divisor, a * divisor);
}

OGLColorRGBA OGLColorRGBA::operator+=(const OGLColorRGBA& rhs) {
    r += rhs.r;
    g += rhs.g;
    b += rhs.b;
    a += rhs.a;
    return *this;
}

void OGLColorRGBA::Clamp(float lo, float hi) {
    r = ClampColorChannel(r, lo, hi);
    g = ClampColorChannel(g, lo, hi);
    b = ClampColorChannel(b, lo, hi);
    a = ClampColorChannel(a, lo, hi);
}

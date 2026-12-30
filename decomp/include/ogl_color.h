#ifndef SHINE_DECOMP_OGL_COLOR_H
#define SHINE_DECOMP_OGL_COLOR_H

inline float ClampColorChannel(float value, float lo, float hi) {
    return value < lo ? lo : (value < hi ? value : hi);
}

struct OGLColorRGBA {
    float r, g, b, a;

    OGLColorRGBA() {}
    OGLColorRGBA(float red, float green, float blue, float alpha = 1.0f)
        : r(red), g(green), b(blue), a(alpha) {}

    OGLColorRGBA operator+(const OGLColorRGBA& rhs) const;
    OGLColorRGBA operator-(const OGLColorRGBA& rhs) const;
    OGLColorRGBA operator/(float divisor) const;
    // Both assignment operators return a copy via a hidden output parameter.
    OGLColorRGBA operator=(const OGLColorRGBA& rhs) {
        r = rhs.r;
        g = rhs.g;
        b = rhs.b;
        a = rhs.a;
        return *this;
    }
    OGLColorRGBA operator+=(const OGLColorRGBA& rhs);
    void Clamp(float lo, float hi);
};

struct OGLNamedColor {
    char* name;
    OGLColorRGBA color;

    OGLNamedColor(char* label, const OGLColorRGBA& value) {
        name = label;
        color = value;
    }
};

typedef char CheckColorSize[sizeof(OGLColorRGBA) == 16 ? 1 : -1];
typedef char CheckNamedColorSize[sizeof(OGLNamedColor) == 20 ? 1 : -1];

#endif

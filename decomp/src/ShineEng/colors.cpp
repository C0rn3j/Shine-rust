// VC6 accepts a temporary bound to the mutable color reference. Making
// the reference const changes the inlining boundary in the initializer.
struct ShineColor {
    float r, g, b, a;

    ShineColor() {}
    ShineColor(float r_, float g_, float b_, float a_) : r(r_), g(g_), b(b_), a(a_) {}
    ShineColor operator=(ShineColor& other) {
        r = other.r;
        g = other.g;
        b = other.b;
        a = other.a;
        return *this;
    }
};

struct ShineNamedColor {
    char* name;
    ShineColor color;

    ShineNamedColor(char* label, ShineColor& rgba) {
        name = label;
        color = rgba;
    }
};

// 0x104c4460: 74 named entries and a null-name sentinel.
ShineNamedColor g_namedColors[] = {
    ShineNamedColor("Aquamarine", ShineColor(0.439216f, 0.858824f, 0.576471f, 1.0f)),
    ShineNamedColor("Black", ShineColor(0.0f, 0.0f, 0.0f, 1.0f)),
    ShineNamedColor("Blue", ShineColor(0.0f, 0.0f, 1.0f, 1.0f)),
    ShineNamedColor("BlueViolet", ShineColor(0.623529f, 0.372549f, 0.623529f, 1.0f)),
    ShineNamedColor("Brown", ShineColor(0.647059f, 0.164706f, 0.164706f, 1.0f)),
    ShineNamedColor("CadetBlue", ShineColor(0.372549f, 0.623529f, 0.623529f, 1.0f)),
    ShineNamedColor("Coral", ShineColor(1.0f, 0.498039f, 0.0f, 1.0f)),
    ShineNamedColor("CornflowerBlue", ShineColor(0.258824f, 0.258824f, 0.435294f, 1.0f)),
    ShineNamedColor("Cyan", ShineColor(0.0f, 1.0f, 1.0f, 1.0f)),
    ShineNamedColor("DarkGreen", ShineColor(0.184314f, 0.309804f, 0.184314f, 1.0f)),
    ShineNamedColor("DarkOliveGreen", ShineColor(0.309804f, 0.309804f, 0.184314f, 1.0f)),
    ShineNamedColor("DarkOrchild", ShineColor(0.6f, 0.196078f, 0.8f, 1.0f)),
    ShineNamedColor("DarkSlateBlue", ShineColor(0.419608f, 0.137255f, 0.556863f, 1.0f)),
    ShineNamedColor("DarkSlateGray", ShineColor(0.184314f, 0.309804f, 0.309804f, 1.0f)),
    ShineNamedColor("DarkSlateGrey", ShineColor(0.184314f, 0.309804f, 0.309804f, 1.0f)),
    ShineNamedColor("DarkTurquoise", ShineColor(0.439216f, 0.576471f, 0.858824f, 1.0f)),
    ShineNamedColor("DarkWood", ShineColor(0.05f, 0.01f, 0.005f, 1.0f)),
    ShineNamedColor("DimGray", ShineColor(0.329412f, 0.329412f, 0.329412f, 1.0f)),
    ShineNamedColor("DimGrey", ShineColor(0.329412f, 0.329412f, 0.329412f, 1.0f)),
    ShineNamedColor("FireBrick", ShineColor(0.9f, 0.4f, 0.3f, 1.0f)),
    ShineNamedColor("ForestGreen", ShineColor(0.137255f, 0.556863f, 0.137255f, 1.0f)),
    ShineNamedColor("Gold", ShineColor(0.8f, 0.498039f, 0.196078f, 1.0f)),
    ShineNamedColor("Goldenrod", ShineColor(0.858824f, 0.858824f, 0.439216f, 1.0f)),
    ShineNamedColor("Gray", ShineColor(0.752941f, 0.752941f, 0.752941f, 1.0f)),
    ShineNamedColor("Green", ShineColor(0.0f, 1.0f, 0.0f, 1.0f)),
    ShineNamedColor("GreenYellow", ShineColor(0.576471f, 0.858824f, 0.439216f, 1.0f)),
    ShineNamedColor("Grey", ShineColor(0.752941f, 0.752941f, 0.752941f, 1.0f)),
    ShineNamedColor("IndianRed", ShineColor(0.309804f, 0.184314f, 0.184314f, 1.0f)),
    ShineNamedColor("Khaki", ShineColor(0.623529f, 0.623529f, 0.372549f, 1.0f)),
    ShineNamedColor("LightBlue", ShineColor(0.74902f, 0.847059f, 0.847059f, 1.0f)),
    ShineNamedColor("LightGray", ShineColor(0.658824f, 0.658824f, 0.658824f, 1.0f)),
    ShineNamedColor("LightGrey", ShineColor(0.658824f, 0.658824f, 0.658824f, 1.0f)),
    ShineNamedColor("LightSteelBlue", ShineColor(0.560784f, 0.560784f, 0.737255f, 1.0f)),
    ShineNamedColor("LightWood", ShineColor(0.6f, 0.24f, 0.1f, 1.0f)),
    ShineNamedColor("LimeGreen", ShineColor(0.196078f, 0.8f, 0.196078f, 1.0f)),
    ShineNamedColor("Magenta", ShineColor(1.0f, 0.0f, 1.0f, 1.0f)),
    ShineNamedColor("Maroon", ShineColor(0.556863f, 0.137255f, 0.419608f, 1.0f)),
    ShineNamedColor("MedianWood", ShineColor(0.3f, 0.12f, 0.03f, 1.0f)),
    ShineNamedColor("MediumAquamarine", ShineColor(0.196078f, 0.8f, 0.6f, 1.0f)),
    ShineNamedColor("MediumBlue", ShineColor(0.196078f, 0.196078f, 0.8f, 1.0f)),
    ShineNamedColor("MediumForestGreen", ShineColor(0.419608f, 0.556863f, 0.137255f, 1.0f)),
    ShineNamedColor("MediumGoldenrod", ShineColor(0.917647f, 0.917647f, 0.678431f, 1.0f)),
    ShineNamedColor("MediumOrchid", ShineColor(0.576471f, 0.439216f, 0.858824f, 1.0f)),
    ShineNamedColor("MediumSeaGreen", ShineColor(0.258824f, 0.435294f, 0.258824f, 1.0f)),
    ShineNamedColor("MediumSlateBlue", ShineColor(0.498039f, 0.0f, 1.0f, 1.0f)),
    ShineNamedColor("MediumSpringGreen", ShineColor(0.498039f, 1.0f, 0.0f, 1.0f)),
    ShineNamedColor("MediumTurquoise", ShineColor(0.439216f, 0.858824f, 0.858824f, 1.0f)),
    ShineNamedColor("MediumVioletRed", ShineColor(0.858824f, 0.439216f, 0.576471f, 1.0f)),
    ShineNamedColor("MidnightBlue", ShineColor(0.184314f, 0.184314f, 0.309804f, 1.0f)),
    ShineNamedColor("Navy", ShineColor(0.137255f, 0.137255f, 0.556863f, 1.0f)),
    ShineNamedColor("NavyBlue", ShineColor(0.137255f, 0.137255f, 0.556863f, 1.0f)),
    ShineNamedColor("Orange", ShineColor(0.8f, 0.196078f, 0.196078f, 1.0f)),
    ShineNamedColor("OrangeRed", ShineColor(0.0f, 0.0f, 0.498039f, 1.0f)),
    ShineNamedColor("Orchid", ShineColor(0.858824f, 0.439216f, 0.858824f, 1.0f)),
    ShineNamedColor("PaleGreen", ShineColor(0.560784f, 0.737255f, 0.560784f, 1.0f)),
    ShineNamedColor("Pink", ShineColor(0.737255f, 0.560784f, 0.560784f, 1.0f)),
    ShineNamedColor("Plum", ShineColor(0.917647f, 0.678431f, 0.917647f, 1.0f)),
    ShineNamedColor("Red", ShineColor(1.0f, 0.0f, 0.0f, 1.0f)),
    ShineNamedColor("Salmon", ShineColor(0.435294f, 0.258824f, 0.258824f, 1.0f)),
    ShineNamedColor("SeaGreen", ShineColor(0.137255f, 0.556863f, 0.419608f, 1.0f)),
    ShineNamedColor("Sienna", ShineColor(0.556863f, 0.419608f, 0.137255f, 1.0f)),
    ShineNamedColor("SkyBlue", ShineColor(0.196078f, 0.6f, 0.8f, 1.0f)),
    ShineNamedColor("SlateBlue", ShineColor(0.0f, 0.498039f, 1.0f, 1.0f)),
    ShineNamedColor("SpringGreen", ShineColor(0.0f, 1.0f, 0.498039f, 1.0f)),
    ShineNamedColor("SteelBlue", ShineColor(0.137255f, 0.419608f, 0.556863f, 1.0f)),
    ShineNamedColor("Tan", ShineColor(0.858824f, 0.576471f, 0.439216f, 1.0f)),
    ShineNamedColor("Thistle", ShineColor(0.847059f, 0.74902f, 0.847059f, 1.0f)),
    ShineNamedColor("Turquoise", ShineColor(0.678431f, 0.917647f, 0.917647f, 1.0f)),
    ShineNamedColor("Violet", ShineColor(0.309804f, 0.184314f, 0.309804f, 1.0f)),
    ShineNamedColor("VioletRed", ShineColor(0.8f, 0.196078f, 0.6f, 1.0f)),
    ShineNamedColor("Wheat", ShineColor(0.847059f, 0.847059f, 0.74902f, 1.0f)),
    ShineNamedColor("White", ShineColor(0.988235f, 0.988235f, 0.988235f, 1.0f)),
    ShineNamedColor("Yellow", ShineColor(1.0f, 1.0f, 0.0f, 1.0f)),
    ShineNamedColor("YellowGreen", ShineColor(0.6f, 0.8f, 0.196078f, 1.0f)),
    ShineNamedColor(0, ShineColor(1.0f, 1.0f, 1.0f, 1.0f)),
};

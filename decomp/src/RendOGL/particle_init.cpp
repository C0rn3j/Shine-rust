// The CRT entry at 0x2002d490 is a single RET. The type of the original
// object cannot be inferred from its empty initializer.
struct OGLParticleInitializer {
    OGLParticleInitializer() {}
};

OGLParticleInitializer g_particleInitializer;

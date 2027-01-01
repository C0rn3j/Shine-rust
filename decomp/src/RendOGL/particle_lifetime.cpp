#include "ogl_particle.h"
#include "ogl_tagged_new.h"

// The allocation tag is internal; constructor failure uses ordinary delete.
inline void* OGLParticleSpray::operator new(uint size) {
    return ::operator new(size, "new CREParticleSpray");
}

OGLParticleSpray::~OGLParticleSpray() {
    if (pool) delete[] pool;
    if (secondary_pool) delete[] secondary_pool;
}

OGLParticleSpray::OGLParticleSpray(const OGLParticleSpray& source) {
    kind = 9;
    // Staging this copy leaves EAX available for the allocation size on VC6.
    int enabled = source.active;
    active = enabled;
    last_frame = 0;
    pool = free_head = new OGLParticle[source.data.capacity];
    for (int i = 0; i < source.data.capacity - 1; ++i)
        free_head[i].next = &free_head[i + 1];
    free_head[source.data.capacity - 1].next = 0;
    if (source.data.secondary_capacity) {
        secondary_pool = secondary_free_head = new OGLParticle[source.data.secondary_capacity];
        for (i = 0; i < source.data.secondary_capacity - 1; ++i)
            secondary_free_head[i].next = &secondary_free_head[i + 1];
        secondary_free_head[source.data.secondary_capacity - 1].next = 0;
    } else {
        secondary_pool = secondary_free_head = 0;
    }
    data = source.data;
    data.head = 0;
}

int OGLParticleSpray::InitializeParticleSprayPools() {
    data.secondary_capacity = data.capacity * data.secondary_multiplier;
    pool = free_head = new OGLParticle[data.capacity];
    for (int i = 0; i < data.capacity - 1; ++i)
        free_head[i].next = &free_head[i + 1];
    // The primary tail write is unconditional, even for zero capacity.
    free_head[data.capacity - 1].next = 0;
    if (data.secondary_capacity) {
        secondary_pool = secondary_free_head = new OGLParticle[data.secondary_capacity];
        for (i = 0; i < data.secondary_capacity - 1; ++i)
            secondary_free_head[i].next = &secondary_free_head[i + 1];
        secondary_free_head[data.secondary_capacity - 1].next = 0;
    } else {
        secondary_free_head = secondary_pool = 0;
    }
    return 1;
}

OGLClientEffect* OGLParticleSpray::CloneRenderElementBase() {
    return new OGLParticleSpray(*this);
}

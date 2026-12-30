// The template static produces a guarded initializer and an unguarded
// atexit registration. With a trivial destructor VC6 still registers a no-op.
struct OGLImageLifetime {
    OGLImageLifetime() {}
};

template <class T> struct OGLImageStatics {
    static T instance;
};

template <class T> T OGLImageStatics<T>::instance;
template struct OGLImageStatics<OGLImageLifetime>;

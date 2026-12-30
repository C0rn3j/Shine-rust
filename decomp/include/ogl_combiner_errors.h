#ifndef SHINE_DECOMP_OGL_COMBINER_ERRORS_H
#define SHINE_DECOMP_OGL_COMBINER_ERRORS_H

struct OGLCombinerErrorList {
    char** messages;
    int count;

    OGLCombinerErrorList();
    ~OGLCombinerErrorList();
    void Clear();
    void Append(const char* message);
    void AppendLine(const char* message, int line);
    char** Storage();
};

extern OGLCombinerErrorList g_combinerErrors;

#endif

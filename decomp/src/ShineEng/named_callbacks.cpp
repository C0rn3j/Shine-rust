#include "registry.h"

ShineNamedCallbackNode* g_namedCallbacks;

ShineNamedCallbackNode::ShineNamedCallbackNode(void* target, const char* label) {
    next = g_namedCallbacks;
    g_namedCallbacks = this;
    callback = target;
    name = label;
}

ShineNamedCallbackNode::~ShineNamedCallbackNode() {}

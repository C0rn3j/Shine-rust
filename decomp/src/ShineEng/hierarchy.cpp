#include "registry.h"

ShineIntrusiveLink g_classHierarchy;

ShineClassHierarchyNode::ShineClassHierarchyNode(const char* label, ShineClassHierarchyNode* base) {
    name = label;
    parent = base;
    if (!g_classHierarchy.next && !g_classHierarchy.prev)
        g_classHierarchy.Reset();
    if (!sibling.next && !sibling.prev)
        sibling.Reset();
    if (!children.next && !children.prev)
        children.Reset();
    if (parent != this) {
        if (!parent->children.next && !parent->children.prev)
            parent->children.Reset();
        sibling.InsertAfter(&parent->children);
    }
    registry.InsertAfter(&g_classHierarchy);
}

ShineClassHierarchyNode::~ShineClassHierarchyNode() {
    if (registry.next && registry.prev)
        registry.Unlink();
    if (sibling.next && sibling.prev)
        sibling.Unlink();
    if (children.next && children.prev)
        children.Unlink();
}

extern "C" {
__declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);
unsigned int __cdecl strlen(const char*);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
}
#pragma intrinsic(strlen, strcpy, strcat)

void ShineClassHierarchyNode::PrintTree(_iobuf* file, const char* prefix) {
    if (!file)
        return;
    char line[256];
    strcpy(line, prefix);
    int length = strlen(line);
    fprintf(file, "%s_%s\n", line, name);
    strcpy(line, prefix);
    if (length > 0 && line[length - 1] == '!')
        line[length - 1] = ' ';
    strcat(line, " |");
    length = strlen(line);
    ShineIntrusiveLink* head = &children;
    for (ShineIntrusiveLink* p = head->next; p != head; p = p->next) {
        ShineClassHierarchyNode* child = (ShineClassHierarchyNode*)((char*)p - 0x14);
        if (p->next == head && length > 0)
            line[length - 1] = '!';
        child->PrintTree(file, line);
    }
}

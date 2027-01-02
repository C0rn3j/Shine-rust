#ifndef SHINE_IDEAL_TRACE_H
#define SHINE_IDEAL_TRACE_H

// One rule's contribution to an operation score, in evaluation order.
struct IdealTraceEntry {
    char *rule, *parent;
    IdealTraceEntry* next;
    float input, output;
};
typedef char CheckRuleHistory[sizeof(IdealTraceEntry) == 20 ? 1 : -1];

#endif

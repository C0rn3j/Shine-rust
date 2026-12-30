#ifndef SHINE_ENGINE_POINTER_ARRAY_H
#define SHINE_ENGINE_POINTER_ARRAY_H

// Both pointer array unwind paths restore this single-slot vtable (10157810).
struct EngineObjectBase {
    virtual ~EngineObjectBase() {}
};

struct CPointerArray : EngineObjectBase {
    int count, capacity, quantum;
    void** items;

    CPointerArray(int initialCapacity, int growSize);
    virtual ~CPointerArray();
    void ClearElements();
    void Resize(int newCount);
    virtual void FreeElement(void*);
    int RemoveAt(int index);
};

typedef char CheckPointerArray[sizeof(CPointerArray) == 20 ? 1 : -1];

#endif

extern "C" {
extern void* AllocateCompilerMemory(unsigned);
extern void* ReallocateCompilerMemoryTracked(void*, int);
extern void FreeCompilerMemory(void*);
}

class CCollection {
public:
    int m_count;
    int m_capacity;
    int m_growBy;
    void** m_items;

    CCollection(int capacity, int growBy);
    virtual ~CCollection();
    virtual void FreeItem(void* item);
    void SetCount(int newCount);
    void FreeAll() {
        for (int i = 0; i < m_count; i++) FreeItem(m_items[i]);
        SetCount(0);
    }
};

CCollection::CCollection(int capacity, int growBy) {
    m_capacity = capacity;
    m_items = (void**)AllocateCompilerMemory(capacity * 4);
    m_count = 0;
    m_growBy = growBy;
}

CCollection::~CCollection() {
    FreeAll();
    if (m_items) {
        FreeCompilerMemory(m_items);
    }
}

void CCollection::SetCount(int newCount) {
    m_count = newCount;
    if (newCount > m_capacity || (m_capacity > m_growBy && newCount < m_capacity - m_growBy)) {
        int newCap = ((newCount + m_growBy - 1) / m_growBy) * m_growBy;
        m_items = (void**)ReallocateCompilerMemoryTracked(m_items, newCap * 4);
        m_capacity = newCap;
    }
}

void CCollection::FreeItem(void* item) {
}

// VC6's /GR vftable carries a complete object locator before the first
// slot. The constructor causes VC6 to emit these COMDATs. Only the RTTI,
// vftable and deleting destructor are linked; MSVCRT provides ~type_info.
class type_info {
    void* data;
    char name[1];
    type_info();
public:
    virtual ~type_info();
};

type_info::type_info() {}

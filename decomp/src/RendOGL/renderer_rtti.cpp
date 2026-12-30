// VC6 emits the type_info hierarchy, vtable and scalar deleting destructor
// when constructing the class under /GR. The link keeps those COMDATs and
// uses the MSVCRT import thunk for the non-deleting destructor.
class type_info {
public:
    virtual ~type_info();
private:
    void* cached_name;
    char decorated_name[1];
    type_info(const type_info&);
};

type_info::type_info(const type_info&) {}

/// @file
/// Template implementation lives in the header; this TU gives the item its
/// compiled library target.
#include "shared_ptr_from_scratch.hpp"

namespace ladder {
// An explicit instantiation guarantees the header is compiled even if a demo
// is the only consumer.
template class SharedPtr<int>;
}  // namespace ladder
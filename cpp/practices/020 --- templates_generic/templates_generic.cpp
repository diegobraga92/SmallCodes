/// @file
#include "templates_generic.hpp"

namespace ladder {

int clamp_to_percent(int value) { return clamp_value(value, 0, 100); }

}  // namespace ladder

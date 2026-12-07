/// @file
#include <cstdio>

#include "arrays_strings_pointers.hpp"

int main() {
    const char text[] = "banana";
    std::printf("count_byte(\"banana\", 'a') = %zu\n", ladder::count_byte(text, 6, 'a'));

    int values[] = {1, 2, 3, 4, 5};
    ladder::reverse_in_place(values, values + 5);
    std::printf("reversed = %s\n", ladder::join_ints(values, 5, ", ").c_str());
    return 0;
}

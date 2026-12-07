/// @file
#include <iostream>
#include <sstream>

#include "streams_files.hpp"

int main() {
    std::istringstream input(
        "apples=3\n"
        "# a comment line is ignored\n"
        "pears=5\n");

    const std::vector<ladder::Entry> entries = ladder::parse_entries(input);
    std::cout << "parsed " << entries.size() << " entries:\n";
    ladder::write_entries(std::cout, entries);
    return 0;
}

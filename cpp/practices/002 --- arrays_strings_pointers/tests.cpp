/// @file
#include <gtest/gtest.h>

#include "arrays_strings_pointers.hpp"

namespace {

TEST(CountByte, CountsWithinTheRange) {
    const char text[] = "banana";
    EXPECT_EQ(ladder::count_byte(text, 6, 'a'), 3);
    EXPECT_EQ(ladder::count_byte(text, 6, 'z'), 0);
    EXPECT_EQ(ladder::count_byte(text, 3, 'a'), 1);  // only "ban"
    EXPECT_EQ(ladder::count_byte(nullptr, 0, 'a'), 0);
}

TEST(ReverseInPlace, ReversesOddAndEven) {
    int odd[] = {1, 2, 3, 4, 5};
    ladder::reverse_in_place(odd, odd + 5);
    EXPECT_EQ(odd[0], 5);
    EXPECT_EQ(odd[2], 3);
    EXPECT_EQ(odd[4], 1);

    int even[] = {1, 2, 3, 4};
    ladder::reverse_in_place(even, even + 4);
    EXPECT_EQ(even[0], 4);
    EXPECT_EQ(even[3], 1);

    ladder::reverse_in_place(odd, odd);  // empty range is a no-op
}

TEST(JoinInts, JoinsWithSeparator) {
    const int values[] = {1, 2, 3};
    EXPECT_EQ(ladder::join_ints(values, 3, ","), "1,2,3");
    EXPECT_EQ(ladder::join_ints(values, 0, ","), "");
    EXPECT_EQ(ladder::join_ints(values, 1, " -> "), "1");
}

}  // namespace

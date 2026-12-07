/// @file
#include <string>

#include <gtest/gtest.h>

#include "format_text.hpp"

namespace {

TEST(Format, ReceiptRowAlignsColumns) {
    // "apple" padded left to 6, quantity right to 3, price right to width 6 with 2 decimals.
    EXPECT_EQ(ladder::format_receipt_row("apple", 2, 1.5), "apple |  2|  1.50");
}

TEST(Format, HexUsesPrefixAndZeroPadding) {
    EXPECT_EQ(ladder::format_hex(255), "0x00ff");
    EXPECT_EQ(ladder::format_hex(16), "0x0010");
}

TEST(Format, PadCenterBalancesTheSides) {
    EXPECT_EQ(ladder::pad_center("abc", 7), "  abc  ");
    EXPECT_EQ(ladder::pad_center("abcdefg", 7), "abcdefg");  // exact width: no padding
}

}  // namespace

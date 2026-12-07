/// @file
/// These tests live in a *different* translation unit than `compilation.cpp`.  Using `tripled`
/// and reading `g_calls` here proves the header's `inline`/`extern` declarations link correctly.
#include <gtest/gtest.h>

#include "compilation.hpp"

namespace {

TEST(Compilation, InlineFunctionIsUsableAcrossTranslationUnits) {
    EXPECT_EQ(ladder::tripled(4), 12);
    EXPECT_EQ(ladder::kStep, 3);
}

TEST(Compilation, ExternalGlobalIsSharedAndMutated) {
    ladder::g_calls = 0;  // reset the shared state through the extern declaration
    EXPECT_EQ(ladder::g_calls, 0);
    EXPECT_EQ(ladder::accumulate(1), 3 + 1);  // tripled(1)=3, g_calls becomes 1
    EXPECT_EQ(ladder::g_calls, 1);
    EXPECT_EQ(ladder::accumulate(1), 3 + 2);  // g_calls becomes 2
    EXPECT_EQ(ladder::g_calls, 2);            // the same entity seen from this TU
}

TEST(Compilation, ConditionalCompilationHasAStableDefault) {
    // The umbrella build does not define LADDER_FEATURE_LEVEL, so the default branch is taken.
    EXPECT_GE(ladder::compiled_features(), 1);
}

}  // namespace

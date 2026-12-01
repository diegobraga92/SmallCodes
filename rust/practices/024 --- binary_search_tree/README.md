# 024 — Generic binary search tree

## Problem

A binary search tree with insert, contains and in-order traversal, generic over `Ord`. The
interesting parts are the ownership shape of an intrusive tree in safe Rust and the fact that a
plain BST has no balance guarantee at all.

## Interface

```rust
BinSearchTree<T: Ord>::new()
.insert(&mut self, value: T)        // duplicates ignored
.contains(&self, value: &T) -> bool
.inorder(&self) -> Vec<&T>          // ascending
.height(&self) -> usize             // nodes: 0 empty, 1 single
.len() / .is_empty()
```

## Why this design

1. **`Option<Box<Node<T>>>` children, not a separate arena.** The recursive type is the
   textbook shape in Rust and it is safe: ownership is a tree, drops are recursive, and no
   reference counting is needed. The alternative — a `Vec<Node>` arena with `usize` indices —
   is what you reach for when the tree must be relocated or iterated while mutating, as `019`
   does for its LRU list.
2. **Iterative descent over `&mut Option<Box<Node<T>>>`.** Each step takes a mutable borrow of
   the *slot* where the next node belongs, so the loop finishes holding exactly the `None` to
   fill. The recursive version is three lines shorter and overflows the stack on a degenerate
   tree — which sorted input produces.
3. **`height()` exists to make the flaw visible.** A plain BST has no rebalancing: insert
   `1..=n` in order and it is a linked list, so `contains` is O(n). Having the measurement in
   the API is what turns "BSTs are O(log n)" from a claim into something the code can refute.
4. **Duplicates are ignored, not counted.** A multiset needs a count per node and forces every
   operation to define "remove one" versus "remove all"; ignoring duplicates keeps `len` equal
   to the number of nodes, which the tests assert.

## Complexity

| | |
|---|---|
| `insert`, `contains` | O(height) — O(log n) balanced, **O(n)** degenerate |
| `inorder` | O(n) time, O(height) stack, O(n) output |
| `height` | O(n) |
| space | O(n) |

## What breaks

- **Sorted input degenerates the tree.** `insert(1..=5)` gives height 5, so a "binary search"
  is a linear scan; the test asserts it, which is the honest way to document the limitation.
- **Duplicates vanish.** `insert(3)` twice leaves one node and `len() == 1`; a caller expecting
  a multiset loses data silently.
- **Recursion in `inorder`/`height`.** Bounded by height — which, per the point above, can be
  `n`. A degenerate million-node tree overflows the stack in the traversal even though
  `insert`/`contains` are safe.
- **No removal.** Deleting from a BST has three cases (leaf, one child, two children with
  in-order successor) and is where most interview implementations break; it is deliberately
  absent rather than half-done.
- **`#[derive(Default)]` would add a `T: Default` bound**, which is why `Default` is written by
  hand — otherwise `BinSearchTree<&str>` stops compiling for an unrelated reason.
- **Unbalanced ≠ broken.** The tree is always a valid BST; only the *complexity* claim fails,
  which is why `inorder()` being sorted is not sufficient evidence that the structure is good.

## Follow-ups

1. **`remove`** with the three cases and predecessor/successor choice, plus a test that the
   traversal stays sorted afterwards.
2. **A self-balancing variant** — AVL or red-black rotations, or `BTreeMap` as the pragmatic
   answer and the honest benchmark that a hand-rolled BST rarely wins.
3. **A borrowing iterator** (`impl Iterator<Item = &T>`) with an explicit stack, so `inorder`
   does not allocate a `Vec` for a caller that stops early.
4. **Arena representation** (`Vec<Node>` + indices) for cache locality and cheap relocation,
   which is what `019` does with its slab.

## Drills

[`S05`](../../README.md#s05--iterator-adapter-with-lifetimes) in
[§5](../../README.md#5-theory-drills).

## Provenance

The original had three `assert`s in `main`, private types, no `len`/`height`, and no tests.
The descent was already iterative and correct. It is now a documented public type with `len`,
`is_empty`, `height`, a hand-written `Default`, and six tests — including the height of a
degenerate tree, which is the item's real lesson.

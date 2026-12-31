//! # Which calculation survives an edit?
//!
//! Each binary runs a benchmark against the local [Adapton library](adapton_rs).
//! Start with the change a client makes, then choose the answer it will ask for.
//! Each linked driver describes its input, observation, controls and library calls.
//!
//! ## Values change, structure stays fixed
//!
//! - [Scope](../scope/index.html) checks a program after removing or restoring a binder.
//!
//! - [Fingerprint and spellcheck](../anderson/index.html) change one byte and request one answer.
//! - [Circuits](../anderson_suite/index.html) evaluate a family of reductions, graph queries
//!   and shading workloads through the same gate interpreter.
//! - [Blocks](../anderson_blocks/index.html) specialize the sequence and shading operations.
//!   Vary which outputs stay registered and when the editor publishes a batch.
//! - [Fixed comb](../anderson_comb/index.html) varies how many edited weights share a block.
//!
//! ## Links change, so a computation may read different inputs
//!
//! - [Splices](../anderson_splice/index.html) rearrange a list and request prefix or range sums.
//! - [Search tree](../anderson_bst/index.html) splits and rejoins leaves while maintaining an aggregate.
//! - [Comb forest](../anderson_forest/index.html) exchanges suffixes between trees.
//! - [Ordered forest](../anderson_trees/index.html) moves branches and follows their weights.
//! - [Component roots](../anderson_roots/index.html) compares walks, jumps and layered shortcuts.
//! - [Contraction rounds](../anderson_rake/index.html) lets branches move between depths.
//!
//! ## Which sorted results do readers need?
//!
//! - [Correct a slot](../mergesort45/index.html) compares Fresh, level splits and mropes.
//! - [Prepend a key](../sort45/index.html) changes the rank of an arrival.
//! - [Filter](../filter44/index.html) and [sum](../mrope44/index.html) grow a sequence.
//!
//! ## Where the library ends
//!
//! These drivers build benchmark-specific reductions with the public graph primitives.
//! The block driver also uses [Standing](adapton_rs::standing). A balanced reduction
//! in a benchmark does not by itself exercise [level trees](adapton_rs::level_tree),
//! [loops](adapton_rs::loops) or [hash tries](adapton_rs::hash_trie). Those reusable
//! modules live in the library. The individual drivers name their actual dependencies.
//!
//! The [replay guide](https://github.com/Adapton/adapton-rs/blob/main/docs/anderson/HISTORIES.md)
//! explains how to check answers after every edit without testing machine speed.
//! For the motivation, see [Anderson’s dissertation](https://csd-web-01.andrew.cmu.edu/sites/default/files/phd-thesis/CMU-CS-23-120.pdf)
//! and [the study of reuse across moves](https://adapton.github.io/adapton-reports/039/).

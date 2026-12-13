//! Hazel report 95: the challenge of an *incremental, lazy merge sort*, met in two Rust systems for incremental
//! computing, [salsa](https://github.com/salsa-rs/salsa) and [adapton-rs](https://github.com/Adapton/adapton-rs).
//!
//! Both programs are Hazel report 92's: the same input (natural numbers, each named by a symbol whose hash gives it a
//! level), cut into the same chunks of about `2^K` elements, sorted by the same chunked merge sort with the balanced
//! cut, its output a lazy stream of sorted chunks; a *demand* says how much of that stream a program needs, and the
//! output is a level tree over that much. An edit removes one element from the input. [`common`] makes the input,
//! [`adapton`] is the program in adapton-rs (the crate's own `level_tree`), [`salsa_sort`] the same program in salsa,
//! and [`plain`] the baselines with no incremental system.

pub mod adapton;
pub mod common;
pub mod plain;
pub mod salsa_sort;

//! The input, the demand and the removals, shared by both programs.
use adapton_rs::level_tree::{self as lt, Demand, InChunk};
use adapton_rs::{Symbol, LEVEL_UNIT};

/// Report 92's input: `n` random natural numbers (seed 10), the `i`th named by `Symbol::nat(i)`; with sticky
/// placeholders at whole level `K + sticky_above`; cut into chunks at whole level `K`.
pub struct Input {
    pub raw: Vec<(Symbol, u64)>,
    pub vals: Vec<u64>,
    pub chunks: Vec<(Symbol, InChunk<u64>)>,
    pub k: u64,
    /// the sticky level, in `Symbol::level`'s units
    pub sticky: u64,
}

pub fn input(n: u32, k: u64, sticky_above: u64) -> Input {
    lt::set_sticky_level(k + sticky_above);
    let raw: Vec<(Symbol, u64)> = adapton_rs::random::generate_random_input(10, n).into_iter().map(|(i, x)| (Symbol::nat(i), x)).collect();
    let vals = raw.iter().map(|(_, x)| *x).collect();
    let chunks = lt::chunk_input(&lt::sticky_input(&raw), k);
    Input { raw, vals, chunks, k, sticky: (k + sticky_above) * LEVEL_UNIT }
}

pub fn parse_demand(d: &str) -> Demand {
    match d {
        "one" => Demand::One,
        "all" => Demand::All,
        _ if d.starts_with("frac:") => Demand::Fraction(d[5..].parse().expect("frac:F")),
        _ if d.starts_with("count:") => Demand::Count(d[6..].parse().expect("count:M")),
        _ => panic!("demand: one, all, frac:F or count:M"),
    }
}

/// Where a demand's tree stops, as both programs take it: the first chunk alone (`one`), or the stream up to its first
/// chunk past the first whose name is above `bound` (`None`: the whole stream).
pub fn demand_bound(d: Demand, total: u64, k: u64) -> (bool, Option<u64>) {
    match d {
        Demand::One => (true, None),
        _ => (false, lt::demand_level(d, total, k).map(|l| (l + 1) * LEVEL_UNIT - 1)),
    }
}

/// The symbol a removal of input position `p` names (a sticky element's stand-in, as the input gave it).
pub fn removal_symbol(inp: &Input, p: usize) -> Symbol {
    lt::sticky_symbol(&inp.raw[p].0)
}

/// The input's values sorted, with the elements at `removed` taken out: what a demanded prefix must start with.
pub fn sorted_without(inp: &Input, removed: &[usize]) -> Vec<u64> {
    let mut v: Vec<u64> = inp.vals.iter().enumerate().filter(|(i, _)| !removed.contains(i)).map(|(_, x)| *x).collect();
    v.sort();
    v
}

// ^ticket(1048), adapton-rs 0.1.0: n 60, K 1, two removals at the front, queried after each, lost an element (0.1.1 fixes it).
use report95::common::{demand_bound, input, parse_demand, removal_symbol, sorted_without};
use report95::adapton;
fn main() {
    let (n, k, sa) = (60u32, 1u64, 3u64);
    for (label, q0) in [("query after 0", true), ("no query after 0", false)] {
        let inp = input(n, k, sa);
        let total = inp.chunks.len() as u64;
        let (one, bound) = demand_bound(parse_demand("all"), total, k);
        let (a, v0) = adapton::Program::first_run(&inp, one, bound);
        assert_eq!(v0, sorted_without(&inp, &[]));
        if q0 { let v = a.remove(&removal_symbol(&inp, 0)); println!("{label}: after 0 ok {}", v == sorted_without(&inp, &[0])); } else { a.remove_only(&removal_symbol(&inp, 0)); }
        let v = a.remove(&removal_symbol(&inp, 1));
        let want = sorted_without(&inp, &[0, 1]);
        println!("{label}: after 0, 1: ok {} (got {} want {}), stream {}", v == want, v.len(), want.len(), a.stream_vals().len());
        let missing: Vec<u64> = want.iter().filter(|x| !v.contains(x)).copied().collect();
        let extra: Vec<u64> = v.iter().filter(|x| !want.contains(x)).copied().collect();
        let owner = |x: u64| inp.chunks.iter().find(|(_, c)| c.iter().any(|(_, y)| *y == x)).map(|(s, _)| s.to_string());
        println!("  missing {:?} in chunk {:?}; extra {:?}", missing, missing.first().and_then(|x| owner(*x)), extra);
    }
    let inp = input(n, k, sa);
    println!("chunks {}", inp.chunks.len());
    for (s, c) in inp.chunks.iter().take(8) { println!("  chunk {} level {:.2} sticky {} elems {:?}", s, s.level() as f64 / adapton_rs::LEVEL_UNIT as f64, adapton_rs::level_tree::is_sticky(s), c.iter().map(|(t, x)| (t.to_string(), *x)).collect::<Vec<_>>()); }
    for p in 0..2 { let s = removal_symbol(&inp, p); println!("remove {p}: {} level {:.2} sticky {}", s, s.level() as f64 / adapton_rs::LEVEL_UNIT as f64, adapton_rs::level_tree::is_sticky(&inp.raw[p].0)); }
}

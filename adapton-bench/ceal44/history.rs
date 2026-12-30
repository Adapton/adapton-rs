// Diagnostic only. The old head at edit 1 is ID 1, then N+1, N+2, ...
fn main() {
    for s in 100u64..116 {
        let cut = |i| adapton_rs::Symbol::nat((s << 32) | i).whole_level() >= 10;
        let edits: Vec<u64> = (1u64..=32768)
            .filter(|&e| cut(if e == 1 { 1 } else { 99999 + e }))
            .collect();
        println!(
            "{s} {} {} {:?}",
            edits.iter().filter(|&&e| e <= 512).count(),
            edits.len(),
            edits
        );
    }
}

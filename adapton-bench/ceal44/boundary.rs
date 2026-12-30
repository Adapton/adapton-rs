// Link the same symbol implementation used by the Rust benchmark.
#[no_mangle]
pub extern "C" fn boundary(id: u64, k: u64) -> bool {
    adapton_rs::Symbol::nat(id).whole_level() >= k
}

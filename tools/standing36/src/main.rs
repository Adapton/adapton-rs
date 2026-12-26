fn main() {
    let state = incremental::IncrState::new();
    let input = state.var(1_i32);
    let root = input.watch().map(|x| x + 1).observe();
    state.stabilise();
    assert_eq!(root.value(), 2);
}

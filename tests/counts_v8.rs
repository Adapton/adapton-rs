use adapton_rs::*;

fn parity(x: &Cell<u64>) -> u64 { get(x) % 2 }
fn outer(t: &Thunk<u64>) -> u64 { force(t) }

#[test]
fn direct_counts_without_history() {
    let rows = [
        [3,1,2,2,0,0,0,0,0,0],
        [1,0,0,0,0,0,2,0,0,0],
        [0,1,1,0,1,1,0,1,1,2],
        [0,0,1,0,0,1,0,0,0,0],
        [1,1,2,0,2,1,2,0,0,2],
        [2,0,1,0,0,2,2,2,2,2],
    ];
    for mode in [Mode::Timing, Mode::Performance, Mode::History] {
        set_mode(mode);
        reset_stats();
        let check = |i: usize| {
            assert_eq!(count_vector_v8(), if matches!(mode, Mode::Timing) { [0; 10] } else { rows[i] });
            reset_stats();
            assert_eq!(count_vector_v8(), [0; 10]);
        };
        let x = cell(sym!(input), 0);
        let t = thunk(sym!(parity), parity, x.clone());
        let u = thunk(sym!(outer), outer, t.clone());
        let mut previous = None;
        let mut checkpoint = |expected, changes| {
            adapton_rs::checkpoint(&u);
            if !matches!(mode, Mode::History) { return; }
            let h = history();
            let counts = count_vector_v8();
            let versions = [x.name(), t.name(), u.name()].map(|name| {
                h.nodes.iter().rev().find(|n| n.node_id.space.as_ref() == Some(name)).unwrap().node_id.meta_time
            });
            let values = [peek(&x).unwrap(), peek_thunk(&t).unwrap(), peek_thunk(&u).unwrap()];
            assert_eq!(values, expected);
            if let Some(prior) = previous.replace(versions) {
                assert_eq!([0,1,2].map(|j| prior[j] != versions[j]), changes);
            }
            assert_eq!(history(), h);
            assert_eq!(count_vector_v8(), counts);
        };
        assert_eq!(force(&u), 0);
        checkpoint([0,0,0], [true,true,true]);
        check(0);
        put(&x, 2);
        check(1);
        assert_eq!(force(&u), 0);
        checkpoint([2,0,0], [true,true,false]);
        check(2);
        assert_eq!(force(&u), 0);
        checkpoint([2,0,0], [false,false,false]);
        check(3);
        put(&x, 3);
        assert_eq!(force(&u), 1);
        checkpoint([3,1,1], [true,true,true]);
        check(4);
        put(&x, 4);
        put(&x, 3);
        assert_eq!(force(&u), 1);
        checkpoint([3,1,1], [true,false,false]);
        check(5);
        let h = history();
        assert_eq!(h.checkpoints.len(), if matches!(mode, Mode::History) { 5 } else { 0 });
        assert_eq!(h.events.is_empty() && h.nodes.is_empty() && h.edges.is_empty(), !matches!(mode, Mode::History));
    }
}

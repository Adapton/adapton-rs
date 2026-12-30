use adapton_rs::{
    force, history,
    history::{into_json, StandingAction},
    reset, set_mode,
    standing::region::{ByteBlocks, LayoutError, PublishError, Reader, Region},
    thunk, Mode, Symbol,
};

#[test]
fn publication_and_history() {
    set_mode(Mode::History);
    assert!(!into_json(&history()).contains("\"standing\""));
    let mut r = Region::new();
    assert!(matches!(
        ByteBlocks::new(&mut r, b"", 0),
        Err(LayoutError::Empty)
    ));
    assert!(matches!(
        ByteBlocks::new(&mut r, b"a", 0),
        Err(LayoutError::InvalidWidth)
    ));
    let mut a = ByteBlocks::new(&mut r, b"abc", 2).unwrap();
    let mut b = ByteBlocks::new(&mut r, b"d", usize::MAX).unwrap();
    let left = r.all(a.leaves());
    let both = r.map2(&left, &b.leaves()[0], |x, y| {
        [x.concat(), y.clone()].concat()
    });
    let mut out = r.observe(&both, Symbol::nat(20));
    let panel = thunk(Symbol::nat(21), Reader::read, out.reader());
    let first = force(&panel);
    a.publish(&mut out, &[(2, 88), (1, 89), (2, 99), (0, 90)])
        .unwrap();
    b.publish(&mut out, &[(0, 33)]).unwrap();
    a.publish(&mut out, &[]).unwrap();
    assert_eq!(
        a.publish(&mut out, &[(0, 120), (3, 34)]),
        Err(PublishError::InvalidIndex(3))
    );
    assert_eq!(force(&panel), b"ZYc!");
    let snapshot = history();
    let saved = into_json(&snapshot);
    assert!(
        matches!(&snapshot.standing[3].action,StandingAction::Publish{writer:1,positions,blocks,unchanged} if positions==&[2,1,2,0] && blocks==&[1,0] && unchanged==&[1])
    );
    assert_eq!(snapshot.standing[0].region, snapshot.standing[1].region);
    a.publish(&mut out, &[(1, 98)]).unwrap();
    out.stabilize();
    assert_eq!(out.value(), b"Zbc!");
    assert_eq!(first, b"abcd");
    assert_eq!(saved, into_json(&snapshot));
    let mut other = Region::new();
    let x = other.input(1);
    let mut wrong = other.observe(x.watch(), Symbol::nat(22));
    assert_eq!(
        a.publish(&mut wrong, &[(0, 0)]),
        Err(PublishError::ForeignRegion)
    );
    reset();
    assert!(history().standing.is_empty());
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| a.publish(&mut out, &[])))
            .is_err()
    );
}

#[test]
fn exhaustive_two_batches() {
    set_mode(Mode::Timing);
    let mut cases = 0;
    for width in 1..=4 {
        let mut r = Region::new();
        let mut w = ByteBlocks::new(&mut r, &[0, 1, 0], width).unwrap();
        let root = r.all(w.leaves());
        let mut out = r.observe(&root, Symbol::nat(width as u64));
        for len in 0..=4 {
            for mut code in 0..6usize.pow(len) {
                let edits: Vec<_> = (0..len)
                    .map(|_| {
                        let d = code % 6;
                        code /= 6;
                        (d / 2, (d % 2) as u8)
                    })
                    .collect();
                for split in 0..=edits.len() {
                    w.publish(&mut out, &[(0, 0), (1, 1), (2, 0)]).unwrap();
                    let mut bytes = [0, 1, 0];
                    for batch in [&edits[..split], &edits[split..]] {
                        for &(i, v) in batch {
                            bytes[i] = v;
                        }
                        w.publish(&mut out, batch).unwrap();
                        assert_eq!(out.value().concat(), bytes);
                    }
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 29860);
    assert!(history().standing.is_empty());
}

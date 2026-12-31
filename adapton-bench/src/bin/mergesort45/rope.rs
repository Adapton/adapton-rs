// Report 044 mrope specialized to a fixed roster. Keep the direct leaf handles
// and slot symbols required by the bounded sort. No edit changes the shape.
use super::*;

pub(super) struct Rope {
    pub(super) tree: Tree<Leaf>,
    len: usize,
    depth: u32,
    _kids: Option<Rc<(Rope, Rope)>>,
    _id: Symbol,
}

pub(super) fn build(xs: &[(Symbol, Tree<Leaf>)]) -> Rope {
    if let [(id, tree)] = xs {
        return Rope {
            tree: tree.clone(),
            len: 1,
            depth: 0,
            _kids: None,
            _id: id.clone(),
        };
    }
    let (a, b) = xs.split_at(xs.len() / 2);
    let left = build(a);
    let right = build(b);
    let id = b[0].0.clone();
    let tree = cell(
        id.tag("gap"),
        Binary {
            symbol: id.clone(),
            level: 0,
            left: left.tree.clone(),
            right: right.tree.clone(),
        },
    );
    Rope {
        tree,
        len: left.len + right.len,
        depth: 1 + left.depth.max(right.depth),
        _kids: Some(Rc::new((left, right))),
        _id: id,
    }
}

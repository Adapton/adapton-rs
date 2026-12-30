use super::*;
#[derive(Clone)]
pub(super) struct Rope<T = i64> {
    pub(super) tree: Tree<T>,
    len: usize,
    depth: u32,
    pub(super) kids: Option<Rc<(Rope<T>, Rope<T>)>>,
    id: Symbol,
}
pub(super) struct Editor(pub(super) u64);
impl Editor {
    fn key(&mut self) -> Symbol {
        self.0 += 1;
        Symbol::nat(self.0)
    }
    pub(super) fn build<T: adapton_rs::Data>(&mut self, xs: &[T]) -> Rope<T> {
        assert!(!xs.is_empty());
        if let [v] = xs {
            let id = self.key();
            return Rope {
                tree: cell(
                    id.clone(),
                    LevelTree::Element {
                        symbol: id.clone(),
                        element: v.clone(),
                    },
                ),
                len: 1,
                depth: 0,
                kids: None,
                id,
            };
        }
        let (l, r) = xs.split_at(xs.len() / 2);
        let a = self.build(l);
        let b = self.build(r);
        self.cat(a, b, None)
    }
    fn cat<T: adapton_rs::Data>(
        &mut self,
        l: Rope<T>,
        r: Rope<T>,
        old: Option<&Rope<T>>,
    ) -> Rope<T> {
        let id = old.map_or_else(|| self.key(), |t| t.id.clone());
        let node = LevelTree::Binary {
            symbol: id.clone(),
            level: 0,
            left: l.tree.clone(),
            right: r.tree.clone(),
        };
        let tree = if let Some(t) = old {
            put(&t.tree, node);
            t.tree.clone()
        } else {
            cell(id.clone(), node)
        };
        Rope {
            tree,
            len: l.len + r.len,
            depth: 1 + l.depth.max(r.depth),
            kids: Some(Rc::new((l, r))),
            id,
        }
    }
    fn split<T: adapton_rs::Data>(&mut self, t: &Rope<T>, n: usize) -> (Rope<T>, Rope<T>) {
        let (a, b) = t.kids.as_deref().unwrap();
        match n.cmp(&a.len) {
            std::cmp::Ordering::Equal => (a.clone(), b.clone()),
            std::cmp::Ordering::Less => {
                let (l, r) = self.split(a, n);
                (l, self.cat(r, b.clone(), None))
            }
            std::cmp::Ordering::Greater => {
                let (l, r) = self.split(b, n - a.len);
                (self.cat(a.clone(), l, None), r)
            }
        }
    }
    fn balance<T: adapton_rs::Data>(&mut self, t: Rope<T>) -> Rope<T> {
        if t.depth <= t.len.next_power_of_two().ilog2() {
            return t;
        }
        let (a, b) = self.split(&t, t.len / 2);
        let l = self.balance(a);
        let r = self.balance(b);
        self.cat(l, r, None)
    }
    pub(super) fn prepend<T: adapton_rs::Data>(&mut self, t: &Rope<T>, x: Rope<T>) -> Rope<T> {
        if let Some((a, b)) = t.kids.as_deref() {
            let l = self.prepend(a, x);
            let u = self.cat(l, b.clone(), Some(t));
            if u.depth > 2 * u.len.next_power_of_two().ilog2() {
                self.balance(u)
            } else {
                u
            }
        } else {
            self.cat(x, t.clone(), None)
        }
    }
}

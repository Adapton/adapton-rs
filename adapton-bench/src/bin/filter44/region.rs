// A Region has fixed wiring. The editor reports whether a prepend changed
// only the first array. In that case the mrope edges and all level-tree
// gaps are unchanged. Otherwise rebuild from the actual edited tree.
use super::*;
use adapton_rs::standing::region::{Input, Node as Slot, Region, Standing};

pub(super) struct Reduction<T> {
    first: Input<Chunk>,
    answer: Standing<T>,
}

fn wire<T: PartialEq + 'static>(
    r: &mut Region,
    t: &Tree<Chunk>,
    head: &mut Option<Input<Chunk>>,
    leaf: fn(&Chunk) -> T,
    combine: fn(&T, &T) -> T,
) -> Slot<T> {
    match get(t) {
        LevelTree::Empty => unreachable!("nonempty chunk tree"),
        LevelTree::Element { element, .. } => {
            let input = r.input(element);
            let value = r.map(input.watch(), leaf);
            if head.is_none() {
                *head = Some(input)
            }
            value
        }
        LevelTree::Binary { left, right, .. } => {
            let l = wire(r, &left, head, leaf, combine);
            let b = wire(r, &right, head, leaf, combine);
            r.map2(&l, &b, combine)
        }
    }
}

fn read<T: Clone + PartialEq + 'static>(
    slot: &mut Option<Reduction<T>>,
    root: &Tree<Chunk>,
    changed: Option<Chunk>,
    leaf: fn(&Chunk) -> T,
    combine: fn(&T, &T) -> T,
) -> T {
    if let Some(xs) = changed {
        let state = slot.as_mut().unwrap();
        state.answer.set(&state.first, xs);
        state.answer.stabilize();
    } else {
        // Retire the only observer before reusing the private clock.
        *slot = None;
        let mut r = Region::new();
        let mut head = None;
        let result = wire(&mut r, root, &mut head, leaf, combine);
        *slot = Some(Reduction {
            first: head.unwrap(),
            answer: r.observe(&result, Symbol::text("region44-clock")),
        });
    }
    slot.as_ref().unwrap().answer.value()
}

#[derive(Default)]
pub(super) struct Client {
    sum: Option<Reduction<i64>>,
    filter: Option<Reduction<Out>>,
}
impl Client {
    pub(super) fn demand(
        &mut self,
        root: &Tree<Chunk>,
        changed: Option<Chunk>,
        rope: bool,
        sum: bool,
        out: &mut Out,
    ) -> i64 {
        if sum {
            read(
                &mut self.sum,
                root,
                changed,
                |xs| xs.iter().map(|v| v.1).sum(),
                |a, b| a + b,
            )
        } else {
            let combine: fn(&Out, &Out) -> Out = if rope {
                |a, b| join(a, b).balance(2)
            } else {
                join
            };
            *out = read(
                &mut self.filter,
                root,
                changed,
                |xs| Out::leaf(xs.iter().map(|v| v.1).filter(|x| *x > 20).collect()),
                combine,
            );
            out.len() as i64
        }
    }
}

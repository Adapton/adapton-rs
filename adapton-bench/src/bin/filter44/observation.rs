// A tree edit can replace the root. Publish the current tree through the same
// cell in both modes so a single registration follows all shape changes.
use super::*;
use adapton_rs::{force, standing, thunk, Cell, Data, Thunk};

type Input = Cell<Tree<Chunk>>;

pub(super) struct Query<T: Data> {
    input: Input,
    root: Thunk<T>,
    registration: Option<(standing::Group, standing::Observer<T>)>,
}

pub(super) fn read<T: Data>(
    slot: &mut Option<Query<T>>,
    mode: &str,
    root: Tree<Chunk>,
    compute: fn(&Tree<Chunk>) -> T,
    observe: fn(&Input) -> T,
    label: &str,
) -> T {
    if mode == "direct" {
        return memo(Symbol::text(label), compute, root);
    }
    if let Some(query) = slot {
        put(&query.input, root);
        if let Some((group, _)) = &query.registration {
            group.stabilize().unwrap();
        }
    } else {
        let input = cell(Symbol::text("current-tree"), root);
        let root = thunk(Symbol::text("answer"), observe, input.clone());
        let registration = if mode == "standing" {
            let mut group = standing::Group::new().unwrap();
            let handle = group.observe(&root).unwrap();
            Some((group, handle))
        } else {
            None
        };
        *slot = Some(Query {
            input,
            root,
            registration,
        });
    }
    let query = slot.as_ref().unwrap();
    match &query.registration {
        Some((group, handle)) => group.value(handle).unwrap(),
        None => force(&query.root),
    }
}

pub(super) fn sum_root(input: &Input) -> i64 {
    sum(&get(input))
}
pub(super) fn rope_root(input: &Input) -> Out {
    rope_blocked(&get(input))
}
pub(super) fn level_root(input: &Input) -> Out {
    blocked(&get(input))
}

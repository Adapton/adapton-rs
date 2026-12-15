//! Lists of named cells (Fumola's `collections/List.fumola`): each element carries a symbol, and the cell holding the
//! rest of the list after it is named by that symbol, so an edit in one place leaves every other cell's name, and so
//! everything computed from the cells unchanged, alone.

use std::rc::Rc;

use crate::{cell, get, put, Cell, Data, Symbol};

/// A list: empty, or an element, its symbol, and the cell holding the rest (Fumola: `List<X>`).
pub type List<X> = Option<ListCell<X>>;

/// One element of a [`List`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ListCell<X> {
    /// The element.
    pub element: X,
    /// The element's symbol, which names the cell holding the rest of the list.
    pub symbol: Symbol,
    /// the rest of the list, in the cell named by this element's symbol
    pub next: Cell<List<X>>,
}

/// A list from `(symbol, element)` pairs (Fumola: `List.fromIter`): the cell after each element named by its symbol.
/// O(n).
pub fn from_iter<X: Data>(items: impl IntoIterator<Item = (Symbol, X)>) -> List<X> {
    let items: Vec<(Symbol, X)> = items.into_iter().collect();
    let mut rest: List<X> = None;
    for (symbol, element) in items.into_iter().rev() {
        let next = cell(symbol.clone(), rest);
        rest = Some(ListCell { element, symbol, next });
    }
    rest
}

/// The number of elements, each cell read (Fumola: `List.size`). O(n).
pub fn size<X: Data>(list: &List<X>) -> usize {
    let mut n = 0;
    let mut cur = list.clone();
    while let Some(c) = cur {
        n += 1;
        cur = get(&c.next);
    }
    n
}

/// A position in a list, for editing it in place (Fumola: `List.Edit.Editor`): the cell at the cursor, and the cells
/// before it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Editor<X> {
    /// The cell at the cursor: the list from here on.
    pub cursor: Cell<List<X>>,
    /// The cells before the cursor, the nearest first, for moving back.
    pub previous: Previous<X>,
}

/// The cells before an editor's cursor, the nearest first: a persistent stack (Fumola's and adapton-ml's editors keep a
/// list), so that moving on shares the stack instead of copying it. (A vector here was copied at every step: a walk to
/// the n-th element cost O(n^2), a removal near the end of a 100,000-element list over a second.)
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct Previous<X>(Option<PreviousCell<X>>);
/// One cell of a [`Previous`] stack: the nearest cell, and the ones before it.
pub type PreviousCell<X> = Rc<(Cell<List<X>>, Previous<X>)>;
impl<X> Clone for Previous<X> {
    fn clone(&self) -> Self {
        Previous(self.0.clone())
    }
}
impl<X> Previous<X> {
    /// No cells.
    pub fn empty() -> Previous<X> {
        Previous(None)
    }
    /// The nearest cell, and the cells before it.
    pub fn pop(&self) -> Option<(Cell<List<X>>, Previous<X>)> {
        self.0.as_ref().map(|r| (r.0.clone(), r.1.clone()))
    }
    /// The cells, the nearest first.
    pub fn to_vec(&self) -> Vec<Cell<List<X>>> {
        let mut out = vec![];
        let mut cur = &self.0;
        while let Some(r) = cur {
            out.push(r.0.clone());
            cur = &r.1 .0;
        }
        out
    }
}
/// (a long stack dropped a cell at a time, not by recursion)
impl<X> Drop for Previous<X> {
    fn drop(&mut self) {
        let mut cur = self.0.take();
        while let Some(rc) = cur {
            match Rc::try_unwrap(rc) {
                Ok((_, mut rest)) => cur = rest.0.take(),
                Err(_) => break,
            }
        }
    }
}

/// An editor at the cell `c` (Fumola: `List.Edit.cursor`).
pub fn cursor<X>(c: Cell<List<X>>) -> Editor<X> {
    Editor { cursor: c, previous: Previous::empty() }
}

/// One element on (Fumola: `List.Edit.next`); `None` at the end.
pub fn next<X: Data>(ed: &Editor<X>) -> Option<Editor<X>> {
    get(&ed.cursor).map(|c| Editor { cursor: c.next, previous: Previous(Some(Rc::new((ed.cursor.clone(), ed.previous.clone())))) })
}

/// One element back (Fumola: `List.Edit.previous`); `None` at the start.
pub fn previous<X: Data>(ed: &Editor<X>) -> Option<Editor<X>> {
    ed.previous.pop().map(|(cursor, previous)| Editor { cursor, previous })
}

/// Replace the element at the cursor, keeping its symbol (Fumola: `List.Edit.replace`); `None` at the end.
pub fn replace<X: Data>(ed: &Editor<X>, element: X) -> Option<()> {
    get(&ed.cursor).map(|c| put(&ed.cursor, Some(ListCell { element, symbol: c.symbol, next: c.next })))
}

/// Insert an element at the cursor, before what is there (Fumola: `List.Edit.insert`).
pub fn insert<X: Data>(ed: &Editor<X>, symbol: Symbol, element: X) {
    let rest = get(&ed.cursor);
    let next = cell(symbol.clone(), rest);
    put(&ed.cursor, Some(ListCell { element, symbol, next }));
}

/// Remove the element at the cursor, returning it (Fumola: `List.Edit.remove`); `None` at the end.
pub fn remove<X: Data>(ed: &Editor<X>) -> Option<ListCell<X>> {
    get(&ed.cursor).inspect(|c| put(&ed.cursor, get(&c.next)))
}

/// The editor at the element with this symbol, searching from the cursor on (Fumola: `List.Edit.gotoSymbol`). O(n).
pub fn goto_symbol<X: Data>(ed: &Editor<X>, symbol: &Symbol) -> Option<Editor<X>> {
    let mut ed = ed.clone();
    loop {
        match get(&ed.cursor) {
            None => return None,
            Some(c) if &c.symbol == symbol => return Some(ed),
            Some(_) => ed = next(&ed)?,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{reset, sym};
    #[test]
    fn edit_in_place() {
        reset();
        let head = cell(sym!(head), from_iter((1..=5u64).map(|i| (Symbol::nat(i), i * 10))));
        assert_eq!(size(&get(&head)), 5);
        let ed = goto_symbol(&cursor(head.clone()), &Symbol::nat(3)).unwrap();
        assert_eq!(remove(&ed).unwrap().element, 30);
        assert_eq!(size(&get(&head)), 4);
    }
}

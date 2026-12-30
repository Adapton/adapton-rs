use super::{Input, Node, Region, Standing};
use crate::{history::StandingAction, with};
use std::rc::Rc;

#[derive(Debug, PartialEq, Eq)]
/// Rejected initial layout.
pub enum LayoutError {
    /// The sequence is empty.
    Empty,
    /// Width is zero.
    InvalidWidth,
}
#[derive(Debug, PartialEq, Eq)]
/// Rejection before modifying any editor data.
pub enum PublishError {
    /// The output belongs to another region.
    ForeignRegion,
    /// First out-of-range index.
    InvalidIndex(usize),
}

/// A single writer for a fixed byte sequence. Only read-only nodes escape.
pub struct ByteBlocks {
    data: Vec<u8>,
    width: usize,
    inputs: Vec<Input<Vec<u8>>>,
    leaves: Vec<Node<Vec<u8>>>,
    seen: Vec<bool>,
    touched: Vec<usize>,
    writer: usize,
}

impl ByteBlocks {
    /// Copy the initial sequence. The last block can be short.
    pub fn new(region: &mut Region, data: &[u8], width: usize) -> Result<Self, LayoutError> {
        if data.is_empty() {
            return Err(LayoutError::Empty);
        }
        if width == 0 {
            return Err(LayoutError::InvalidWidth);
        }
        let session = super::super::editor().expect("writer outside editor");
        let owner = region.writer_session.get_or_insert_with(|| session.clone());
        assert!(Rc::ptr_eq(owner, &session), "stale writer");
        let inputs: Vec<_> = data
            .chunks(width)
            .map(|b| region.input(b.to_vec()))
            .collect();
        let leaves = inputs.iter().map(|c| c.watch().clone()).collect();
        let writer = with(|e| {
            if e.history_on {
                e.history.standing.len() + 1
            } else {
                0
            }
        });
        if writer != 0 {
            if region.history_id == 0 {
                region.history_id = writer;
            }
            region.record(StandingAction::Create {
                writer,
                length: data.len(),
                width,
            });
        }
        Ok(Self {
            data: data.to_vec(),
            width,
            seen: vec![false; inputs.len()],
            inputs,
            leaves,
            touched: Vec::new(),
            writer,
        })
    }

    /// Read-only watched blocks in sequence order.
    pub fn leaves(&self) -> &[Node<Vec<u8>>] {
        &self.leaves
    }

    /// Validate first, then submit one immutable snapshot per touched block.
    /// Reads and stabilization remain explicit. Discard the session after a panic.
    pub fn publish<T: Clone + 'static>(
        &mut self,
        output: &mut Standing<T>,
        edits: &[(usize, u8)],
    ) -> Result<(), PublishError> {
        output.check();
        let owner = &self.inputs[0].watch().owner;
        {
            let r = output.reader.state.borrow();
            if !Rc::ptr_eq(owner, &r.owner) {
                if self.writer != 0 {
                    r.record(StandingAction::Reject {
                        writer: self.writer,
                        index: None,
                    });
                }
                return Err(PublishError::ForeignRegion);
            }
            if let Some(&(i, _)) = edits.iter().find(|(i, _)| *i >= self.data.len()) {
                if self.writer != 0 {
                    r.record(StandingAction::Reject {
                        writer: self.writer,
                        index: Some(i),
                    });
                }
                return Err(PublishError::InvalidIndex(i));
            }
        }
        for &(i, v) in edits {
            let j = i / self.width;
            if !self.seen[j] {
                self.seen[j] = true;
                self.touched.push(j);
            }
            self.data[i] = v;
        }
        let mut unchanged = Vec::new();
        for &j in &self.touched {
            let start = j * self.width;
            let end = start + self.width.min(self.data.len() - start);
            if self.writer != 0 {
                let r = output.reader.state.borrow();
                let old = super::read::<Vec<u8>>(&r.slots, self.inputs[j].watch().id);
                if old.as_slice() == &self.data[start..end] {
                    unchanged.push(j);
                }
            }
            output.set(&self.inputs[j], self.data[start..end].to_vec());
            self.seen[j] = false;
        }
        if self.writer != 0 {
            output
                .reader
                .state
                .borrow()
                .record(StandingAction::Publish {
                    writer: self.writer,
                    positions: edits.iter().map(|p| p.0).collect(),
                    blocks: self.touched.clone(),
                    unchanged,
                });
        }
        self.touched.clear();
        Ok(())
    }
}

//! Undo and redo for a text field.

use std::ops::Range;
use std::time::{Duration, Instant};

use gpui::SharedString;

const STEPS: usize = 100;
/// Typing after a longer break starts a new step.
const PAUSE: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Snapshot {
    pub(super) content: SharedString,
    pub(super) selected: Range<usize>,
    pub(super) reversed: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Edit {
    Typing,
    Deleting,
    /// Pasting, cutting, deleting a word or a selection. Always a step of its own.
    Other,
}

#[derive(Default)]
pub(super) struct History {
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    /// The kind, caret and time of the last edit, which the next one may join.
    last: Option<(Edit, usize, Instant)>,
}

impl History {
    /// Call before an edit. `joins` is false when it should start a new step.
    pub(super) fn record(&mut self, before: Snapshot, edit: Edit, joins: bool, now: Instant) {
        self.redo.clear();
        let continues = joins
            && edit != Edit::Other
            && self.last.is_some_and(|(kind, caret, time)| {
                kind == edit && before.selected == (caret..caret) && now.duration_since(time) < PAUSE
            });
        if continues {
            return;
        }
        if self.undo.len() == STEPS {
            self.undo.remove(0);
        }
        self.undo.push(before);
    }

    /// Call after an edit with the new position of the caret.
    pub(super) fn finish(&mut self, edit: Edit, caret: usize, now: Instant) {
        self.last = Some((edit, caret, now));
    }

    pub(super) fn undo(&mut self, current: Snapshot) -> Option<Snapshot> {
        Self::step(&mut self.undo, &mut self.redo, &mut self.last, current)
    }

    pub(super) fn redo(&mut self, current: Snapshot) -> Option<Snapshot> {
        Self::step(&mut self.redo, &mut self.undo, &mut self.last, current)
    }

    fn step(
        from: &mut Vec<Snapshot>,
        to: &mut Vec<Snapshot>,
        last: &mut Option<(Edit, usize, Instant)>,
        current: Snapshot,
    ) -> Option<Snapshot> {
        *last = None;
        // A cancelled accent or emoji leaves a step that changed nothing.
        while let Some(snapshot) = from.pop() {
            if snapshot.content != current.content {
                to.push(current);
                return Some(snapshot);
            }
        }
        None
    }
}

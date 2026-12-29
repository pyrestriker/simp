//! Undo and redo as whole-state snapshots.
//!
//! Plan §5.4 allows mesh deltas and snapshots. M1 takes the simple road: one
//! clone of the document state per step, capped at a fixed number of steps.

/// A stack of states to return to.
#[derive(Clone, Debug)]
pub struct History<T> {
    undo: Vec<T>,
    redo: Vec<T>,
    cap: usize,
}

impl<T: Clone> History<T> {
    /// Keep at most `cap` steps.
    pub fn new(cap: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            cap: cap.max(1),
        }
    }

    /// Remember the state before a change. Clears the redo stack.
    pub fn record(&mut self, state: T) {
        self.redo.clear();
        self.undo.push(state);
        if self.undo.len() > self.cap {
            self.undo.remove(0);
        }
    }

    /// Step back. Returns the older state, and keeps `current` for redo.
    pub fn undo(&mut self, current: T) -> Option<T> {
        let state = self.undo.pop()?;
        self.redo.push(current);
        Some(state)
    }

    /// Step forward again.
    pub fn redo(&mut self, current: T) -> Option<T> {
        let state = self.redo.pop()?;
        self.undo.push(current);
        Some(state)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Steps that undo would take, for the status bar.
    pub fn depth(&self) -> usize {
        self.undo.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_and_redo_walk_the_steps() {
        let mut h: History<&str> = History::new(8);
        h.record("a");
        h.record("b");
        assert_eq!(h.undo("c"), Some("b"));
        assert_eq!(h.undo("b"), Some("a"));
        assert!(!h.can_undo());
        assert_eq!(h.redo("a"), Some("b"));
        assert_eq!(h.redo("b"), Some("c"));
        assert!(!h.can_redo());
    }

    #[test]
    fn a_new_step_clears_redo() {
        let mut h: History<&str> = History::new(8);
        h.record("a");
        assert_eq!(h.undo("b"), Some("a"));
        h.record("x");
        assert!(!h.can_redo());
    }

    #[test]
    fn the_cap_drops_the_oldest_step() {
        let mut h: History<&str> = History::new(2);
        h.record("a");
        h.record("b");
        h.record("c");
        assert_eq!(h.depth(), 2);
        assert_eq!(h.undo("d"), Some("c"));
        assert_eq!(h.undo("c"), Some("b"));
        assert!(!h.can_undo());

        let mut h: History<&str> = History::new(0);
        h.record("a");
        assert_eq!(h.depth(), 1, "a zero cap still keeps one step");
    }
}

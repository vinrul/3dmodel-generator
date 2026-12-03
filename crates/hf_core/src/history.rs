use crate::project::GeneratorPayload;

/// Maximum number of undo snapshots retained.
pub const MAX_HISTORY_SNAPSHOTS: usize = 50;

/// Bounded undo/redo history over the generator-agnostic payload.
///
/// Call [`HistoryStack::record`] with the **pre-edit** payload on discrete
/// commits (dropdown selection, preset apply, button press, slider release),
/// never on every drag frame.
#[derive(Debug, Clone)]
pub struct HistoryStack {
    past: Vec<GeneratorPayload>,
    future: Vec<GeneratorPayload>,
    capacity: usize,
}

impl Default for HistoryStack {
    fn default() -> Self {
        Self::new(MAX_HISTORY_SNAPSHOTS)
    }
}

impl HistoryStack {
    /// Creates a stack bounded to `capacity` undo snapshots (minimum 1).
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            past: Vec::new(),
            future: Vec::new(),
            capacity: capacity.max(1),
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Pushes the current payload as an undo snapshot and clears the redo branch.
    pub fn record(&mut self, current: &GeneratorPayload) {
        self.past.push(current.clone());
        if self.past.len() > self.capacity {
            self.past.remove(0);
        }
        self.future.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.past.len()
    }

    pub fn redo_len(&self) -> usize {
        self.future.len()
    }

    /// Restores the previous payload. Returns `false` when nothing to undo.
    pub fn undo(&mut self, current: &mut GeneratorPayload) -> bool {
        let Some(previous) = self.past.pop() else {
            return false;
        };
        self.future.push(std::mem::replace(current, previous));
        true
    }

    /// Re-applies the next payload. Returns `false` when nothing to redo.
    pub fn redo(&mut self, current: &mut GeneratorPayload) -> bool {
        let Some(next) = self.future.pop() else {
            return false;
        };
        self.past.push(std::mem::replace(current, next));
        true
    }

    /// Drops both stacks (new project / project load).
    pub fn clear(&mut self) {
        self.past.clear();
        self.future.clear();
    }
}

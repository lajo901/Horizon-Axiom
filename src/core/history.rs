#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockChange<T> {
    pub position: [i32; 3],
    pub before: T,
    pub after: T,
}

#[derive(Clone, Debug)]
pub struct EditHistory<T> {
    undo: Vec<Vec<BlockChange<T>>>,
    redo: Vec<Vec<BlockChange<T>>>,
    max_edits: usize,
    max_changes: usize,
    undo_changes: usize,
    redo_changes: usize,
}

impl<T: Clone> EditHistory<T> {
    pub fn new(max_edits: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            max_edits,
            max_changes: usize::MAX,
            undo_changes: 0,
            redo_changes: 0,
        }
    }

    pub fn with_limits(max_edits: usize, max_changes: usize) -> Self {
        Self {
            max_changes,
            ..Self::new(max_edits)
        }
    }

    pub fn record(&mut self, changes: Vec<BlockChange<T>>) {
        if changes.is_empty() || self.max_edits == 0 || changes.len() > self.max_changes {
            return;
        }
        self.redo.clear();
        self.redo_changes = 0;
        while self.undo.len() >= self.max_edits
            || self.undo_changes + changes.len() > self.max_changes
        {
            if self.undo.is_empty() {
                return;
            }
            self.undo_changes -= self.undo.remove(0).len();
        }
        self.undo_changes += changes.len();
        self.undo.push(changes);
    }

    pub fn undo(&mut self) -> Option<Vec<BlockChange<T>>> {
        let changes = self.undo.pop()?;
        self.undo_changes -= changes.len();
        self.redo_changes += changes.len();
        self.redo.push(changes.clone());
        Some(changes)
    }

    pub fn redo(&mut self) -> Option<Vec<BlockChange<T>>> {
        self.redo.pop().map(|changes| {
            self.redo_changes -= changes.len();
            self.undo_changes += changes.len();
            self.undo.push(changes.clone());
            changes
        })
    }

    pub fn next_undo(&self) -> Option<&[BlockChange<T>]> {
        self.undo.last().map(Vec::as_slice)
    }

    pub fn next_redo(&self) -> Option<&[BlockChange<T>]> {
        self.redo.last().map(Vec::as_slice)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

impl<T: Clone> Default for EditHistory<T> {
    fn default() -> Self {
        Self::new(64)
    }
}

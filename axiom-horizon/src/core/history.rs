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
}

impl<T: Clone> EditHistory<T> {
    pub fn new(max_edits: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            max_edits,
        }
    }

    pub fn record(&mut self, changes: Vec<BlockChange<T>>) {
        if changes.is_empty() || self.max_edits == 0 {
            return;
        }
        if self.undo.len() == self.max_edits {
            self.undo.remove(0);
        }
        self.undo.push(changes);
        self.redo.clear();
    }

    pub fn undo(&mut self) -> Option<Vec<BlockChange<T>>> {
        let changes = self.undo.pop()?;
        self.redo.push(changes.clone());
        Some(changes)
    }

    pub fn redo(&mut self) -> Option<Vec<BlockChange<T>>> {
        self.redo.pop().map(|changes| {
            self.undo.push(changes.clone());
            changes
        })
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

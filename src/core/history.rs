use super::EditOperation;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryDirection {
    Undo,
    Redo,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HistoryError {
    Disabled,
    TooManyChanges { requested: usize, limit: usize },
    OperationInFlight,
    NoMatchingOperationInFlight,
}

impl std::fmt::Display for HistoryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Disabled => f.write_str("history is disabled"),
            Self::TooManyChanges { requested, limit } => write!(
                f,
                "operation has {requested} block changes; history limit is {limit}"
            ),
            Self::OperationInFlight => f.write_str("history operation is already in flight"),
            Self::NoMatchingOperationInFlight => {
                f.write_str("history operation does not match the in-flight action")
            }
        }
    }
}

impl std::error::Error for HistoryError {}

#[derive(Clone, Debug)]
pub struct EditHistory<T> {
    undo: Vec<EditOperation<T>>,
    redo: Vec<EditOperation<T>>,
    max_edits: usize,
    max_changes: usize,
    undo_changes: usize,
    redo_changes: usize,
    in_flight: Option<(HistoryDirection, usize)>,
}

impl<T: Clone + Eq> EditHistory<T> {
    pub fn new(max_edits: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            max_edits,
            max_changes: usize::MAX,
            undo_changes: 0,
            redo_changes: 0,
            in_flight: None,
        }
    }

    pub fn with_limits(max_edits: usize, max_changes: usize) -> Self {
        Self {
            max_changes,
            ..Self::new(max_edits)
        }
    }

    pub fn ensure_can_record(&self, operation: &EditOperation<T>) -> Result<(), HistoryError> {
        if self.in_flight.is_some() {
            return Err(HistoryError::OperationInFlight);
        }
        let changes = operation.change_count();
        if self.max_edits == 0 {
            return Err(HistoryError::Disabled);
        }
        if changes > self.max_changes {
            return Err(HistoryError::TooManyChanges {
                requested: changes,
                limit: self.max_changes,
            });
        }

        let mut entries = self.undo.len() + 1;
        let mut total_changes = self.undo_changes.saturating_add(changes);
        for old in &self.undo {
            if entries <= self.max_edits && total_changes <= self.max_changes {
                break;
            }
            entries -= 1;
            total_changes -= old.change_count();
        }
        if entries > self.max_edits || total_changes > self.max_changes {
            return Err(HistoryError::OperationInFlight);
        }
        Ok(())
    }

    pub fn record(
        &mut self,
        operation: EditOperation<T>,
    ) -> Result<(), (HistoryError, EditOperation<T>)> {
        if let Err(error) = self.ensure_can_record(&operation) {
            return Err((error, operation));
        }

        self.redo.clear();
        self.redo_changes = 0;
        let changes = operation.change_count();
        while self.undo.len() + 1 > self.max_edits
            || self.undo_changes.saturating_add(changes) > self.max_changes
        {
            let Some(old) = self.undo.first() else {
                return Err((HistoryError::OperationInFlight, operation));
            };
            self.undo_changes -= old.change_count();
            self.undo.remove(0);
        }
        self.undo_changes += changes;
        self.undo.push(operation);
        Ok(())
    }

    pub fn take_undo(&mut self) -> Option<EditOperation<T>> {
        self.take(HistoryDirection::Undo)
    }

    pub fn take_redo(&mut self) -> Option<EditOperation<T>> {
        self.take(HistoryDirection::Redo)
    }

    pub fn restore_undo(
        &mut self,
        operation: EditOperation<T>,
    ) -> Result<(), (HistoryError, EditOperation<T>)> {
        self.finish(HistoryDirection::Undo, operation, false)
    }

    pub fn restore_redo(
        &mut self,
        operation: EditOperation<T>,
    ) -> Result<(), (HistoryError, EditOperation<T>)> {
        self.finish(HistoryDirection::Redo, operation, false)
    }

    pub fn complete_undo(
        &mut self,
        operation: EditOperation<T>,
    ) -> Result<(), (HistoryError, EditOperation<T>)> {
        self.finish(HistoryDirection::Undo, operation, true)
    }

    pub fn complete_redo(
        &mut self,
        operation: EditOperation<T>,
    ) -> Result<(), (HistoryError, EditOperation<T>)> {
        self.finish(HistoryDirection::Redo, operation, true)
    }

    pub fn next_undo(&self) -> Option<&EditOperation<T>> {
        self.undo.last()
    }

    pub fn next_redo(&self) -> Option<&EditOperation<T>> {
        self.redo.last()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn change_count(&self) -> usize {
        self.undo_changes + self.redo_changes + self.in_flight.map_or(0, |(_, count)| count)
    }

    pub fn edit_count(&self) -> usize {
        self.undo.len() + self.redo.len() + self.in_flight.map_or(0, |_| 1)
    }

    fn take(&mut self, direction: HistoryDirection) -> Option<EditOperation<T>> {
        if self.in_flight.is_some() {
            return None;
        }
        let operation = match direction {
            HistoryDirection::Undo => self.undo.pop()?,
            HistoryDirection::Redo => self.redo.pop()?,
        };
        let count = operation.change_count();
        match direction {
            HistoryDirection::Undo => self.undo_changes -= count,
            HistoryDirection::Redo => self.redo_changes -= count,
        }
        self.in_flight = Some((direction, count));
        Some(operation)
    }

    fn finish(
        &mut self,
        direction: HistoryDirection,
        operation: EditOperation<T>,
        complete: bool,
    ) -> Result<(), (HistoryError, EditOperation<T>)> {
        if self.in_flight.map(|(current, _)| current) != Some(direction) {
            return Err((HistoryError::NoMatchingOperationInFlight, operation));
        }
        let count = operation.change_count();
        let (_, in_flight_count) = self.in_flight.take().expect("flight was checked");
        debug_assert_eq!(in_flight_count, count);
        match (direction, complete) {
            (HistoryDirection::Undo, true) | (HistoryDirection::Redo, false) => {
                self.redo_changes += count;
                self.redo.push(operation);
            }
            (HistoryDirection::Redo, true) | (HistoryDirection::Undo, false) => {
                self.undo_changes += count;
                self.undo.push(operation);
            }
        }
        Ok(())
    }
}

impl<T: Clone + Eq> Default for EditHistory<T> {
    fn default() -> Self {
        Self::new(64)
    }
}

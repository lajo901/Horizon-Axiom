#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct WorldIdentity {
    dimension: String,
}

impl WorldIdentity {
    pub fn new(dimension: impl Into<String>) -> Self {
        Self {
            dimension: dimension.into(),
        }
    }

    pub fn dimension(&self) -> &str {
        &self.dimension
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OperationKind {
    FillSelection,
    Painter,
    Elevation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperationMetadata {
    pub kind: OperationKind,
    pub label: String,
}

impl OperationMetadata {
    pub fn new(kind: OperationKind, label: impl Into<String>) -> Self {
        Self {
            kind,
            label: label.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockChange<T> {
    pub position: [i32; 3],
    pub original: T,
    pub expected: T,
    pub replacement: T,
}

impl<T: Clone> BlockChange<T> {
    pub fn new(position: [i32; 3], original: T, replacement: T) -> Self {
        Self {
            position,
            expected: original.clone(),
            original,
            replacement,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedBlockChange<T> {
    pub position: [i32; 3],
    pub replacement: T,
}

impl<T> PlannedBlockChange<T> {
    pub const fn new(position: [i32; 3], replacement: T) -> Self {
        Self {
            position,
            replacement,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PlannedOperation<T> {
    world: WorldIdentity,
    metadata: OperationMetadata,
    changes: Vec<PlannedBlockChange<T>>,
}

impl<T> PlannedOperation<T> {
    pub fn new(
        world: WorldIdentity,
        metadata: OperationMetadata,
        mut changes: Vec<PlannedBlockChange<T>>,
    ) -> Result<Self, OperationBuildError> {
        validate_identity(&world, &metadata)?;
        validate_nonempty(changes.len())?;
        changes.sort_unstable_by_key(|change| {
            (change.position[0], change.position[2], change.position[1])
        });
        validate_unique_positions(changes.iter().map(|change| change.position))?;
        Ok(Self {
            world,
            metadata,
            changes,
        })
    }
}

#[derive(Clone, Debug)]
pub struct EditOperation<T> {
    world: WorldIdentity,
    metadata: OperationMetadata,
    changes: Vec<BlockChange<T>>,
    validated: bool,
}

impl<T: Clone + Eq> EditOperation<T> {
    pub fn new(
        world: WorldIdentity,
        metadata: OperationMetadata,
        mut changes: Vec<BlockChange<T>>,
    ) -> Result<Self, OperationBuildError> {
        validate_identity(&world, &metadata)?;
        validate_nonempty(changes.len())?;
        changes.sort_unstable_by_key(|change| {
            (change.position[0], change.position[2], change.position[1])
        });
        validate_unique_positions(changes.iter().map(|change| change.position))?;
        for change in &mut changes {
            if change.original == change.replacement {
                return Err(OperationBuildError::NoOpChange);
            }
            change.expected = change.original.clone();
        }
        Ok(Self {
            world,
            metadata,
            changes,
            validated: false,
        })
    }

    pub fn world(&self) -> &WorldIdentity {
        &self.world
    }

    pub fn metadata(&self) -> &OperationMetadata {
        &self.metadata
    }

    pub fn changes(&self) -> &[BlockChange<T>] {
        &self.changes
    }

    pub fn change_count(&self) -> usize {
        self.changes.len()
    }

    pub fn applied_subset(&self) -> Option<Self> {
        let changes = self
            .changes
            .iter()
            .filter(|change| change.expected == change.replacement)
            .cloned()
            .collect::<Vec<_>>();
        (!changes.is_empty()).then(|| Self {
            world: self.world.clone(),
            metadata: OperationMetadata::new(
                self.metadata.kind,
                format!("{} (partial)", self.metadata.label),
            ),
            changes,
            validated: false,
        })
    }
}

impl<T: Clone + Eq> PlannedOperation<T> {
    pub fn validate<W: OperationWorld<T>>(
        self,
        world: &mut W,
    ) -> Result<Option<EditOperation<T>>, OperationExecutionError> {
        let mut changes = Vec::with_capacity(self.changes.len());
        for planned in self.changes {
            let original = match world
                .read_block(&self.world, planned.position)
                .map_err(OperationExecutionError::World)?
            {
                Some(original) => original,
                None => match world
                    .in_world_bounds(&self.world, planned.position)
                    .map_err(OperationExecutionError::World)?
                {
                    Some(false) => {
                        return Err(OperationExecutionError::OutOfBounds(planned.position));
                    }
                    Some(true) => {
                        return Err(OperationExecutionError::Unavailable(planned.position));
                    }
                    None => {
                        return Err(OperationExecutionError::World(
                            "world bounds unavailable".into(),
                        ));
                    }
                },
            };
            if original != planned.replacement {
                changes.push(BlockChange::new(
                    planned.position,
                    original,
                    planned.replacement,
                ));
            }
        }
        if changes.is_empty() {
            return Ok(None);
        }
        Ok(Some(EditOperation {
            world: self.world,
            metadata: self.metadata,
            changes,
            validated: true,
        }))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperationTransition {
    Apply,
    Undo,
    Redo,
}

impl OperationTransition {
    fn target<T: Clone>(&self, change: &BlockChange<T>) -> T {
        match self {
            Self::Apply | Self::Redo => change.replacement.clone(),
            Self::Undo => change.original.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockWrite<T> {
    pub position: [i32; 3],
    pub expected: T,
    pub replacement: T,
}

pub trait OperationWorld<T: Clone + Eq> {
    fn in_world_bounds(
        &mut self,
        world: &WorldIdentity,
        position: [i32; 3],
    ) -> Result<Option<bool>, String>;

    fn read_block(
        &mut self,
        world: &WorldIdentity,
        position: [i32; 3],
    ) -> Result<Option<T>, String>;

    fn write_blocks(
        &mut self,
        world: &WorldIdentity,
        writes: &[BlockWrite<T>],
    ) -> Result<u64, String>;
}

pub fn execute_operation<T: Clone + Eq, W: OperationWorld<T>>(
    operation: &mut EditOperation<T>,
    transition: OperationTransition,
    world: &mut W,
) -> Result<u64, OperationExecutionError> {
    if transition != OperationTransition::Apply || !operation.validated {
        validate_expected(operation, world)?;
    }
    operation.validated = false;

    let mut writes = Vec::new();
    let mut write_indices = Vec::new();
    for (index, change) in operation.changes.iter().enumerate() {
        let replacement = transition.target(change);
        if change.expected != replacement {
            write_indices.push(index);
            writes.push(BlockWrite {
                position: change.position,
                expected: change.expected.clone(),
                replacement,
            });
        }
    }
    if writes.is_empty() {
        return Ok(0);
    }

    let reported = world
        .write_blocks(&operation.world, &writes)
        .map_err(OperationExecutionError::World)?;
    if reported == writes.len() as u64 {
        set_expected(operation, &write_indices, transition);
        return Ok(reported);
    }

    let mut candidates = Vec::new();
    for write in &writes {
        match world.read_block(&operation.world, write.position) {
            Ok(Some(state)) if state == write.replacement => candidates.push(BlockWrite {
                position: write.position,
                expected: write.replacement.clone(),
                replacement: write.expected.clone(),
            }),
            Ok(Some(state)) if state == write.expected => {}
            Ok(_) | Err(_) => {}
        }
    }

    let restored = if candidates.is_empty() {
        0
    } else {
        world
            .write_blocks(&operation.world, &candidates)
            .unwrap_or(0)
    };

    let mut remaining = 0usize;
    let mut unreadable = 0usize;
    for (&index, write) in write_indices.iter().zip(&writes) {
        match world.read_block(&operation.world, write.position) {
            Ok(Some(state)) if state == write.replacement => {
                operation.changes[index].expected = state;
                remaining += 1;
            }
            Ok(Some(state)) if state == write.expected => {
                operation.changes[index].expected = state;
            }
            Ok(_) | Err(_) => unreadable += 1,
        }
    }

    if remaining == 0 && unreadable == 0 {
        Err(OperationExecutionError::PartialRolledBack {
            requested: writes.len(),
            reported,
            restored: restored as usize,
        })
    } else {
        Err(OperationExecutionError::RollbackIncomplete {
            requested: writes.len(),
            reported,
            restored: restored as usize,
            remaining,
            unreadable,
        })
    }
}

fn validate_expected<T: Clone + Eq, W: OperationWorld<T>>(
    operation: &EditOperation<T>,
    world: &mut W,
) -> Result<(), OperationExecutionError> {
    for change in &operation.changes {
        let current = match world
            .read_block(&operation.world, change.position)
            .map_err(OperationExecutionError::World)?
        {
            Some(current) => current,
            None => match world
                .in_world_bounds(&operation.world, change.position)
                .map_err(OperationExecutionError::World)?
            {
                Some(false) => {
                    return Err(OperationExecutionError::OutOfBounds(change.position));
                }
                Some(true) => {
                    return Err(OperationExecutionError::Unavailable(change.position));
                }
                None => {
                    return Err(OperationExecutionError::World(
                        "world bounds unavailable".into(),
                    ));
                }
            },
        };
        if current != change.expected {
            return Err(OperationExecutionError::Conflict(change.position));
        }
    }
    Ok(())
}

fn set_expected<T: Clone + Eq>(
    operation: &mut EditOperation<T>,
    write_indices: &[usize],
    transition: OperationTransition,
) {
    for &index in write_indices {
        let change = &mut operation.changes[index];
        change.expected = transition.target(change);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OperationBuildError {
    EmptyDimension,
    EmptyLabel,
    EmptyOperation,
    DuplicatePosition([i32; 3]),
    NoOpChange,
}

impl std::fmt::Display for OperationBuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyDimension => f.write_str("operation dimension is empty"),
            Self::EmptyLabel => f.write_str("operation label is empty"),
            Self::EmptyOperation => f.write_str("operation has no changes"),
            Self::DuplicatePosition(position) => {
                write!(f, "operation contains duplicate block {position:?}")
            }
            Self::NoOpChange => f.write_str("operation contains an unchanged block"),
        }
    }
}

impl std::error::Error for OperationBuildError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OperationExecutionError {
    World(String),
    OutOfBounds([i32; 3]),
    Unavailable([i32; 3]),
    Conflict([i32; 3]),
    PartialRolledBack {
        requested: usize,
        reported: u64,
        restored: usize,
    },
    RollbackIncomplete {
        requested: usize,
        reported: u64,
        restored: usize,
        remaining: usize,
        unreadable: usize,
    },
}

impl std::fmt::Display for OperationExecutionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::World(error) => f.write_str(error),
            Self::OutOfBounds(position) => {
                write!(f, "block {position:?} is outside the world bounds")
            }
            Self::Unavailable(position) => write!(f, "block {position:?} is in an unloaded chunk"),
            Self::Conflict(position) => write!(f, "block {position:?} changed since planning"),
            Self::PartialRolledBack {
                requested,
                reported,
                restored,
            } => write!(
                f,
                "edit changed {reported} of {requested} requested blocks; restored {restored} and recorded no operation"
            ),
            Self::RollbackIncomplete {
                requested,
                reported,
                restored,
                remaining,
                unreadable,
            } => write!(
                f,
                "edit changed {reported} of {requested} requested blocks; restored {restored}, {remaining} remain applied, and {unreadable} could not be verified"
            ),
        }
    }
}

impl std::error::Error for OperationExecutionError {}

fn validate_identity(
    world: &WorldIdentity,
    metadata: &OperationMetadata,
) -> Result<(), OperationBuildError> {
    if world.dimension.trim().is_empty() {
        return Err(OperationBuildError::EmptyDimension);
    }
    if metadata.label.trim().is_empty() {
        return Err(OperationBuildError::EmptyLabel);
    }
    Ok(())
}

fn validate_nonempty(count: usize) -> Result<(), OperationBuildError> {
    if count == 0 {
        Err(OperationBuildError::EmptyOperation)
    } else {
        Ok(())
    }
}

fn validate_unique_positions(
    positions: impl IntoIterator<Item = [i32; 3]>,
) -> Result<(), OperationBuildError> {
    let mut previous = None;
    for position in positions {
        if previous == Some(position) {
            return Err(OperationBuildError::DuplicatePosition(position));
        }
        previous = Some(position);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        BlockChange, EditOperation, OperationExecutionError, OperationKind, OperationMetadata,
        OperationTransition, OperationWorld, PlannedBlockChange, PlannedOperation, WorldIdentity,
        execute_operation,
    };
    use crate::core::EditHistory;
    use std::collections::{HashMap, VecDeque};

    #[derive(Default)]
    struct FakeWorld {
        blocks: HashMap<[i32; 3], u8>,
        write_limits: VecDeque<usize>,
    }

    impl OperationWorld<u8> for FakeWorld {
        fn in_world_bounds(
            &mut self,
            _: &WorldIdentity,
            position: [i32; 3],
        ) -> Result<Option<bool>, String> {
            Ok(Some(
                (-30_000_000..=30_000_000).contains(&position[0])
                    && (-2_048..=4_096).contains(&position[1])
                    && (-30_000_000..=30_000_000).contains(&position[2]),
            ))
        }

        fn read_block(
            &mut self,
            _: &WorldIdentity,
            position: [i32; 3],
        ) -> Result<Option<u8>, String> {
            Ok(self.blocks.get(&position).copied())
        }

        fn write_blocks(
            &mut self,
            _: &WorldIdentity,
            writes: &[super::BlockWrite<u8>],
        ) -> Result<u64, String> {
            let limit = self.write_limits.pop_front().unwrap_or(usize::MAX);
            let mut changed = 0;
            for write in writes {
                if changed >= limit {
                    break;
                }
                if self.blocks.get(&write.position) == Some(&write.expected)
                    && write.expected != write.replacement
                {
                    self.blocks.insert(write.position, write.replacement);
                    changed += 1;
                }
            }
            Ok(changed as u64)
        }
    }

    fn world_identity() -> WorldIdentity {
        WorldIdentity::new("minecraft:overworld")
    }

    fn metadata() -> OperationMetadata {
        OperationMetadata::new(OperationKind::Painter, "Painter")
    }

    fn plan(changes: &[([i32; 3], u8)]) -> PlannedOperation<u8> {
        PlannedOperation::new(
            world_identity(),
            metadata(),
            changes
                .iter()
                .map(|(position, replacement)| PlannedBlockChange::new(*position, *replacement))
                .collect(),
        )
        .unwrap()
    }

    fn apply_plan(world: &mut FakeWorld, plan: PlannedOperation<u8>) -> EditOperation<u8> {
        let mut operation = plan.validate(world).unwrap().unwrap();
        execute_operation(&mut operation, OperationTransition::Apply, world).unwrap();
        operation
    }

    #[test]
    fn operation_construction_tracks_original_expected_and_replacement() {
        let operation = EditOperation::new(
            world_identity(),
            metadata(),
            vec![BlockChange::new([1, 2, 3], 4_u8, 5_u8)],
        )
        .unwrap();
        let change = &operation.changes()[0];
        assert_eq!(change.original, 4);
        assert_eq!(change.expected, 4);
        assert_eq!(change.replacement, 5);
        assert_eq!(operation.world().dimension(), "minecraft:overworld");
        assert_eq!(operation.metadata().label, "Painter");
    }

    #[test]
    fn empty_operations_are_rejected() {
        assert_eq!(
            PlannedOperation::<u8>::new(world_identity(), metadata(), Vec::new()).unwrap_err(),
            super::OperationBuildError::EmptyOperation
        );
        assert_eq!(
            EditOperation::<u8>::new(world_identity(), metadata(), Vec::new()).unwrap_err(),
            super::OperationBuildError::EmptyOperation
        );
    }

    #[test]
    fn duplicate_coordinates_are_rejected() {
        let result = PlannedOperation::new(
            world_identity(),
            metadata(),
            vec![
                PlannedBlockChange::new([0, 1, 0], 1_u8),
                PlannedBlockChange::new([0, 1, 0], 2_u8),
            ],
        );
        assert_eq!(
            result.unwrap_err(),
            super::OperationBuildError::DuplicatePosition([0, 1, 0])
        );
    }

    #[test]
    fn validation_rejects_positions_outside_world_bounds() {
        let mut world = FakeWorld::default();
        assert!(matches!(
            PlannedOperation::new(
                world_identity(),
                metadata(),
                vec![PlannedBlockChange::new([30_000_001, 0, 0], 1_u8)],
            )
            .unwrap()
            .validate(&mut world),
            Err(OperationExecutionError::OutOfBounds([30_000_001, 0, 0]))
        ));
    }

    #[test]
    fn validation_rejects_unloaded_blocks() {
        let mut world = FakeWorld::default();
        assert!(matches!(
            plan(&[([0, 1, 0], 1)]).validate(&mut world),
            Err(OperationExecutionError::Unavailable([0, 1, 0]))
        ));
    }

    #[test]
    fn validation_skips_blocks_that_already_match() {
        let mut world = FakeWorld::default();
        world.blocks.insert([0, 1, 0], 3);
        assert!(
            plan(&[([0, 1, 0], 3)])
                .validate(&mut world)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn history_registration_undo_and_redo_use_shared_operation() {
        let mut world = FakeWorld::default();
        world.blocks.insert([0, 1, 0], 2);
        let operation = apply_plan(&mut world, plan(&[([0, 1, 0], 7)]));
        let mut history = EditHistory::with_limits(8, 16);
        history.record(operation).unwrap();
        assert_eq!(history.change_count(), 1);

        let mut operation = history.take_undo().unwrap();
        assert_eq!(operation.changes()[0].expected, 7);
        assert_eq!(
            execute_operation(&mut operation, OperationTransition::Undo, &mut world).unwrap(),
            1
        );
        history.complete_undo(operation).unwrap();
        assert_eq!(world.blocks[&[0, 1, 0]], 2);

        let mut operation = history.take_redo().unwrap();
        execute_operation(&mut operation, OperationTransition::Redo, &mut world).unwrap();
        history.complete_redo(operation).unwrap();
        assert_eq!(world.blocks[&[0, 1, 0]], 7);
        assert!(history.can_undo());
        assert!(!history.can_redo());
    }

    #[test]
    fn history_conflict_leaves_operation_available() {
        let mut world = FakeWorld::default();
        world.blocks.insert([0, 0, 0], 1);
        let operation = apply_plan(&mut world, plan(&[([0, 0, 0], 2)]));
        let mut history = EditHistory::default();
        history.record(operation).unwrap();
        world.blocks.insert([0, 0, 0], 9);

        let mut operation = history.take_undo().unwrap();
        assert_eq!(
            execute_operation(&mut operation, OperationTransition::Undo, &mut world),
            Err(OperationExecutionError::Conflict([0, 0, 0]))
        );
        history.restore_undo(operation).unwrap();
        assert!(history.can_undo());
        assert_eq!(world.blocks[&[0, 0, 0]], 9);
    }

    #[test]
    fn new_history_entry_invalidates_redo() {
        let mut world = FakeWorld::default();
        world.blocks.insert([0, 0, 0], 1);
        world.blocks.insert([1, 0, 0], 3);
        let mut history = EditHistory::default();
        let first = apply_plan(&mut world, plan(&[([0, 0, 0], 2)]));
        history.record(first).unwrap();
        let mut undone = history.take_undo().unwrap();
        execute_operation(&mut undone, OperationTransition::Undo, &mut world).unwrap();
        history.complete_undo(undone).unwrap();
        assert!(history.can_redo());

        let second = apply_plan(&mut world, plan(&[([1, 0, 0], 4)]));
        history.record(second).unwrap();
        assert!(!history.can_redo());
    }

    #[test]
    fn history_rejects_oversized_entries_and_respects_both_limits() {
        let mut world = FakeWorld::default();
        let positions = [[0, 0, 0], [1, 0, 0], [2, 0, 0], [3, 0, 0]];
        for (index, position) in positions.into_iter().enumerate() {
            world.blocks.insert(position, index as u8);
        }
        let mut history = EditHistory::with_limits(2, 3);
        let first = apply_plan(&mut world, plan(&[([0, 0, 0], 10), ([1, 0, 0], 11)]));
        history.record(first).unwrap();
        let second = apply_plan(&mut world, plan(&[([2, 0, 0], 12), ([3, 0, 0], 13)]));
        history.record(second).unwrap();
        assert_eq!(history.edit_count(), 1);
        assert_eq!(history.change_count(), 2);

        let too_large = EditOperation::new(
            world_identity(),
            metadata(),
            vec![
                BlockChange::new([0, 0, 0], 0_u8, 1_u8),
                BlockChange::new([1, 0, 0], 1_u8, 2_u8),
                BlockChange::new([2, 0, 0], 2_u8, 3_u8),
                BlockChange::new([3, 0, 0], 3_u8, 4_u8),
            ],
        )
        .unwrap();
        let Err((error, _)) = history.record(too_large) else {
            panic!("oversized history entry was accepted");
        };
        assert_eq!(
            error,
            crate::core::HistoryError::TooManyChanges {
                requested: 4,
                limit: 3
            }
        );
        assert_eq!(history.edit_count(), 1);
        assert_eq!(history.change_count(), 2);
    }

    #[test]
    fn history_edit_limit_evicts_the_oldest_entry() {
        let mut world = FakeWorld::default();
        world.blocks.insert([0, 0, 0], 1);
        world.blocks.insert([1, 0, 0], 2);
        let mut history = EditHistory::with_limits(1, 8);
        let first = apply_plan(&mut world, plan(&[([0, 0, 0], 5)]));
        history.record(first).unwrap();
        let second = apply_plan(&mut world, plan(&[([1, 0, 0], 6)]));
        history.record(second).unwrap();

        assert_eq!(history.edit_count(), 1);
        assert_eq!(history.change_count(), 1);
        assert_eq!(
            history.next_undo().unwrap().changes()[0].position,
            [1, 0, 0]
        );
    }

    #[test]
    fn partial_application_is_rolled_back_before_it_is_recorded() {
        let mut world = FakeWorld::default();
        world.blocks.insert([0, 0, 0], 1);
        world.blocks.insert([1, 0, 0], 2);
        world.write_limits.extend([1, usize::MAX]);
        let mut operation = plan(&[([0, 0, 0], 8), ([1, 0, 0], 9)])
            .validate(&mut world)
            .unwrap()
            .unwrap();

        assert!(matches!(
            execute_operation(&mut operation, OperationTransition::Apply, &mut world),
            Err(OperationExecutionError::PartialRolledBack {
                requested: 2,
                reported: 1,
                restored: 1
            })
        ));
        assert_eq!(world.blocks[&[0, 0, 0]], 1);
        assert_eq!(world.blocks[&[1, 0, 0]], 2);
        assert!(operation.applied_subset().is_none());
    }

    #[test]
    fn incomplete_partial_rollback_exposes_only_confirmed_residual_changes() {
        let mut world = FakeWorld::default();
        world.blocks.insert([0, 0, 0], 1);
        world.blocks.insert([1, 0, 0], 2);
        world.write_limits.extend([1, 0]);
        let mut operation = plan(&[([0, 0, 0], 8), ([1, 0, 0], 9)])
            .validate(&mut world)
            .unwrap()
            .unwrap();

        assert!(matches!(
            execute_operation(&mut operation, OperationTransition::Apply, &mut world),
            Err(OperationExecutionError::RollbackIncomplete {
                requested: 2,
                reported: 1,
                restored: 0,
                remaining: 1,
                unreadable: 0
            })
        ));
        let residual = operation.applied_subset().unwrap();
        assert_eq!(residual.change_count(), 1);
        assert_eq!(residual.changes()[0].position, [0, 0, 0]);

        let mut history = EditHistory::default();
        history.record(residual).unwrap();
        let mut retained = history.take_undo().unwrap();
        execute_operation(&mut retained, OperationTransition::Undo, &mut world).unwrap();
        history.complete_undo(retained).unwrap();
        assert_eq!(world.blocks[&[0, 0, 0]], 1);
        assert_eq!(world.blocks[&[1, 0, 0]], 2);
    }
}

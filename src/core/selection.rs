#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BlockPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BlockPos {
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    pub first: BlockPos,
    pub second: BlockPos,
}

impl Selection {
    pub const fn new(first: BlockPos, second: BlockPos) -> Self {
        Self { first, second }
    }

    pub fn bounds(self) -> SelectionBounds {
        SelectionBounds {
            min: BlockPos::new(
                self.first.x.min(self.second.x),
                self.first.y.min(self.second.y),
                self.first.z.min(self.second.z),
            ),
            max: BlockPos::new(
                self.first.x.max(self.second.x),
                self.first.y.max(self.second.y),
                self.first.z.max(self.second.z),
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectionBounds {
    pub min: BlockPos,
    pub max: BlockPos,
}

impl SelectionBounds {
    pub fn contains(self, pos: BlockPos) -> bool {
        pos.x >= self.min.x
            && pos.x <= self.max.x
            && pos.y >= self.min.y
            && pos.y <= self.max.y
            && pos.z >= self.min.z
            && pos.z <= self.max.z
    }

    pub fn volume(self) -> Option<u64> {
        if self.max.x < self.min.x || self.max.y < self.min.y || self.max.z < self.min.z {
            return None;
        }
        let size =
            |min: i32, max: i32| (max >= min).then(|| (i64::from(max) - i64::from(min) + 1) as u64);
        let x = size(self.min.x, self.max.x)?;
        let y = size(self.min.y, self.max.y)?;
        let z = size(self.min.z, self.max.z)?;
        x.checked_mul(y)?.checked_mul(z)
    }
}

pub const MAX_SELECTION_REGIONS: usize = 256;
pub const MAX_SELECTION_VOLUME: u64 = 1_048_576;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionOperation {
    Replace,
    Add,
    Subtract,
    Intersect,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SelectionError {
    InvalidBounds,
    InvalidTransform,
    TooManyRegions { limit: usize },
    VolumeLimit { limit: u64 },
    CoordinateOverflow,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SelectionSet {
    regions: Vec<SelectionBounds>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExplicitBlockSet {
    blocks: std::collections::BTreeSet<BlockPosKey>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct BlockPosKey(i32, i32, i32);

impl ExplicitBlockSet {
    pub fn from_positions(
        positions: impl IntoIterator<Item = BlockPos>,
    ) -> Result<Self, SelectionError> {
        let mut blocks = std::collections::BTreeSet::new();
        for p in positions {
            blocks.insert(BlockPosKey(p.x, p.y, p.z));
            if blocks.len() as u64 > MAX_SELECTION_VOLUME {
                return Err(SelectionError::VolumeLimit {
                    limit: MAX_SELECTION_VOLUME,
                });
            }
        }
        Ok(Self { blocks })
    }
    pub fn contains(&self, p: BlockPos) -> bool {
        self.blocks.contains(&BlockPosKey(p.x, p.y, p.z))
    }
    pub fn volume(&self) -> u64 {
        self.blocks.len() as u64
    }
    pub fn iter(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.blocks.iter().map(|p| BlockPos::new(p.0, p.1, p.2))
    }
    pub fn bounds(&self) -> Option<SelectionBounds> {
        let mut iter = self.iter();
        let first = iter.next()?;
        Some(iter.fold(
            SelectionBounds {
                min: first,
                max: first,
            },
            |b, p| SelectionBounds {
                min: BlockPos::new(b.min.x.min(p.x), b.min.y.min(p.y), b.min.z.min(p.z)),
                max: BlockPos::new(b.max.x.max(p.x), b.max.y.max(p.y), b.max.z.max(p.z)),
            },
        ))
    }
    pub fn combine(&self, other: &Self, operation: SelectionOperation) -> Self {
        let blocks = match operation {
            SelectionOperation::Replace => other.blocks.clone(),
            SelectionOperation::Add => self.blocks.union(&other.blocks).copied().collect(),
            SelectionOperation::Subtract => {
                self.blocks.difference(&other.blocks).copied().collect()
            }
            SelectionOperation::Intersect => {
                self.blocks.intersection(&other.blocks).copied().collect()
            }
        };
        Self { blocks }
    }
}

impl SelectionSet {
    pub fn empty() -> Self {
        Self::default()
    }
    pub fn from_bounds(bounds: SelectionBounds) -> Result<Self, SelectionError> {
        Self::from_regions(vec![bounds])
    }
    pub fn from_regions(regions: Vec<SelectionBounds>) -> Result<Self, SelectionError> {
        let mut output = Vec::new();
        for region in regions {
            insert_disjoint(&mut output, region)?;
        }
        let result = Self { regions: output };
        result.validate_limits()?;
        Ok(result)
    }
    pub fn regions(&self) -> &[SelectionBounds] {
        &self.regions
    }
    pub fn is_empty(&self) -> bool {
        self.regions.is_empty()
    }
    pub fn bounds(&self) -> Option<SelectionBounds> {
        let first = *self.regions.first()?;
        Some(
            self.regions
                .iter()
                .skip(1)
                .fold(first, |a, b| SelectionBounds {
                    min: BlockPos::new(
                        a.min.x.min(b.min.x),
                        a.min.y.min(b.min.y),
                        a.min.z.min(b.min.z),
                    ),
                    max: BlockPos::new(
                        a.max.x.max(b.max.x),
                        a.max.y.max(b.max.y),
                        a.max.z.max(b.max.z),
                    ),
                }),
        )
    }
    pub fn volume(&self) -> Result<u64, SelectionError> {
        self.regions.iter().try_fold(0_u64, |sum, r| {
            sum.checked_add(r.volume().ok_or(SelectionError::InvalidBounds)?)
                .ok_or(SelectionError::VolumeLimit {
                    limit: MAX_SELECTION_VOLUME,
                })
        })
    }
    pub fn contains(&self, pos: BlockPos) -> bool {
        self.regions.iter().any(|r| r.contains(pos))
    }
    pub fn iter(&self, max_positions: u64) -> Result<SelectionIter<'_>, SelectionError> {
        let volume = self.volume()?;
        if volume > max_positions {
            return Err(SelectionError::VolumeLimit {
                limit: max_positions,
            });
        }
        Ok(SelectionIter {
            regions: &self.regions,
            region: 0,
            x: 0,
            y: 0,
            z: 0,
            started: false,
        })
    }
    pub fn combine(
        &self,
        other: &Self,
        operation: SelectionOperation,
    ) -> Result<Self, SelectionError> {
        match operation {
            SelectionOperation::Replace => Ok(other.clone()),
            SelectionOperation::Add => {
                Self::from_regions(self.regions.iter().chain(&other.regions).copied().collect())
            }
            SelectionOperation::Subtract => {
                let mut current = self.regions.clone();
                for cut in &other.regions {
                    current = current
                        .into_iter()
                        .flat_map(|r| subtract_region(r, *cut))
                        .collect();
                }
                Self::from_regions(current)
            }
            SelectionOperation::Intersect => {
                let mut regions = Vec::new();
                for a in &self.regions {
                    for b in &other.regions {
                        if let Some(i) = intersection(*a, *b) {
                            regions.push(i);
                        }
                    }
                }
                Self::from_regions(regions)
            }
        }
    }
    pub fn expand(&self, amount: i32) -> Result<Self, SelectionError> {
        if amount < 0 {
            return Err(SelectionError::InvalidTransform);
        }
        self.transform(i64::from(amount))
    }
    pub fn shrink(&self, amount: i32) -> Result<Self, SelectionError> {
        if amount < 0 {
            return Err(SelectionError::InvalidTransform);
        }
        self.transform(-i64::from(amount))
    }
    pub fn offset(&self, delta: BlockPos) -> Result<Self, SelectionError> {
        let mut regions = Vec::with_capacity(self.regions.len());
        for r in &self.regions {
            regions.push(SelectionBounds {
                min: checked_pos(r.min, delta)?,
                max: checked_pos(r.max, delta)?,
            });
        }
        Self::from_regions(regions)
    }
    fn transform(&self, amount: i64) -> Result<Self, SelectionError> {
        let mut regions = Vec::new();
        for r in &self.regions {
            let min = [
                i64::from(r.min.x) - amount,
                i64::from(r.min.y) - amount,
                i64::from(r.min.z) - amount,
            ];
            let max = [
                i64::from(r.max.x) + amount,
                i64::from(r.max.y) + amount,
                i64::from(r.max.z) + amount,
            ];
            if amount < 0 && (min[0] > max[0] || min[1] > max[1] || min[2] > max[2]) {
                continue;
            }
            if min
                .iter()
                .any(|v| *v < i64::from(i32::MIN) || *v > i64::from(i32::MAX))
                || max
                    .iter()
                    .any(|v| *v < i64::from(i32::MIN) || *v > i64::from(i32::MAX))
            {
                return Err(SelectionError::CoordinateOverflow);
            }
            let min = BlockPos::new(min[0] as i32, min[1] as i32, min[2] as i32);
            let max = BlockPos::new(max[0] as i32, max[1] as i32, max[2] as i32);
            if amount >= 0 || max.x >= min.x && max.y >= min.y && max.z >= min.z {
                regions.push(SelectionBounds { min, max });
            }
        }
        Self::from_regions(regions)
    }
    fn validate_limits(&self) -> Result<(), SelectionError> {
        if self.regions.len() > MAX_SELECTION_REGIONS {
            return Err(SelectionError::TooManyRegions {
                limit: MAX_SELECTION_REGIONS,
            });
        }
        if self.volume()? > MAX_SELECTION_VOLUME {
            return Err(SelectionError::VolumeLimit {
                limit: MAX_SELECTION_VOLUME,
            });
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct SelectionIter<'a> {
    regions: &'a [SelectionBounds],
    region: usize,
    x: i64,
    y: i64,
    z: i64,
    started: bool,
}
impl Iterator for SelectionIter<'_> {
    type Item = BlockPos;
    fn next(&mut self) -> Option<BlockPos> {
        loop {
            let r = *self.regions.get(self.region)?;
            if !self.started {
                self.x = i64::from(r.min.x);
                self.y = i64::from(r.min.y);
                self.z = i64::from(r.min.z);
                self.started = true;
            }
            let out = BlockPos::new(self.x as i32, self.y as i32, self.z as i32);
            if self.x < i64::from(r.max.x) {
                self.x += 1
            } else {
                self.x = i64::from(r.min.x);
                if self.z < i64::from(r.max.z) {
                    self.z += 1
                } else {
                    self.z = i64::from(r.min.z);
                    if self.y < i64::from(r.max.y) {
                        self.y += 1
                    } else {
                        self.region += 1;
                        self.started = false;
                    }
                }
            }
            return Some(out);
        }
    }
}

fn checked_pos(a: BlockPos, b: BlockPos) -> Result<BlockPos, SelectionError> {
    Ok(BlockPos::new(
        a.x.checked_add(b.x)
            .ok_or(SelectionError::CoordinateOverflow)?,
        a.y.checked_add(b.y)
            .ok_or(SelectionError::CoordinateOverflow)?,
        a.z.checked_add(b.z)
            .ok_or(SelectionError::CoordinateOverflow)?,
    ))
}
fn intersection(a: SelectionBounds, b: SelectionBounds) -> Option<SelectionBounds> {
    let min = BlockPos::new(
        a.min.x.max(b.min.x),
        a.min.y.max(b.min.y),
        a.min.z.max(b.min.z),
    );
    let max = BlockPos::new(
        a.max.x.min(b.max.x),
        a.max.y.min(b.max.y),
        a.max.z.min(b.max.z),
    );
    (max.x >= min.x && max.y >= min.y && max.z >= min.z).then_some(SelectionBounds { min, max })
}
fn subtract_region(a: SelectionBounds, b: SelectionBounds) -> Vec<SelectionBounds> {
    let Some(i) = intersection(a, b) else {
        return vec![a];
    };
    let mut out = Vec::with_capacity(6);
    let mut push = |min: BlockPos, max: BlockPos| {
        if max.x >= min.x && max.y >= min.y && max.z >= min.z {
            out.push(SelectionBounds { min, max });
        }
    };
    if a.min.x < i.min.x {
        push(a.min, BlockPos::new(i.min.x - 1, a.max.y, a.max.z));
    }
    if i.max.x < a.max.x {
        push(BlockPos::new(i.max.x + 1, a.min.y, a.min.z), a.max);
    }
    let x0 = i.min.x;
    let x1 = i.max.x;
    if a.min.y < i.min.y {
        push(
            BlockPos::new(x0, a.min.y, a.min.z),
            BlockPos::new(x1, i.min.y - 1, a.max.z),
        );
    }
    if i.max.y < a.max.y {
        push(
            BlockPos::new(x0, i.max.y + 1, a.min.z),
            BlockPos::new(x1, a.max.y, a.max.z),
        );
    }
    if a.min.z < i.min.z {
        push(
            BlockPos::new(x0, i.min.y, a.min.z),
            BlockPos::new(x1, i.max.y, i.min.z - 1),
        );
    }
    if i.max.z < a.max.z {
        push(
            BlockPos::new(x0, i.min.y, i.max.z + 1),
            BlockPos::new(x1, i.max.y, a.max.z),
        );
    }
    out
}
fn insert_disjoint(
    out: &mut Vec<SelectionBounds>,
    region: SelectionBounds,
) -> Result<(), SelectionError> {
    if region.volume().is_none() {
        return Err(SelectionError::InvalidBounds);
    }
    let mut pending = vec![region];
    for old in out.iter() {
        pending = pending
            .into_iter()
            .flat_map(|r| subtract_region(r, *old))
            .collect();
    }
    out.extend(pending);
    out.sort_by_key(|r| (r.min.x, r.min.y, r.min.z, r.max.x, r.max.y, r.max.z));
    if out.len() > MAX_SELECTION_REGIONS {
        return Err(SelectionError::TooManyRegions {
            limit: MAX_SELECTION_REGIONS,
        });
    }
    Ok(())
}

#[cfg(test)]
mod set_tests {
    use super::*;
    fn b(x0: i32, x1: i32) -> SelectionBounds {
        SelectionBounds {
            min: BlockPos::new(x0, 0, 0),
            max: BlockPos::new(x1, 0, 0),
        }
    }
    #[test]
    fn empty_single_and_lazy_iteration() {
        let e = SelectionSet::empty();
        assert!(e.is_empty());
        let s = SelectionSet::from_bounds(b(0, 2)).unwrap();
        assert_eq!(s.volume().unwrap(), 3);
        assert_eq!(
            s.iter(3).unwrap().collect::<Vec<_>>(),
            (0..3).map(|x| BlockPos::new(x, 0, 0)).collect::<Vec<_>>()
        );
    }
    #[test]
    fn add_subtract_intersect_and_replace_are_exact() {
        let a = SelectionSet::from_bounds(b(0, 4)).unwrap();
        let c = SelectionSet::from_bounds(b(2, 6)).unwrap();
        let add = a.combine(&c, SelectionOperation::Add).unwrap();
        assert_eq!(add.volume().unwrap(), 7);
        let sub = a.combine(&c, SelectionOperation::Subtract).unwrap();
        assert_eq!(
            sub.iter(10).unwrap().collect::<Vec<_>>(),
            vec![BlockPos::new(0, 0, 0), BlockPos::new(1, 0, 0)]
        );
        let i = a.combine(&c, SelectionOperation::Intersect).unwrap();
        assert_eq!(i.volume().unwrap(), 3);
        assert_eq!(a.combine(&c, SelectionOperation::Replace).unwrap(), c);
    }
    #[test]
    fn transforms_check_overflow_and_empty_shrink() {
        let s = SelectionSet::from_bounds(b(0, 2)).unwrap();
        assert_eq!(s.expand(1).unwrap().volume().unwrap(), 45);
        assert_eq!(s.shrink(2).unwrap().volume().unwrap(), 0);
        let edge = SelectionSet::from_bounds(SelectionBounds {
            min: BlockPos::new(i32::MAX, 0, 0),
            max: BlockPos::new(i32::MAX, 0, 0),
        })
        .unwrap();
        assert_eq!(
            edge.offset(BlockPos::new(1, 0, 0)),
            Err(SelectionError::CoordinateOverflow)
        );
    }
    #[test]
    fn adjacent_regions_have_no_duplicate_blocks() {
        let a = SelectionSet::from_regions(vec![b(0, 1), b(2, 3)]).unwrap();
        assert_eq!(a.regions().len(), 2);
        assert_eq!(a.volume().unwrap(), 4);
    }

    #[test]
    fn explicit_block_sets_are_sorted_unique_and_support_boolean_ops() {
        let a = ExplicitBlockSet::from_positions([
            BlockPos::new(-1, 0, 0),
            BlockPos::new(0, 0, 0),
            BlockPos::new(0, 0, 0),
        ])
        .unwrap();
        let b = ExplicitBlockSet::from_positions([BlockPos::new(0, 0, 0)]).unwrap();
        assert_eq!(a.volume(), 2);
        assert_eq!(
            a.iter().collect::<Vec<_>>(),
            vec![BlockPos::new(-1, 0, 0), BlockPos::new(0, 0, 0)]
        );
        assert_eq!(a.combine(&b, SelectionOperation::Intersect).volume(), 1);
        assert_eq!(a.combine(&b, SelectionOperation::Subtract).volume(), 1);
    }
    #[test]
    fn selection_region_and_iteration_limits_are_explicit() {
        let regions = (0..=MAX_SELECTION_REGIONS as i32)
            .map(|x| SelectionBounds {
                min: BlockPos::new(x * 2, 0, 0),
                max: BlockPos::new(x * 2, 0, 0),
            })
            .collect();
        assert!(matches!(
            SelectionSet::from_regions(regions),
            Err(SelectionError::TooManyRegions { .. })
        ));
        let s = SelectionSet::from_bounds(b(0, 2)).unwrap();
        assert_eq!(
            s.iter(2).unwrap_err(),
            SelectionError::VolumeLimit { limit: 2 }
        );
    }
}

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
        let size =
            |min: i32, max: i32| (max >= min).then(|| (i64::from(max) - i64::from(min) + 1) as u64);
        let x = size(self.min.x, self.max.x)?;
        let y = size(self.min.y, self.max.y)?;
        let z = size(self.min.z, self.max.z)?;
        x.checked_mul(y)?.checked_mul(z)
    }
}

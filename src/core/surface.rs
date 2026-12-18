pub fn surface_top_block_y(first_free_y: i32) -> Option<i32> {
    first_free_y.checked_sub(1)
}

#[cfg(test)]
mod tests {
    use super::surface_top_block_y;

    #[test]
    fn maps_first_free_height_to_top_block() {
        assert_eq!(surface_top_block_y(64), Some(63));
    }

    #[test]
    fn rejects_underflow() {
        assert_eq!(surface_top_block_y(i32::MIN), None);
    }
}

/// Pre-rendered squircle RGBA icon assets generated at compile time by `build.rs`.
/// Zero image decoding runs at runtime, keeping binary size and resident RAM minimal.

pub const TRAY_ICON_SIZE: u32 = 32;
pub const WINDOW_ICON_SIZE: u32 = 64;
pub const HEADER_ICON_SIZE: u32 = 96;

pub const TRAY_ICON_RGBA: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/tray_32.rgba"));
pub const WINDOW_ICON_RGBA: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/window_64.rgba"));
pub const HEADER_ICON_RGBA: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/header_96.rgba"));

pub fn tray_icon_rgba() -> Vec<u8> {
    TRAY_ICON_RGBA.to_vec()
}

pub fn window_icon_rgba() -> Vec<u8> {
    WINDOW_ICON_RGBA.to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prerendered_rgba_assets_have_exact_dimensions_and_squircle_alpha() {
        assert_eq!(TRAY_ICON_RGBA.len(), (TRAY_ICON_SIZE * TRAY_ICON_SIZE * 4) as usize);
        assert_eq!(
            WINDOW_ICON_RGBA.len(),
            (WINDOW_ICON_SIZE * WINDOW_ICON_SIZE * 4) as usize
        );
        assert_eq!(
            HEADER_ICON_RGBA.len(),
            (HEADER_ICON_SIZE * HEADER_ICON_SIZE * 4) as usize
        );

        // Top-left corner (0, 0) must be transparent due to squircle mask.
        assert_eq!(HEADER_ICON_RGBA[3], 0);
        // Center pixel must be fully opaque.
        let center_idx = (((HEADER_ICON_SIZE / 2) * HEADER_ICON_SIZE + (HEADER_ICON_SIZE / 2)) * 4) as usize;
        assert_eq!(HEADER_ICON_RGBA[center_idx + 3], 255);
    }
}

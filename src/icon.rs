//! Small native tray icon, generated in memory. No GUI or image dependencies.
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, DestroyIcon, GetSystemMetrics, HICON, SM_CXSMICON,
};

/// An owned HICON. Keep it alive while the shell and window class use it.
pub struct Icon(HICON);

impl Icon {
    pub fn new() -> Option<Self> {
        let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.clamp(16, 64) as usize;
        Self::at_size(size)
    }

    fn at_size(size: usize) -> Option<Self> {
        let mut resource = icon_resource(size);
        // SAFETY: u32 storage is DWORD-aligned, contains a complete RT_ICON
        // DIB (header, BGRA XOR bitmap, one-bit AND mask), and is alive
        // throughout the call. The returned icon is independently owned.
        let handle = unsafe {
            CreateIconFromResourceEx(
                resource.as_mut_ptr().cast(),
                (resource.len() * 4) as u32,
                1,
                0x0003_0000,
                size as i32,
                size as i32,
                0,
            )
        };
        if handle.is_null() { None } else { Some(Self(handle)) }
    }

    pub fn handle(&self) -> HICON {
        self.0
    }
}

impl Drop for Icon {
    fn drop(&mut self) {
        // SAFETY: this is a non-shared icon owned by us, released exactly once.
        unsafe { DestroyIcon(self.0); }
    }
}

/// Draw a compact tunnel glyph: two white endpoints joined by a white line
/// on a blue tile with a dark outline. Transparent corners provide contrast
/// in both light and dark Windows taskbars. Coordinates use a 16px grid.
fn pixel(x: usize, y: usize) -> u32 {
    if (x == 0 || x == 15) && (y == 0 || y == 15) {
        return 0;
    }
    if x == 0 || x == 15 || y == 0 || y == 15 {
        return 0xff173968;
    }
    if ((3..=4).contains(&x) || (11..=12).contains(&x)) && (4..=11).contains(&y)
        || (5..=10).contains(&x) && (7..=8).contains(&y)
    {
        return 0xfff8fbff;
    }
    0xff2463b4
}

fn icon_resource(size: usize) -> Vec<u32> {
    assert!((16..=64).contains(&size));
    let mask_stride = size.div_ceil(32);
    let mut resource = vec![0_u32; 10 + size * size + mask_stride * size];
    // BITMAPINFOHEADER: height includes XOR and AND bitmaps; 32-bit BGRA.
    resource[0] = 40;
    resource[1] = size as u32;
    resource[2] = (2 * size) as u32;
    resource[3] = 0x0020_0001; // planes = 1, bit count = 32
    resource[5] = (size * size * 4) as u32;
    let mask_offset = 10 + size * size;
    for y in 0..size {
        let row = size - 1 - y; // DIB rows are bottom-up
        for x in 0..size {
            let color = pixel(x * 16 / size, y * 16 / size);
            resource[10 + row * size + x] = color;
            if color == 0 {
                // One bit per pixel, MSB first in each byte, DWORD-aligned rows.
                let shift = 7 - x % 8 + 8 * ((x / 8) % 4);
                resource[mask_offset + row * mask_stride + x / 32] |= 1 << shift;
            }
        }
    }
    resource
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bitmap_has_visible_pixels_and_transparent_corners() {
        for size in [16, 24, 32, 48, 64] {
            let resource = icon_resource(size);
            assert_eq!(resource[0], 40);
            assert_eq!(resource[1], size as u32);
            assert_eq!(resource[2], (size * 2) as u32);
            assert_eq!(resource.len(), 10 + size * size + size.div_ceil(32) * size);
            assert_eq!(resource[10], 0);
            assert!(resource[10..10 + size * size].contains(&0xfff8fbff));
            assert_ne!(resource[10 + size * size], 0);
        }
    }

    #[test]
    fn windows_loads_owned_icon_at_standard_sizes() {
        for size in [16, 24, 32, 48, 64] {
            let icon = Icon::at_size(size).expect("Win32 must accept custom icon");
            assert!(!icon.handle().is_null());
        }
    }
}

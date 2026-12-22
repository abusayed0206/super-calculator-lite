//! The true size of the screen, for showing a calculator as large as the real one.

/// Screen pixels per millimetre of the main display, when the system knows it.
pub fn pixels_per_mm() -> Option<f32> {
    let (pixels, mm) = measure()?;
    // Projectors and virtual displays report nonsense, so accept 50 to 600 dpi only.
    let density = pixels as f32 / mm as f32;
    (2. ..24.).contains(&density).then_some(density)
}

#[cfg(windows)]
fn measure() -> Option<(i32, i32)> {
    use std::ffi::c_void;
    #[link(name = "user32")]
    extern "system" {
        fn GetDC(window: *mut c_void) -> *mut c_void;
        fn ReleaseDC(window: *mut c_void, dc: *mut c_void) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn GetDeviceCaps(dc: *mut c_void, index: i32) -> i32;
    }
    const HORZSIZE: i32 = 4;
    const HORZRES: i32 = 8;
    // SAFETY: a null window means the whole screen, and the context is released once.
    unsafe {
        let none = std::ptr::null_mut();
        let dc = GetDC(none);
        if dc.is_null() {
            return None;
        }
        let size = (GetDeviceCaps(dc, HORZRES), GetDeviceCaps(dc, HORZSIZE));
        ReleaseDC(none, dc);
        (size.1 > 0).then_some(size)
    }
}

#[cfg(not(windows))]
fn measure() -> Option<(i32, i32)> {
    std::fs::read_dir("/sys/class/drm")
        .ok()?
        .flatten()
        .find_map(|output| edid(&std::fs::read(output.path().join("edid")).ok()?))
}

/// Width in pixels and millimetres from the first timing in a monitor's EDID.
#[cfg(any(test, not(windows)))]
fn edid(data: &[u8]) -> Option<(i32, i32)> {
    let timing = data.get(54..72)?;
    let wide = |low: u8, high: u8| i32::from(low) | i32::from(high >> 4) << 8;
    let size = (wide(timing[2], timing[4]), wide(timing[12], timing[14]));
    (size.0 > 0 && size.1 > 0).then_some(size)
}

#[cfg(test)]
mod tests {
    #[test]
    fn edid_gives_the_width_in_pixels_and_millimetres() {
        let mut data = [0; 128];
        // 1920 pixels on 294 mm.
        (data[56], data[58]) = (0x80, 0x70);
        (data[66], data[68]) = (0x26, 0x10);
        assert_eq!(super::edid(&data), Some((1920, 294)));
        assert_eq!(super::edid(&[0; 128]), None);
        assert_eq!(super::edid(&[]), None);
    }
}

//! Window classes. The app is a MacBook (desktop) app first; the phone layout is the Compact class, which
//! is what Android and iOS builds use and what a narrow desktop window falls back to.
//!
//! Widths are in points (what egui calls logical pixels). Common MacBook windows at the default scaled
//! resolution: 14-inch 1512 x 982, 16-inch 1728 x 1117, 13-inch 1440 x 900 (or 1280 x 800), 15-inch 1440 x 900.
//! Those are Wide; a half-screen or small window is Regular; anything under 720 is Compact.

/// The three window classes the screens adapt to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    /// phone, or a very narrow window: one column, bottom navigation
    Compact,
    /// a window of 720 to 1119 points: sidebar, one or two columns
    Regular,
    /// 1120 points and up (every full-screen MacBook): sidebar, two or three columns, tables in full
    Wide,
}

pub const REGULAR_FROM: f32 = 720.0;
pub const WIDE_FROM: f32 = 1120.0;

pub fn class_of(width_pt: f32) -> Class {
    if width_pt >= WIDE_FROM {
        Class::Wide
    } else if width_pt >= REGULAR_FROM {
        Class::Regular
    } else {
        Class::Compact
    }
}

impl Class {
    pub fn sidebar(self) -> bool {
        self != Class::Compact
    }
    /// Sidebar width in points.
    pub fn sidebar_w(self) -> f32 {
        match self {
            Class::Compact => 0.0,
            Class::Regular => 208.0,
            Class::Wide => 248.0,
        }
    }
    /// Space between the window edge and the content.
    pub fn pad(self) -> f32 {
        match self {
            Class::Compact => 0.0,
            Class::Regular => 20.0,
            Class::Wide => 32.0,
        }
    }
    /// Widest the content gets; wider windows centre it.
    pub fn max_content(self) -> f32 {
        match self {
            Class::Compact => f32::MAX,
            Class::Regular => 900.0,
            Class::Wide => 1360.0,
        }
    }
}

/// Interface size on a computer: how much the whole app is enlarged for a window of `w` x `h` logical pixels.
/// A MacBook reports its window in scaled points, so it stays at 1. A Windows monitor at 100 % display scaling
/// reports real pixels: a maximised 2560 x 1440 window would show phone-sized text around a narrow column. The
/// window is brought back to about 1600 x 900 points, in steps of a tenth, never below 1 and never above 3.
pub fn auto_scale(w: f32, h: f32) -> f32 {
    let k = (w / 1600.0).min(h / 900.0);
    ((k * 10.0 + 1e-3).floor() / 10.0).clamp(1.0, 3.0)
}

/// How many cards of at least `min_w` points fit in `width` with `gap` between them (at least one).
pub fn columns(width: f32, min_w: f32, gap: f32) -> usize {
    (((width + gap) / (min_w + gap)).floor() as usize).max(1)
}

/// Width of one of `cols` equal columns.
pub fn column_w(width: f32, cols: usize, gap: f32) -> f32 {
    ((width - gap * (cols as f32 - 1.0)) / cols as f32).max(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macbook_windows_are_wide_and_phones_compact() {
        // default scaled resolutions of the native panels: 3024x1964, 3456x2234, 2560x1600 and 2880x1800 pixels at 2x
        for (w, class) in [(1512.0, Class::Wide), (1728.0, Class::Wide), (1280.0, Class::Wide), (1440.0, Class::Wide), (900.0, Class::Regular), (760.0, Class::Regular), (412.0, Class::Compact), (719.0, Class::Compact), (320.0, Class::Compact)] {
            assert_eq!(class_of(w), class, "{w}");
        }
        assert!(class_of(1120.0) == Class::Wide && class_of(1119.9) == Class::Regular);
    }

    #[test]
    fn big_monitors_are_enlarged_and_laptops_are_not() {
        for (w, h, k) in [(1512.0, 982.0, 1.0), (1728.0, 1117.0, 1.0), (1280.0, 780.0, 1.0), (1920.0, 1017.0, 1.1), (2560.0, 1377.0, 1.5), (3440.0, 1377.0, 1.5), (3840.0, 2097.0, 2.3), (900.0, 2000.0, 1.0)] {
            assert!((auto_scale(w, h) - k).abs() < 1e-4, "{w}x{h}: {}", auto_scale(w, h));
            // enlarging never drops a wide window to a narrower layout
            if w >= WIDE_FROM {
                assert_eq!(class_of(w / auto_scale(w, h)), Class::Wide, "{w}x{h}");
            }
        }
    }

    #[test]
    fn columns_fill_the_width_without_overflow() {
        for w in [320.0, 412.0, 700.0, 1000.0, 1280.0, 1456.0, 1664.0] {
            for min in [240.0, 300.0, 360.0] {
                let n = columns(w, min, 16.0);
                assert!(n >= 1);
                if n > 1 {
                    assert!(column_w(w, n, 16.0) >= min - 1e-3, "{w} {min} {n}");
                }
                let used = column_w(w, n, 16.0) * n as f32 + 16.0 * (n as f32 - 1.0);
                assert!((used - w).abs() < 1e-2 || n == 1);
            }
        }
        assert_eq!(columns(1456.0, 340.0, 16.0), 4);
    }
}

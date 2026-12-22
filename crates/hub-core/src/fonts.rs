//! Fonts are embedded so boards render identically on desktop and Android.
/// Barlow Condensed stays for the stored boards of matches built before the headings changed.
pub static FONTS: &[(&[u8], &str)] = &[
    (include_bytes!("../assets/fonts/DataHubDisplay-Bold.ttf"), "Data Hub Display Bold"),
    (include_bytes!("../assets/fonts/BarlowCondensed-Bold.ttf"), "Barlow Condensed Bold"),
    (include_bytes!("../assets/fonts/BarlowCondensed-SemiBold.ttf"), "Barlow Condensed SemiBold"),
    (include_bytes!("../assets/fonts/BarlowCondensed-Medium.ttf"), "Barlow Condensed Medium"),
    (include_bytes!("../assets/fonts/Inter-Regular.otf"), "Inter Regular"),
    (include_bytes!("../assets/fonts/Inter-Medium.otf"), "Inter Medium"),
    (include_bytes!("../assets/fonts/Inter-SemiBold.otf"), "Inter SemiBold"),
    (include_bytes!("../assets/fonts/Inter-Bold.otf"), "Inter Bold"),
];

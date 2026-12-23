//! Sums with colours. Every colour is written like `#0e1b1e`.

fn parts(hex: &str) -> Option<[f64; 3]> {
    let hex = hex.strip_prefix('#').filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let n = u32::from_str_radix(hex, 16).ok()?;
    Some([16, 8, 0].map(|shift: u32| f64::from(n >> shift & 255) / 255.0))
}
/// As much light as the screen really gives.
fn linear(hex: &str) -> Option<[f64; 3]> {
    Some(parts(hex)?.map(|c| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }))
}
pub(crate) fn light(hex: &str) -> Option<f64> {
    let [r, g, b] = linear(hex)?;
    Some(0.2126 * r + 0.7152 * g + 0.0722 * b)
}
/// How far apart two colours are to read, as WCAG 2.2 counts it.
pub(crate) fn contrast(one: &str, two: &str) -> Option<f64> {
    let (a, b) = (light(one)?, light(two)?);
    Some((a.max(b) + 0.05) / (a.min(b) + 0.05))
}
/// How different two colours look, counting their hue too. This is distance in Björn Ottosson's Oklab.
pub(crate) fn apart(one: &str, two: &str) -> Option<f64> {
    let lab = |hex: &str| {
        let [r, g, b] = linear(hex)?;
        let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_994_1 * b).cbrt();
        let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
        let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
        Some([
            0.210_454_255_3 * l + 0.793_617_785 * m - 0.004_072_046_8 * s,
            1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * s,
            0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * s,
        ])
    };
    let (a, b) = (lab(one)?, lab(two)?);
    Some(a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum::<f64>().sqrt())
}
/// Some of one colour and the rest of another. 0 is all of the first, and 1 is all of the second.
pub(crate) fn mix(one: &str, two: &str, much: f64) -> Option<String> {
    let (a, b) = (parts(one)?, parts(two)?);
    let hex = a.iter().zip(b).map(|(a, b)| format!("{:02x}", ((a + (b - a) * much) * 255.0).round() as u8));
    Some(format!("#{}", hex.collect::<String>()))
}

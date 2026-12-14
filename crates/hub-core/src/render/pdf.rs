//! A one-page PDF around a rendered board: the page is the board's size in points, the board is one Flate-compressed
//! RGB image on it. No PDF library: the file is a handful of fixed objects.

use flate2::{write::ZlibEncoder, Compression};
use std::io::Write;

/// `rgb` is `w * h * 3` bytes. The page is `w / scale` by `h / scale` points (a 2x raster gives the board's own size).
pub fn image_pdf(rgb: &[u8], w: u32, h: u32, scale: f32, title: &str) -> Vec<u8> {
    assert_eq!(rgb.len(), (w * h * 3) as usize, "rgb must be w * h * 3 bytes");
    let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
    z.write_all(rgb).unwrap();
    let data = z.finish().unwrap();
    let (pw, ph) = (w as f32 / scale, h as f32 / scale);
    let content = format!("q {pw:.2} 0 0 {ph:.2} 0 0 cm /Im0 Do Q");
    let safe_title: String = title.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').filter(|c| !matches!(c, '(' | ')' | '\\')).collect();

    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets: Vec<usize> = vec![];
    let mut obj = |out: &mut Vec<u8>, body: Vec<u8>| {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", offsets.len()).as_bytes());
        out.extend(body);
        out.extend(b"\nendobj\n");
    };
    obj(&mut out, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    obj(&mut out, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec());
    obj(&mut out, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.2} {ph:.2}] /Resources << /XObject << /Im0 4 0 R >> >> /Contents 5 0 R >>").into_bytes());
    let mut img = format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n", data.len()).into_bytes();
    img.extend(&data);
    img.extend(b"\nendstream");
    obj(&mut out, img);
    obj(&mut out, format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()).into_bytes());
    obj(&mut out, format!("<< /Title ({safe_title}) /Producer (Data Hub) >>").into_bytes());
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes());
    for o in &offsets {
        out.extend(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R /Info 6 0 R >>\nstartxref\n{xref}\n%%EOF\n", offsets.len() + 1).as_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
        hay.windows(needle.len()).position(|w| w == needle)
    }

    #[test]
    fn the_file_is_a_well_formed_one_page_pdf() {
        let rgb = vec![200u8; 4 * 2 * 3];
        let pdf = image_pdf(&rgb, 4, 2, 2.0, "Box entries (Spain)");
        assert!(pdf.starts_with(b"%PDF-1.4"));
        assert!(pdf.ends_with(b"%%EOF\n"));
        // the page is the raster divided by the scale: 2 x 1 points
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/MediaBox [0 0 2.00 1.00]"));
        assert!(text.contains("/Width 4 /Height 2"));
        assert!(text.contains("/Title (Box entries Spain)"), "parentheses are dropped from the title");
        // every xref offset points at its object
        let xr = find(&pdf, b"startxref\n").unwrap() + 10;
        let tail = String::from_utf8_lossy(&pdf[xr..]).to_string();
        let start: usize = tail.lines().next().unwrap().parse().unwrap();
        assert!(pdf[start..].starts_with(b"xref\n0 7\n"));
        let table = String::from_utf8_lossy(&pdf[start..]).to_string();
        let entries: Vec<usize> = table.lines().skip(3).take(6).map(|l| l[..10].parse().unwrap()).collect();
        for (i, off) in entries.iter().enumerate() {
            assert!(pdf[*off..].starts_with(format!("{} 0 obj", i + 1).as_bytes()), "object {} at {off}", i + 1);
        }
    }

    #[test]
    fn the_image_stream_inflates_back_to_the_pixels() {
        use std::io::Read;
        let rgb: Vec<u8> = (0..(8 * 8 * 3)).map(|i| (i * 7 % 251) as u8).collect();
        let pdf = image_pdf(&rgb, 8, 8, 1.0, "t");
        let s = find(&pdf, b"stream\n").unwrap() + 7;
        let e = s + find(&pdf[s..], b"\nendstream").unwrap();
        let mut back = vec![];
        flate2::read::ZlibDecoder::new(&pdf[s..e]).read_to_end(&mut back).unwrap();
        assert_eq!(back, rgb);
    }
}

//! Writes gray pictures as PNG files.

use std::io::{Result, Write};

/// Saves how bright each pixel is, scaled so that ships show without water going black.
pub fn save(path: &str, brightness: &[f32], columns: usize) -> Result<()> {
    let mut sorted: Vec<f32> = brightness.iter().step_by(7).copied().collect();
    sorted.sort_by(f32::total_cmp);
    let white = sorted[(sorted.len() as f64 * 0.995) as usize].sqrt().max(f32::MIN_POSITIVE);
    let gray = |v: &f32| ((v.sqrt() / white).min(1.0).powf(0.7) * 255.0) as u8;
    let mut raw = Vec::new();
    for row in brightness.chunks(columns) {
        raw.push(0);
        raw.extend(row.iter().map(gray));
    }

    // Stored as it is: a picture of noise hardly gets smaller anyway.
    let mut data = vec![0x78, 0x01];
    let mut chunks = raw.chunks(65_535).peekable();
    while let Some(chunk) = chunks.next() {
        data.push(chunks.peek().is_none() as u8);
        data.extend((chunk.len() as u16).to_le_bytes());
        data.extend((!(chunk.len() as u16)).to_le_bytes());
        data.extend(chunk);
    }
    let (a, b) =
        raw.iter().fold((1u32, 0u32), |(a, b), &v| ((a + v as u32) % 65_521, (a + v as u32 + b) % 65_521));
    data.extend((b << 16 | a).to_be_bytes());

    let mut header = Vec::new();
    header.extend((columns as u32).to_be_bytes());
    header.extend((brightness.len().div_ceil(columns) as u32).to_be_bytes());
    header.extend([8, 0, 0, 0, 0]);
    let mut file = std::fs::File::create(path)?;
    file.write_all(b"\x89PNG\r\n\x1a\n")?;
    for (kind, body) in [(b"IHDR", &header), (b"IDAT", &data), (b"IEND", &Vec::new())] {
        let mut chunk = kind.to_vec();
        chunk.extend(body);
        file.write_all(&(body.len() as u32).to_be_bytes())?;
        file.write_all(&chunk)?;
        file.write_all(&check(&chunk).to_be_bytes())?;
    }
    Ok(())
}

/// The checksum that PNG files use.
fn check(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0u32, |mut sum, &byte| {
        sum ^= byte as u32;
        for _ in 0..8 {
            sum = if sum & 1 == 1 { sum >> 1 ^ 0xedb8_8320 } else { sum >> 1 };
        }
        sum
    })
}

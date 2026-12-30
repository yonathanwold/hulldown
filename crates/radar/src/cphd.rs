//! Reads recordings in CPHD, the open format that radar satellite companies share echoes in.
//!
//! A file has a short text header, a description in XML, a few numbers per pulse, and then the
//! echoes themselves. The echoes run to gigabytes, so they are read a piece at a time and this
//! only says where they are.

use crate::C32;
use crate::geo::{Place, Vec3};
use std::ops::Range;

pub type Result<T> = std::result::Result<T, String>;

/// Enough of the start of a file to find everything else.
pub const HEAD: usize = 4096;

/// Where the parts of a file are, in bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub xml: Range<u64>,
    pub vectors: Range<u64>,
    pub signal: Range<u64>,
}

impl Layout {
    pub fn read(head: &[u8]) -> Result<Self> {
        if !head.starts_with(b"CPHD/1.") {
            return Err("This isn’t a CPHD recording.".into());
        }
        let end = head.iter().position(|&b| b == 0x0c).unwrap_or(head.len());
        let text = String::from_utf8_lossy(&head[..end]);
        let field = |name: &str| -> Result<u64> {
            text.lines()
                .find_map(|line| {
                    line.strip_prefix(name)?.trim_start().strip_prefix(":=")?.trim().parse().ok()
                })
                .ok_or_else(|| format!("The recording’s header has no {name}."))
        };
        let part = |name: &str| -> Result<Range<u64>> {
            let start = field(&format!("{name}_BLOCK_BYTE_OFFSET"))?;
            let size = field(&format!("{name}_BLOCK_SIZE"))?;
            Ok(start..start.checked_add(size).ok_or("The recording’s header makes no sense.")?)
        };
        Ok(Self { xml: part("XML")?, vectors: part("PVP")?, signal: part("SIGNAL")? })
    }
}

/// How each sample is stored: two numbers, big end first.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Format {
    Float,
    Short,
    Byte,
}

/// What is known about one pulse.
#[derive(Clone, Copy, Debug)]
pub struct Pulse {
    pub time: f64,
    /// The antenna when the pulse left and when it came back.
    pub from: Vec3,
    pub to: Vec3,
    /// The point that has a phase of zero.
    pub middle: Vec3,
    /// Hertz of the first sample, and between samples.
    pub first: f64,
    pub step: f64,
    pub strength: f32,
}

/// Everything about a recording but the echoes.
#[derive(Clone, Debug)]
pub struct Recording {
    /// Seconds since 1970 when it began.
    pub began: f64,
    pub satellite: String,
    pub place: Place,
    pub samples: usize,
    pub pulses: Vec<Pulse>,
    format: Format,
    /// Whether phases run the other way around.
    mirrored: bool,
}

impl Recording {
    pub fn read(xml: &str, vectors: &[u8]) -> Result<Self> {
        let missing = |name: &str| format!("The recording’s description has no {name}.");
        let need =
            |text: &str, name: &str| inside(text, name).map(str::to_owned).ok_or_else(|| missing(name));
        let number = |text: &str, name: &str| -> Result<f64> {
            need(text, name)?
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| missing(name))
        };
        let count = |text: &str, name: &str| -> Result<usize> {
            need(text, name)?.trim().parse().map_err(|_| missing(name))
        };
        if need(xml, "DomainType")?.trim() != "FX" {
            return Err("Only recordings stored by frequency can be read.".into());
        }
        // The first NumSamples in the file describes a grid on the ground, not the echoes.
        let data = need(xml, "Data")?;
        let (pulses, samples) = (count(&data, "NumVectors")?, count(&data, "NumSamples")?);
        let format = match need(&data, "SignalArrayFormat")?.trim() {
            "CF8" => Format::Float,
            "CI4" => Format::Short,
            "CI2" => Format::Byte,
            other => return Err(format!("Echoes stored as {other} can’t be read.")),
        };
        let size = count(&data, "NumBytesPVP")?;
        if samples == 0 || pulses < 3 || size == 0 || vectors.len() / size < pulses {
            return Err("The recording is cut short.".into());
        }

        let layout = need(xml, "PVP")?;
        let offset = |name: &str, wide: usize| -> Result<usize> {
            let at = count(&need(&layout, name)?, "Offset")?.checked_mul(8).ok_or_else(|| missing(name))?;
            if at + 8 * wide <= size { Ok(at) } else { Err(missing(name)) }
        };
        let [time, from, to, middle] =
            [offset("TxTime", 1)?, offset("TxPos", 3)?, offset("RcvPos", 3)?, offset("SRPPos", 3)?];
        let [first, step] = [offset("SC0", 1)?, offset("SCSS", 1)?];
        let strength = offset("AmpSF", 1).ok();
        let filled = offset("SIGNAL", 1).ok();
        let mut list = Vec::with_capacity(pulses);
        for row in vectors.chunks_exact(size).take(pulses) {
            let get = |at: usize| f64::from_be_bytes(row[at..at + 8].try_into().expect("eight bytes"));
            let point = |at: usize| [get(at), get(at + 8), get(at + 16)];
            list.push(Pulse {
                time: get(time),
                from: point(from),
                to: point(to),
                middle: point(middle),
                first: get(first),
                step: get(step),
                strength: strength.map_or(1.0, |at| get(at) as f32),
            });
            // Zero marks a pulse that holds nothing.
            if filled.is_some_and(|at| row[at..at + 8] == [0; 8]) {
                list.last_mut().expect("just added").strength = 0.0;
            }
        }
        let sound = |p: &Pulse| {
            let numbers = [p.time, p.first, p.step, crate::geo::distance(p.to, p.middle)];
            let far = crate::geo::distance(p.from, p.middle);
            numbers.iter().all(|v| v.is_finite())
                && p.step > 0.0
                && p.first > 0.0
                && far.is_finite()
                && far > 1e3
        };
        mend(&mut list, sound);
        if !list.iter().all(sound) || !list.windows(2).all(|w| w[1].time > w[0].time) {
            return Err("The recording’s pulses make no sense.".into());
        }
        let spot = need(xml, "IARP")?;
        let place = Place {
            latitude: number(&spot, "Lat")?,
            longitude: number(&spot, "Lon")?,
            height: number(&spot, "HAE")?,
        };
        Ok(Self {
            began: unix(need(xml, "CollectionStart")?.trim()).ok_or_else(|| missing("CollectionStart"))?,
            satellite: inside(xml, "CollectorName").unwrap_or("").trim().to_owned(),
            place,
            samples,
            pulses: list,
            format,
            mirrored: need(xml, "SGN")?.trim() == "+1",
        })
    }

    /// Bytes that one pulse's echo takes up.
    pub fn stride(&self) -> usize {
        self.samples
            * match self.format {
                Format::Float => 8,
                Format::Short => 4,
                Format::Byte => 2,
            }
    }

    /// Decodes one pulse's echo.
    pub fn echo(&self, pulse: usize, bytes: &[u8], into: &mut Vec<C32>) {
        into.clear();
        match self.format {
            Format::Float => into.extend(bytes.as_chunks::<8>().0.iter().map(|&[a, b, c, d, e, f, g, h]| {
                C32::new(f32::from_be_bytes([a, b, c, d]), f32::from_be_bytes([e, f, g, h]))
            })),
            Format::Short => into.extend(bytes.as_chunks::<4>().0.iter().map(|&[a, b, c, d]| {
                C32::new(i16::from_be_bytes([a, b]) as f32, i16::from_be_bytes([c, d]) as f32)
            })),
            Format::Byte => into.extend(
                bytes.as_chunks::<2>().0.iter().map(|&[a, b]| C32::new(a as i8 as f32, b as i8 as f32)),
            ),
        }
        let strength = self.pulses[pulse].strength;
        for v in into.iter_mut() {
            if strength == 0.0 || !v.re.is_finite() || !v.im.is_finite() {
                *v = C32::ZERO;
            }
            if strength != 1.0 {
                *v = v.scale(strength);
            }
            if self.mirrored {
                *v = v.conj();
            }
        }
    }
}

/// Some recordings leave a few pulses undescribed, mostly at the start. Those are placed in line
/// with the ones next to them and count for nothing.
fn mend(pulses: &mut [Pulse], sound: impl Fn(&Pulse) -> bool) {
    let good: Vec<usize> = (0..pulses.len()).filter(|&i| sound(&pulses[i])).collect();
    if good.len() < 2 || good.len() < pulses.len() * 9 / 10 {
        return;
    }
    for i in (0..pulses.len()).filter(|i| good.binary_search(i).is_err()) {
        let after = good.partition_point(|&g| g < i).clamp(1, good.len() - 1);
        let (a, b) = (pulses[good[after - 1]], pulses[good[after]]);
        let share = (i as f64 - good[after - 1] as f64) / (good[after] - good[after - 1]) as f64;
        let between = |a: f64, b: f64| a + (b - a) * share;
        let point = |a: Vec3, b: Vec3| [0, 1, 2].map(|k| between(a[k], b[k]));
        pulses[i] = Pulse {
            time: between(a.time, b.time),
            from: point(a.from, b.from),
            to: point(a.to, b.to),
            middle: point(a.middle, b.middle),
            first: between(a.first, b.first),
            step: between(a.step, b.step),
            strength: 0.0,
        };
    }
}

/// What is between the first <name> and its end.
fn inside<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = xml;
    loop {
        let at = rest.find('<')?;
        rest = &rest[at + 1..];
        let Some(after) = rest.strip_prefix(name) else { continue };
        if !after.starts_with(['>', ' ', '\t', '\r', '\n']) {
            continue;
        }
        let body = &after[after.find('>')? + 1..];
        return Some(&body[..body.find(&format!("</{name}>"))?]);
    }
}

/// Seconds since 1970 for a time like 2024-03-28T03:28:57.5Z.
pub fn unix(text: &str) -> Option<f64> {
    let part = |range: Range<usize>| text.get(range)?.parse::<i64>().ok();
    let (year, month, day) = (part(0..4)?, part(5..7)?, part(8..10)?);
    let (hour, minute) = (part(11..13)?, part(14..16)?);
    let second: f64 = text.get(17..)?.trim_end_matches('Z').parse().ok()?;
    if !(1..=12).contains(&month) || !(1970..=9999).contains(&year) {
        return None;
    }
    // Days since 1970, counting years from March so that leap days come last.
    let y = if month <= 2 { year - 1 } else { year };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * ((month + 9) % 12) + 2) / 5 + day - 1 - 719_468;
    Some((days * 86_400 + hour * 3600 + minute * 60) as f64 + second)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_become_seconds() {
        assert_eq!(unix("1970-01-01T00:00:00Z"), Some(0.0));
        assert_eq!(unix("2024-03-28T03:28:57Z"), Some(1_711_596_537.0));
        assert_eq!(unix("2024-02-29T12:00:00.5"), Some(1_709_208_000.5));
        assert_eq!(unix("yesterday"), None);
    }

    #[test]
    fn tags_are_told_apart() {
        let xml = "<a><NumSamplesX>1</NumSamplesX><Data x='1'><NumSamples>7</NumSamples></Data></a>";
        assert_eq!(inside(inside(xml, "Data").unwrap(), "NumSamples"), Some("7"));
        assert_eq!(inside(xml, "Nope"), None);
    }
}

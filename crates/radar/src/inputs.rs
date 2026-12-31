//! Reads the maps and ship broadcasts that go into a scene from plain text files.

use crate::cphd::{Result, unix};
use crate::geo::Ground;
use crate::scene::{Fixed, Mask, Report, Vessel};

/// A map of water, one character for each 10 meters: ~ for water, anything else for land. Its
/// middle is the middle of the ground.
pub fn water(text: &str) -> Result<Mask> {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let columns = lines.first().map_or(0, |l| l.len());
    if columns == 0 || lines.iter().any(|l| l.len() != columns) {
        return Err("The water map’s lines aren’t all the same length.".into());
    }
    let cells = lines.iter().flat_map(|l| l.bytes().map(|b| b == b'~')).collect();
    Ok(Mask { columns, rows: lines.len(), spacing: 10.0, cells })
}

/// Fixed things, one on each line: a name, meters to either side, and latitude,longitude points.
pub fn fixed(text: &str, ground: &Ground) -> Result<Vec<Fixed>> {
    let one = |line: &str| -> Option<Fixed> {
        let mut parts = line.splitn(3, ';').map(str::trim);
        let (name, reach, points) = (parts.next()?, parts.next()?.parse().ok()?, parts.next()?);
        let point = |p: &str| {
            let (latitude, longitude) = p.split_once(',')?;
            Some(ground.locate(latitude.parse().ok()?, longitude.parse().ok()?))
        };
        let line = points.split_whitespace().map(point).collect::<Option<Vec<_>>>()?;
        Some(Fixed { name: name.into(), reach, line })
    };
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| one(l).ok_or_else(|| format!("This line about something fixed makes no sense: {l}")))
        .collect()
}

/// Ship broadcasts as NOAA publishes them: a table with a line of names on top. Keeps those
/// within half an hour of `time` and `reach` meters of the ground's middle.
pub fn vessels(text: &str, ground: &Ground, time: f64, reach: f64) -> Result<Vec<Vessel>> {
    let mut lines = text.lines();
    let names: Vec<String> =
        cells(lines.next().unwrap_or_default()).iter().map(|n| n.to_lowercase()).collect();
    let find = |options: &[&str]| names.iter().position(|n| options.contains(&n.as_str()));
    let need = |options: &[&str]| {
        find(options).ok_or_else(|| format!("The ship list has no column called {}.", options[0]))
    };
    let (id, when) = (need(&["mmsi"])?, need(&["basedatetime", "base_date_time"])?);
    let (lat, lon) = (need(&["lat", "latitude"])?, need(&["lon", "longitude"])?);
    let [knots, course, heading, name, kind, long, width] = [
        find(&["sog"]),
        find(&["cog"]),
        find(&["heading"]),
        find(&["vesselname", "vessel_name"]),
        find(&["vesseltype", "vessel_type"]),
        find(&["length"]),
        find(&["width"]),
    ];
    let mut vessels: Vec<Vessel> = Vec::new();
    let mut places = std::collections::HashMap::new();
    for line in lines {
        let row = cells(line);
        let text = |i: Option<usize>| i.and_then(|i| row.get(i)).map_or("", |v| v.trim());
        let number = |i: Option<usize>| text(i).parse::<f64>().ok();
        let (Some(latitude), Some(longitude)) = (number(Some(lat)), number(Some(lon))) else { continue };
        let (Some(sent), Ok(id)) = (unix(text(Some(when))), text(Some(id)).parse::<u32>()) else { continue };
        let [e, n] = ground.locate(latitude, longitude);
        if (sent - time).abs() > 1800.0 || e.hypot(n) > reach {
            continue;
        }
        let at = *places.entry(id).or_insert_with(|| {
            vessels.push(Vessel {
                id,
                name: String::new(),
                kind: 0,
                length: 0.0,
                width: 0.0,
                reports: Vec::new(),
            });
            vessels.len() - 1
        });
        let vessel = &mut vessels[at];
        if !text(name).is_empty() {
            vessel.name = text(name).into();
        }
        vessel.kind = number(kind).map_or(vessel.kind, |v| v as u16);
        vessel.length = number(long).map_or(vessel.length, |v| v as f32);
        vessel.width = number(width).map_or(vessel.width, |v| v as f32);
        let single = |i| number(i).map_or(f32::NAN, |v| v as f32);
        // 360 and 511 are how a ship says that it doesn't know.
        let angle = |i| Some(single(i)).filter(|v| *v < 360.0).unwrap_or(f32::NAN);
        vessel.reports.push(Report {
            time: sent,
            latitude,
            longitude,
            knots: single(knots),
            course: angle(course),
            heading: angle(heading),
        });
    }
    for vessel in &mut vessels {
        vessel.reports.sort_by(|a, b| a.time.total_cmp(&b.time));
        vessel.reports.dedup_by_key(|r| r.time);
    }
    vessels.sort_by_key(|v| v.id);
    Ok(vessels)
}

/// Splits a line of a table at its commas, except inside quotes.
fn cells(line: &str) -> Vec<&str> {
    let (mut all, mut start, mut quoted) = (Vec::new(), 0, false);
    for (i, b) in line.bytes().enumerate() {
        match b {
            b'"' => quoted = !quoted,
            b',' if !quoted => {
                all.push(line[start..i].trim_matches('"'));
                start = i + 1;
            }
            _ => {}
        }
    }
    all.push(line[start..].trim_matches('"'));
    all
}

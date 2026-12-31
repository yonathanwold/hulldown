//! Puts it all together: every ship in a picture, how it moves, and whose broadcast it matches.

use crate::detect::{Find, finds};
use crate::motion::{Motion, motion};
use crate::pair::{Clues, Fix, clues, weigh};
use crate::predict::View;
use crate::scene::Scene;
use crate::stack::Stack;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Matches a broadcast.
    Broadcasting,
    /// A broadcast might be its own, but it isn't clear.
    Unclear,
    /// No broadcast fits.
    Silent,
    /// Not a ship: something fixed that is on the map.
    Fixed,
}

#[derive(Clone, Debug)]
pub struct Sighting {
    pub find: Find,
    pub motion: Option<Motion>,
    pub verdict: Verdict,
    /// The chance that no broadcast is its own.
    pub silent: f64,
    /// The likeliest vessels, by index, each with its chance.
    pub matches: Vec<(usize, f64, Clues)>,
}

/// What became of a vessel that was broadcasting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fate {
    /// Drawn as the sighting with this index.
    Seen(usize),
    /// Tied up next to the ship with this index, so that both look like one.
    Beside(usize),
    /// Outside of the picture, or too close to land to look.
    Outside,
    Ashore,
    /// Small enough to be missed.
    Small,
    /// Nothing there, though there should be.
    Missed,
}

#[derive(Clone, Debug)]
pub struct Known {
    /// Index of the vessel in the scene.
    pub vessel: usize,
    pub fix: Fix,
    pub fate: Fate,
}

#[derive(Clone, Debug, Default)]
pub struct Judgment {
    pub sightings: Vec<Sighting>,
    pub known: Vec<Known>,
}

/// Below this chance, something is taken not to be so.
const NO: f64 = 0.15;

pub fn judge(scene: &Scene, stack: &Stack, finest: f64) -> Judgment {
    let together = scene.together(finest);
    let whole = stack.brightness(0..stack.slices.len(), together, 0..stack.columns, 0..stack.rows);
    let found = finds(scene, &whole);
    let motions = found.iter().map(|f| motion(scene, stack, f, together)).collect();
    pair(scene, found, motions)
}

pub fn pair(scene: &Scene, found: Vec<Find>, motions: Vec<Option<Motion>>) -> Judgment {
    let view = View::new(&scene.ground, &scene.path);
    let seconds = scene.path.times[scene.path.len() - 1] - scene.path.times[0];
    let shore = crate::detect::Shore::new(&scene.water);
    let reach = [scene.ground.columns, scene.ground.rows].map(|n| n as f64 * scene.ground.spacing / 2.0);

    let mut known: Vec<Known> = scene
        .vessels
        .iter()
        .enumerate()
        .filter_map(|(vessel, v)| {
            let fix = Fix::new(scene, v)?;
            let [e, n] = fix.drawn;
            let beyond = (e.abs() - reach[0]).max(n.abs() - reach[1]);
            let fate = if beyond > 0.0 {
                Fate::Outside
            } else if shore.at(e, n) < 30.0 {
                Fate::Ashore
            } else if v.length > 0.0 && v.length < 15.0 || v.length == 0.0 && v.kind != 70 && v.kind != 80 {
                Fate::Small
            } else {
                Fate::Missed
            };
            // Those just outside may still be what's at the edge.
            (beyond < 400.0).then_some(Known { vessel, fix, fate })
        })
        .collect();
    // Ships tied up side by side show up as one, so all but one of them go missing.
    let beside = |a: &Known, b: &Known| {
        let long = |k: &Known| (scene.vessels[k.vessel].length as f64).max(10.0);
        let apart = (a.fix.place[0] - b.fix.place[0]).hypot(a.fix.place[1] - b.fix.place[1]);
        a.vessel != b.vessel
            && a.fix.speed() < 0.3
            && b.fix.speed() < 0.3
            && apart < (long(a) + long(b)) / 2.0 + 5.0
    };
    let seen: Vec<f64> = known
        .iter()
        .map(|k| match k.fate {
            Fate::Outside | Fate::Ashore => 0.3,
            Fate::Small => 0.5,
            _ if known.iter().any(|other| beside(k, other)) => 0.6,
            _ => 0.95,
        })
        .collect();

    let compare = |i: usize, k: &Known| {
        clues(&view, seconds, &found[i], motions[i].as_ref(), &scene.vessels[k.vessel], &k.fix)
    };
    let table: Vec<Vec<Clues>> =
        (0..found.len()).map(|i| known.iter().map(|k| compare(i, k)).collect()).collect();
    let scores: Vec<Vec<f64>> = found
        .iter()
        .zip(&table)
        // What's on the map as fixed can still be a ship lying next to it, but it needs a good fit.
        .map(|(f, row)| {
            row.iter().map(|c| if f.fixed.is_some() { 0.02 * c.total() } else { c.total() }).collect()
        })
        .collect();
    let odds = weigh(&scores, &seen);

    let mut sightings = Vec::new();
    for (i, (find, motion)) in found.into_iter().zip(motions).enumerate() {
        let mut matches: Vec<(usize, f64, Clues)> =
            (0..known.len()).map(|k| (known[k].vessel, odds.matches[i][k], table[i][k])).collect();
        matches.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.2.off.total_cmp(&b.2.off)));
        matches.truncate(3);
        let silent = odds.silent[i];
        let best = matches.first().map_or(0.0, |m| m.1);
        let verdict = match () {
            // Some broadcast is surely its own, even if two ships side by side leave open which.
            _ if best > 0.4 && silent < NO => Verdict::Broadcasting,
            _ if find.fixed.is_some() => Verdict::Fixed,
            _ if silent > 1.0 - NO => Verdict::Silent,
            _ => Verdict::Unclear,
        };
        if verdict == Verdict::Broadcasting
            && let Some(k) = known.iter_mut().find(|k| k.vessel == matches[0].0)
        {
            k.fate = Fate::Seen(i);
        }
        sightings.push(Sighting { find, motion, verdict, silent, matches });
    }
    for i in 0..known.len() {
        if matches!(known[i].fate, Fate::Missed | Fate::Small | Fate::Ashore) {
            let vessel = known[i].vessel;
            let other = known.iter().find_map(|k| match k.fate {
                Fate::Seen(s) if beside(&known[i], k) => Some(s),
                _ => None,
            });
            let own =
                |s: &usize| sightings[*s].matches.iter().any(|m| m.0 == vessel && m.2.off < 3.0 * m.2.normal);
            let other = other.filter(own);
            known[i].fate = other.map_or(known[i].fate, Fate::Beside);
        }
    }
    Judgment { sightings, known }
}

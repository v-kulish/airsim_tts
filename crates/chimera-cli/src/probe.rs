//! `chimera probe`: what a phone's acoustics are in the engine itself, with no recording and no
//! LPC. The IPA is planned by the real planner, the real voice runs its control loop (gesture
//! blend, articulator dynamics, contact correction, slew-limited geometry) up to a segment's
//! midpoint, and there the airway's chain-matrix transfer function
//! (`airway::frequency::transfer_function`: the glottis port cut, a unit flow injected at the first
//! pharynx node, the total radiated flow out of lips and nostrils, as the UI's transfer view takes
//! it) gives the poles (peaks of |H|, the formants) and the valleys of |H| (the antiresonances
//! of the nasal, lateral and oral side branches, and also the plain troughs between formants:
//! `docs/probe-baseline.md` says how to tell them apart).
//!
//! ```text
//! chimera probe "əˈlɑ"                     every segment, one line each
//! chimera probe "əˈlɑ" --seg l --full      one segment: posture, area function, poles, zeros
//! chimera probe "əˈlɑ" --seg 1 --json      the same as JSON (the form scripts and tests read)
//! chimera probe --inventory                every vowel and consonant in /əˈCɑ/, as markdown tables
//! ```
//!
//! The numbers come from the geometry the voice's control step committed at that moment, so they are
//! what the UI shows for the same posture, and what the audio then does with it. Phase 6's
//! telemetry is meant to be this, per frame.

use crate::js::{fixed, pad_end, pad_start};
use crate::{FS, body};
use chimera::airway::frequency::{Peak, find_peaks, transfer_function};
use chimera::airway::network::LinearElements;
use chimera::anatomy::human::{ArticKey, BodyMix, N_ARTIC};
use chimera::control::score::{ControlKey, activation};
use chimera::math::{js_max, log10};
use chimera::phonetics::inventory::consonant_symbols;
use chimera::phonetics::ipa::{skipped_ipa, tokenize_ipa};
use chimera::phonetics::planner::{PlanOptions, is_vowel, plan_utterance};
use chimera::phonetics::vowel_data::VOWELS;
use chimera::phonetics::{Plan, PlannedSegment, Segment};
use chimera::voice::human_voice::{HumanVoice, SourcePatch};
use serde_json::{Value, json};

/// The first plan segment starts here (s), as in `render speech`.
const PLAN_T0: f64 = 0.05;
/// Peaks below this are not formants (the UI's readout, `find_peaks(…, 150)`).
const MIN_POLE_HZ: f64 = 150.0;
/// A valley is reported when |H| rises at least this far (dB) on both sides of it.
const MIN_ZERO_DEPTH_DB: f64 = 3.0;
/// Below this a valley is not looked for: nothing in the tract has an antiresonance this low.
const MIN_ZERO_HZ: f64 = 100.0;
/// The grid starts here (Hz).
const F_MIN: f64 = 40.0;

/// A local minimum of |H|: an antiresonance of a side branch, or the trough between two formants.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Valley {
    pub freq: f64,
    /// how far |H| rises (dB) on the lower of its two sides before it falls below the valley again
    pub depth_db: f64,
    pub db: f64,
    /// the width (Hz) of the valley at half its depth: a notch made by a side branch is narrow, the
    /// trough between two formants is as wide as the formants are far apart
    pub width_hz: f64,
}

/// Local minima of |H| (dB) at least `min_depth_db` deep, parabolically refined: the mirror of
/// `find_peaks`. The depth is the topographic prominence of the valley: the lower of the highest
/// points reached on each side before the curve dips below the valley's floor (or runs out).
pub fn find_valleys(freqs: &[f64], mag: &[f64], min_freq: f64, min_depth_db: f64) -> Vec<Valley> {
    let n = mag.len();
    let db: Vec<f64> = mag.iter().map(|m| 20.0 * log10(m + 1e-30)).collect();
    let mut out = Vec::new();
    for i in 1..n.saturating_sub(1) {
        if freqs[i] < min_freq {
            continue;
        }
        if !(db[i] < db[i - 1] && db[i] <= db[i + 1]) {
            continue;
        }
        let mut left_top = db[i];
        let mut l = i;
        while l > 0 {
            l -= 1;
            if db[l] < db[i] {
                break;
            }
            left_top = js_max(left_top, db[l]);
        }
        let mut right_top = db[i];
        let mut r = i;
        while r + 1 < n {
            r += 1;
            if db[r] < db[i] {
                break;
            }
            right_top = js_max(right_top, db[r]);
        }
        let depth = left_top.min(right_top) - db[i];
        if depth < min_depth_db {
            continue;
        }
        let (a, b, c) = (db[i - 1], db[i], db[i + 1]);
        let den = a - 2.0 * b + c;
        let off = if den.abs() > 1e-12 { 0.5 * (a - c) / den } else { 0.0 };
        let df = freqs[i + 1] - freqs[i];
        // the half-depth crossings, interpolated (a side that runs off the grid ends at the grid's edge)
        let level = db[i] + 0.5 * depth;
        let mut lo = i;
        while lo > 0 && db[lo] < level {
            lo -= 1;
        }
        let mut hi = i;
        while hi + 1 < n && db[hi] < level {
            hi += 1;
        }
        let cross = |inside: usize, outside: usize| {
            let (d0, d1) = (db[inside], db[outside]);
            if d1 > d0 && d1 >= level { freqs[inside] + (freqs[outside] - freqs[inside]) * ((level - d0) / (d1 - d0)) } else { freqs[outside] }
        };
        let width = cross(hi.saturating_sub(1).max(i), hi) - cross((lo + 1).min(i), lo);
        out.push(Valley { freq: freqs[i] + off * df, depth_db: depth, db: b - 0.25 * (a - c) * off, width_hz: width });
    }
    out
}

/// Which segments to probe.
#[derive(Clone, Debug, PartialEq)]
enum Select {
    All,
    Index(usize),
    /// the `nth` (from 0) planned segment whose symbol this is
    Symbol(String, usize),
}

struct Opts {
    ipa: String,
    select: Select,
    /// where in the segment: 0 its start, 1 its end
    at: f64,
    body: String,
    f0: f64,
    step: f64,
    fmax: f64,
    json: bool,
    full: bool,
    list: bool,
    inventory: bool,
    jobs: usize,
    /// targets forced onto the picked segment's gestures before measuring (a what-if)
    set: Vec<(ControlKey, f64)>,
}

const USAGE: &str = "\
usage: chimera probe \"<ipa>\" [--seg all|<index>|<symbol>] [--nth n] [--at 0..1] [--body male|female|child]
                              [--f0 hz] [--step hz] [--fmax hz] [--set key=value,...] [--full] [--json] [--list]
       chimera probe --inventory [--body male|female|child] [--jobs n] [--json]

  --seg    the planned segment(s) to measure: all (default), an index, or a symbol (first match; --nth picks a later one)
  --at     where in the segment to measure, 0 = start, 1 = end (default 0.5, the midpoint)
  --full   also print the posture, the active gestures and the area function
  --list   print the planned segments and their times, and measure nothing
  --set    a what-if: force these control targets (tbX=1.8,root=-0.6) onto the picked segment's gestures before
           measuring; a key the gesture does not define is added. Repeatable. Not with --inventory
  --step   frequency grid step (Hz, default 4); --fmax its top (Hz, default 8000)
  --inventory  every vowel and consonant of the inventory, each in /əˈCɑ/, as markdown tables (or JSON)";

fn parse(a: &[String]) -> Result<Opts, String> {
    let mut o = Opts {
        ipa: String::new(),
        select: Select::All,
        at: 0.5,
        body: "male".into(),
        f0: 0.0,
        step: 4.0,
        fmax: 8000.0,
        json: false,
        full: false,
        list: false,
        inventory: false,
        jobs: std::thread::available_parallelism().map_or(1, |n| n.get()),
        set: Vec::new(),
    };
    let (mut seg, mut nth) = (None::<String>, 0usize);
    let mut f0 = None::<f64>;
    let mut i = 0;
    let value = |i: &mut usize, flag: &str| -> Result<String, String> {
        *i += 1;
        a.get(*i).cloned().ok_or_else(|| format!("{flag} needs a value\n\n{USAGE}"))
    };
    let number = |s: String, flag: &str| -> Result<f64, String> { s.parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| format!("{flag}: {s:?} is not a number")) };
    while i < a.len() {
        match a[i].as_str() {
            "--seg" => seg = Some(value(&mut i, "--seg")?),
            "--nth" => nth = number(value(&mut i, "--nth")?, "--nth")? as usize,
            "--at" => o.at = number(value(&mut i, "--at")?, "--at")?,
            "--body" => o.body = value(&mut i, "--body")?,
            "--f0" => f0 = Some(number(value(&mut i, "--f0")?, "--f0")?),
            "--step" => o.step = number(value(&mut i, "--step")?, "--step")?,
            "--fmax" => o.fmax = number(value(&mut i, "--fmax")?, "--fmax")?,
            "--jobs" => o.jobs = number(value(&mut i, "--jobs")?, "--jobs")? as usize,
            "--set" => o.set.extend(parse_set(&value(&mut i, "--set")?)?),
            "--json" => o.json = true,
            "--full" => o.full = true,
            "--list" => o.list = true,
            "--inventory" => o.inventory = true,
            "-h" | "--help" => return Err(USAGE.to_string()),
            s if s.starts_with("--") => return Err(format!("unknown option {s}\n\n{USAGE}")),
            s => {
                if !o.ipa.is_empty() {
                    return Err(format!("more than one IPA text ({:?} and {s:?}): quote it\n\n{USAGE}", o.ipa));
                }
                o.ipa = s.to_string();
            }
        }
        i += 1;
    }
    if !(0.0..=1.0).contains(&o.at) {
        return Err(format!("--at {} is outside 0..1", o.at));
    }
    if o.step <= 0.0 || o.fmax <= F_MIN + o.step {
        return Err(format!("--step {} and --fmax {} make no frequency grid", o.step, o.fmax));
    }
    o.jobs = o.jobs.max(1);
    o.f0 = f0.unwrap_or(match o.body.as_str() {
        "female" => 200.0,
        "child" => 250.0,
        _ => 110.0,
    });
    o.select = match seg.as_deref() {
        None | Some("all") => Select::All,
        Some(s) => match s.parse::<usize>() {
            Ok(k) => Select::Index(k),
            Err(_) => Select::Symbol(s.to_string(), nth),
        },
    };
    if o.inventory {
        if !o.ipa.is_empty() {
            return Err(format!("--inventory takes no IPA text\n\n{USAGE}"));
        }
        if !o.set.is_empty() {
            return Err(format!("--set changes one planned segment; --inventory has none\n\n{USAGE}"));
        }
    } else if o.ipa.is_empty() {
        return Err(USAGE.to_string());
    }
    Ok(o)
}

/// `tbX=1.8,root=-0.6` → control keys and values.
fn parse_set(s: &str) -> Result<Vec<(ControlKey, f64)>, String> {
    s.split(',')
        .map(|kv| {
            let (k, v) = kv.split_once('=').ok_or_else(|| format!("--set {kv:?}: write key=value"))?;
            let key = ControlKey::from_name(k.trim()).ok_or_else(|| format!("--set: {k:?} is not a control key (the posture lines of --full name them)"))?;
            let x = v.trim().parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| format!("--set {k}: {v:?} is not a number"))?;
            Ok((key, x))
        })
        .collect()
}

/// Put `set` into every gesture of a picked segment: the ones labelled with its symbol that overlap
/// it. A key the gesture did not define is added, so a what-if can give /l/ a tongue body.
fn force(plan: &mut Plan, picks: &[usize], set: &[(ControlKey, f64)]) -> Result<(), String> {
    for &i in picks {
        let (sym, t0, t1) = {
            let s = &plan.segments[i];
            (s.ipa.clone(), s.t0, s.t1)
        };
        let mut n = 0;
        for g in plan.gestures.iter_mut().filter(|g| g.label_str() == sym && g.t0 < t1 && g.t1 > t0) {
            for &(k, x) in set {
                g.targets.set(k, x);
            }
            n += 1;
        }
        if n == 0 {
            return Err(format!("--set: no gesture labelled {sym:?} overlaps segment {i}"));
        }
    }
    Ok(())
}

/// The utterance the way `render speech` plans it.
fn plan(ipa: &str, body_name: &str, f0: f64) -> Plan {
    plan_segments(&tokenize_ipa(ipa), body_name, f0)
}

fn plan_segments(segs: &[Segment], body_name: &str, f0: f64) -> Plan {
    plan_utterance(segs, &PlanOptions { body: body_name.into(), t0: PLAN_T0, f0: Some(f0), english_speech: true, ..Default::default() })
}

fn pick(plan: &Plan, select: &Select) -> Result<Vec<usize>, String> {
    let n = plan.segments.len();
    match select {
        Select::All => Ok((0..n).collect()),
        Select::Index(k) if *k < n => Ok(vec![*k]),
        Select::Index(k) => Err(format!("segment {k}: the plan has {n} (0..{})", n.saturating_sub(1))),
        Select::Symbol(s, nth) => plan
            .segments
            .iter()
            .enumerate()
            .filter(|(_, g)| g.ipa == *s)
            .nth(*nth)
            .map(|(i, _)| vec![i])
            .ok_or_else(|| format!("no segment {s:?} (occurrence {nth}) in the plan: {}", segment_names(plan))),
    }
}

fn segment_names(plan: &Plan) -> String {
    plan.segments.iter().enumerate().map(|(i, s)| format!("{i}:{}", s.ipa)).collect::<Vec<_>>().join(" ")
}

/// What the voice was doing at one probe.
struct Measured {
    index: usize,
    seg: PlannedSegment,
    /// the time asked for, and the control step's time the geometry belongs to (s)
    t_want: f64,
    t_state: f64,
    posture: [f64; N_ARTIC],
    target: [f64; N_ARTIC],
    velum_port: f64,
    ph_areas: Vec<f64>,
    or_areas: Vec<f64>,
    ph_min: Vec<f64>,
    or_min: Vec<f64>,
    ph_len: f64,
    or_len: f64,
    /// (label, strength, activation) of each gesture active at t_want
    active: Vec<(String, f64, f64)>,
    sealed: bool,
    poles: Vec<Peak>,
    zeros: Vec<Valley>,
}

impl Measured {
    /// The narrowest sub-section of the whole tract: (area cm², distance from the glottis cm).
    fn narrowest(&self) -> (f64, f64) {
        let (mut best, mut at) = (f64::INFINITY, 0.0);
        let dx_ph = self.ph_len / self.ph_min.len() as f64;
        let dx_or = self.or_len / self.or_min.len() as f64;
        for (i, &a) in self.ph_min.iter().enumerate() {
            if a < best {
                (best, at) = (a, (i as f64 + 0.5) * dx_ph);
            }
        }
        for (i, &a) in self.or_min.iter().enumerate() {
            if a < best {
                (best, at) = (a, self.ph_len + (i as f64 + 0.5) * dx_or);
            }
        }
        (best, at)
    }

    fn formants(&self) -> Vec<f64> {
        self.poles.iter().take(5).map(|p| p.freq).collect()
    }
}

/// Run the voice through `plan` once and measure each of `picks` at `at` of its segment.
fn measure(plan: &Plan, body_name: &str, f0: f64, at: f64, picks: &[usize], freqs: &[f64]) -> Result<Vec<Measured>, String> {
    let mut voice = HumanVoice::new(FS, body(body_name)?, 2);
    voice.set_source(&SourcePatch::f0(f0));
    voice.schedule(&plan.gestures);
    let mut order: Vec<(f64, usize)> = picks
        .iter()
        .map(|&i| {
            let s = &plan.segments[i];
            (s.t0 + at * (s.t1 - s.t0), i)
        })
        .collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::with_capacity(order.len());
    // one block is one control step: 64 output samples at 2x oversampling
    let mut block = [0f32; 64];
    for (t, i) in order {
        while voice.clock < t {
            voice.render(&mut block);
        }
        out.push(snapshot(&voice, plan, i, t, freqs));
    }
    out.sort_by_key(|m| m.index);
    Ok(out)
}

fn snapshot(voice: &HumanVoice, plan: &Plan, index: usize, t_want: f64, freqs: &[f64]) -> Measured {
    let air = &voice.airway;
    let el = air.net.linear_elements();
    let h = transfer_function(&el, air.pharynx.first_node(), freqs, &[air.glottis_port]);
    // a closure leaves only the walls to radiate: the poles and zeros are listed, but flagged
    let sealed = !reaches_outside(&el, air.pharynx.first_node(), air.glottis_port);
    let poles = find_peaks(freqs, &h.mag, MIN_POLE_HZ);
    let zeros = find_valleys(freqs, &h.mag, MIN_ZERO_HZ, MIN_ZERO_DEPTH_DB);
    let active = voice.score.active_at(t_want).map(|g| (g.label_str().to_string(), g.strength, activation(g, t_want))).collect();
    Measured {
        index,
        seg: plan.segments[index].clone(),
        t_want,
        t_state: voice.clock,
        posture: voice.artic.x.to_array(),
        target: voice.artic.effective.to_array(),
        velum_port: air.frame.as_ref().map_or(0.0, |f| f.velum_port),
        ph_areas: air.ph_areas.clone(),
        or_areas: air.or_areas.clone(),
        ph_min: air.ph_min.clone(),
        or_min: air.or_min.clone(),
        ph_len: air.ph_len,
        or_len: air.or_len,
        active,
        sealed,
        poles,
        zeros,
    }
}

/// Whether an open acoustic path joins the injection node to a radiating node (the lips or the
/// nostrils), the glottis port cut: false for a stop's closure, which only the walls then radiate.
fn reaches_outside(el: &LinearElements, inject: usize, cut: usize) -> bool {
    let mut seen = vec![false; el.n_nodes];
    let mut stack = vec![inject];
    seen[inject] = true;
    while let Some(m) = stack.pop() {
        if el.rad_nodes.contains(&m) {
            return true;
        }
        for j in 0..el.n_branches {
            if !el.open[j] || j == cut {
                continue;
            }
            let k = if el.a[j] == m {
                el.b[j]
            } else if el.b[j] == m {
                el.a[j]
            } else {
                continue;
            };
            if !seen[k] {
                seen[k] = true;
                stack.push(k);
            }
        }
    }
    false
}

fn grid(step: f64, fmax: f64) -> Vec<f64> {
    let n = ((fmax - F_MIN) / step).floor() as usize + 1;
    (0..n).map(|i| F_MIN + step * i as f64).collect()
}

fn round(x: f64, d: i32) -> f64 {
    let k = 10f64.powi(d);
    (x * k).round() / k
}

fn named(vals: &[f64; N_ARTIC], d: i32) -> Value {
    let mut m = serde_json::Map::new();
    for (k, n) in ArticKey::NAMES.iter().enumerate() {
        m.insert((*n).to_string(), json!(round(vals[k], d)));
    }
    Value::Object(m)
}

fn to_json(m: &Measured) -> Value {
    let (amin, at_cm) = m.narrowest();
    json!({
        "index": m.index,
        "ipa": m.seg.ipa,
        "kind": m.seg.kind,
        "stress": m.seg.stress,
        "t0": round(m.seg.t0, 5),
        "t1": round(m.seg.t1, 5),
        "tWanted": round(m.t_want, 5),
        "tState": round(m.t_state, 5),
        "posture": named(&m.posture, 4),
        "target": named(&m.target, 4),
        "velumPortCm2": round(m.velum_port, 5),
        "active": m.active.iter().map(|(l, s, a)| json!({ "label": l, "strength": round(*s, 3), "activation": round(*a, 4) })).collect::<Vec<_>>(),
        "area": {
            "pharynxLenCm": round(m.ph_len, 4),
            "oralLenCm": round(m.or_len, 4),
            "pharynx": m.ph_areas.iter().map(|a| round(*a, 4)).collect::<Vec<_>>(),
            "oral": m.or_areas.iter().map(|a| round(*a, 4)).collect::<Vec<_>>(),
            "pharynxMin": m.ph_min.iter().map(|a| round(*a, 4)).collect::<Vec<_>>(),
            "oralMin": m.or_min.iter().map(|a| round(*a, 4)).collect::<Vec<_>>(),
            "narrowestCm2": round(amin, 4),
            "narrowestAtCm": round(at_cm, 3),
        },
        "sealed": m.sealed,
        "formants": m.formants().iter().map(|f| round(*f, 1)).collect::<Vec<_>>(),
        "poles": m.poles.iter().map(|p| json!({ "freq": round(p.freq, 1), "bw": if p.bw.is_finite() { json!(round(p.bw, 1)) } else { Value::Null }, "db": round(p.db, 2) })).collect::<Vec<_>>(),
        "zeros": m.zeros.iter().map(|z| json!({ "freq": round(z.freq, 1), "depthDb": round(z.depth_db, 2), "widthHz": round(z.width_hz, 1), "db": round(z.db, 2) })).collect::<Vec<_>>(),
    })
}

fn hz(x: f64) -> String {
    fixed(x, 0)
}

fn list_hz(xs: impl Iterator<Item = f64>, n: usize) -> String {
    let v: Vec<String> = xs.take(n).map(hz).collect();
    if v.is_empty() { "–".into() } else { v.join(" ") }
}

/// One line per segment: the formants and the zeros below 5 kHz, the narrowest point, the velum.
fn summary_line(m: &Measured) -> String {
    let (amin, at_cm) = m.narrowest();
    let tail = if m.sealed {
        format!("SEALED (walls only)  F {}", list_hz(m.poles.iter().map(|p| p.freq), 4))
    } else {
        format!("F {}  |  zeros {}", list_hz(m.poles.iter().map(|p| p.freq), 4), list_hz(m.zeros.iter().filter(|z| z.freq < 5000.0).map(|z| z.freq), 4))
    };
    format!(
        "{} {} {}  {}–{} ms  Amin {} cm² @ {} cm  port {}  {tail}",
        pad_start(&m.index.to_string(), 2),
        pad_end(&m.seg.ipa, 4),
        pad_end(&m.seg.kind, 9),
        pad_start(&fixed(m.seg.t0 * 1000.0, 0), 4),
        pad_end(&fixed(m.seg.t1 * 1000.0, 0), 4),
        pad_start(&fixed(amin, 2), 5),
        pad_start(&fixed(at_cm, 1), 4),
        pad_start(&fixed(m.velum_port, 2), 4),
    )
}

fn full_block(m: &Measured) -> String {
    let mut s = String::new();
    let (amin, at_cm) = m.narrowest();
    s += &format!(
        "segment {} /{}/ ({}{})  {:.1}–{:.1} ms, measured at {:.1} ms (control step {:.1} ms)\n",
        m.index,
        m.seg.ipa,
        m.seg.kind,
        m.seg.stress.map_or(String::new(), |k| format!(", stress {k}")),
        m.seg.t0 * 1000.0,
        m.seg.t1 * 1000.0,
        m.t_want * 1000.0,
        m.t_state * 1000.0
    );
    s += "posture (target in brackets):\n";
    for (k, n) in ArticKey::NAMES.iter().enumerate() {
        s += &format!("  {} {}  [{}]\n", pad_end(n, 12), pad_start(&fixed(m.posture[k], 3), 7), fixed(m.target[k], 3));
    }
    s += &format!("  velum port   {} cm²\n", fixed(m.velum_port, 3));
    if !m.active.is_empty() {
        let g: Vec<String> = m.active.iter().map(|(l, st, a)| format!("{}({:.1}×{:.2})", if l.is_empty() { "·" } else { l }, st, a)).collect();
        s += &format!("gestures active (strength × activation): {}\n", g.join(" "));
    }
    let row = |name: &str, len: f64, a: &[f64], min: &[f64]| {
        let fmt = |v: &[f64]| v.iter().map(|x| fixed(*x, 2)).collect::<Vec<_>>().join(" ");
        format!("  {name} {len:.2} cm, {} sections\n    mean {}\n    min  {}\n", a.len(), fmt(a), fmt(min))
    };
    s += "area function (cm², glottis → lips):\n";
    s += &row("pharynx", m.ph_len, &m.ph_areas, &m.ph_min);
    s += &row("oral   ", m.or_len, &m.or_areas, &m.or_min);
    s += &format!("  narrowest {} cm² at {} cm from the glottis\n", fixed(amin, 3), fixed(at_cm, 2));
    if m.sealed {
        s += "SEALED: no open path from the glottis to the lips or nostrils; only the walls radiate, so these are not formants\n";
    }
    {
        s += "poles (peaks of |H|):\n";
        for (i, p) in m.poles.iter().enumerate() {
            s += &format!("  P{}  {} Hz  bw {}  {} dB\n", i + 1, pad_start(&fixed(p.freq, 0), 5), if p.bw.is_finite() { pad_start(&fixed(p.bw, 0), 4) } else { "   –".into() }, fixed(p.db, 1));
        }
        s += "zeros (valleys of |H|, ≥ 3 dB deep):\n";
        for (i, z) in m.zeros.iter().enumerate() {
            s += &format!("  Z{}  {} Hz  depth {} dB  width {} Hz  {} dB\n", i + 1, pad_start(&fixed(z.freq, 0), 5), pad_start(&fixed(z.depth_db, 1), 5), pad_start(&fixed(z.width_hz, 0), 4), fixed(z.db, 1));
        }
    }
    s
}

pub fn run(a: &[String]) -> Result<(), String> {
    let o = parse(a)?;
    if o.inventory {
        return inventory(&o);
    }
    for line in skipped_ipa(&o.ipa).warnings() {
        eprintln!("warning: {line}");
    }
    let mut plan = plan(&o.ipa, &o.body, o.f0);
    if plan.segments.is_empty() {
        return Err(format!("{:?} plans no segments", o.ipa));
    }
    if o.list {
        if o.json {
            println!("{}", serde_json::to_string_pretty(&json!({ "ipa": o.ipa, "end": plan.end, "segments": plan.segments })).map_err(|e| e.to_string())?);
        } else {
            for (i, s) in plan.segments.iter().enumerate() {
                println!("{} {} {}  {}–{} ms", pad_start(&i.to_string(), 2), pad_end(&s.ipa, 4), pad_end(&s.kind, 9), fixed(s.t0 * 1000.0, 0), fixed(s.t1 * 1000.0, 0));
            }
        }
        return Ok(());
    }
    let picks = pick(&plan, &o.select)?;
    force(&mut plan, &picks, &o.set)?;
    let freqs = grid(o.step, o.fmax);
    let got = measure(&plan, &o.body, o.f0, o.at, &picks, &freqs)?;
    if o.json {
        let v = json!({
            "ipa": o.ipa,
            "body": o.body,
            "f0": o.f0,
            "at": o.at,
            "set": o.set.iter().map(|(k, x)| format!("{}={}", k.name(), x)).collect::<Vec<_>>(),
            "freqGridHz": { "from": F_MIN, "step": o.step, "to": o.fmax },
            "planEnd": round(plan.end, 5),
            "segments": plan.segments.iter().enumerate().map(|(i, s)| json!({ "index": i, "ipa": s.ipa, "kind": s.kind, "t0": round(s.t0, 5), "t1": round(s.t1, 5) })).collect::<Vec<_>>(),
            "probes": got.iter().map(to_json).collect::<Vec<_>>(),
        });
        println!("{}", serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?);
        return Ok(());
    }
    let forced = if o.set.is_empty() { String::new() } else { format!("  forced: {}", o.set.iter().map(|(k, x)| format!("{}={}", k.name(), x)).collect::<Vec<_>>().join(" ")) };
    println!("probe {:?}  {} body, f0 {} Hz, at {:.0} % of each segment{forced}", o.ipa, o.body, o.f0, o.at * 100.0);
    for m in &got {
        if o.full {
            println!("{}", full_block(m));
        } else {
            println!("{}", summary_line(m));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// the whole inventory

/// Where a phone is measured. A consonant is measured in /əˈCɑ/, a stressed syllable after a schwa,
/// the frame the Phase 0 baseline was taken in. A vowel is measured steady, as `ˈV` (long enough to
/// reach its target: /u/'s 391 / 1040 / 2233 Hz is this) and in /əˈVɑ/, where it is short and is
/// still moving (/u/ 423 / 1127 Hz): both are the engine, and a controller sees the second.
#[derive(Clone, Copy, PartialEq)]
enum Frame {
    Steady,
    Between,
}

impl Frame {
    /// The frame's text with a stand-in letter for the phone, and the stand-in's segment. The phone
    /// is put in that segment after tokenizing, so a symbol IPA text cannot spell (`t̪`, the
    /// Mandarin and Finnish vowels) is measured like any other.
    fn stand_in(self, vowel: bool) -> (String, usize) {
        let c = if vowel { "ɑ" } else { "p" };
        match self {
            Frame::Steady => (format!("ˈ{c}"), 0),
            Frame::Between => (format!("əˈ{c}ɑ"), 1),
        }
    }
}

/// One phone of the inventory with what was measured.
struct Row {
    symbol: String,
    group: &'static str,
    detail: String,
    steady: Option<Measured>,
    between: Option<Measured>,
}

/// Every vowel with a calibrated sound and every consonant of the inventory: symbol, group, description.
fn phone_list() -> Vec<(String, &'static str, String)> {
    let mut v: Vec<(String, &'static str, String)> = Vec::new();
    for r in VOWELS {
        if is_vowel(r.ipa, BodyMix::MALE) {
            v.push((r.ipa.to_string(), "vowel", format!("“{}”", r.example)));
        }
    }
    for c in chimera::phonetics::inventory::consonants() {
        if consonant_symbols().contains(&c.ipa) {
            v.push((c.ipa.to_string(), "consonant", format!("{} {}", c.place, c.manner.as_str())));
        }
    }
    v
}

fn probe_in(symbol: &str, vowel: bool, frame: Frame, body_name: &str, f0: f64, at: f64, freqs: &[f64]) -> Result<Option<Measured>, String> {
    let (text, k) = frame.stand_in(vowel);
    let mut segs = tokenize_ipa(&text);
    segs[k].ipa = symbol.to_string();
    let plan = plan_segments(&segs, body_name, f0);
    // the first segment of this symbol (after the schwa, in the frame that has one)
    let skip = usize::from(frame == Frame::Between);
    let Some(i) = plan.segments.iter().enumerate().skip(skip).find(|(_, s)| s.ipa == symbol).map(|(i, _)| i) else {
        return Ok(None);
    };
    Ok(measure(&plan, body_name, f0, at, &[i], freqs)?.pop())
}

fn inventory(o: &Opts) -> Result<(), String> {
    let freqs = grid(o.step, o.fmax);
    let phones = phone_list();
    // the measurements to take, in table order: (phone, frame)
    let jobs: Vec<(usize, Frame)> = phones
        .iter()
        .enumerate()
        .flat_map(|(k, p)| if p.1 == "vowel" { vec![(k, Frame::Steady), (k, Frame::Between)] } else { vec![(k, Frame::Between)] })
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(Vec::with_capacity(jobs.len()));
    std::thread::scope(|s| {
        for _ in 0..o.jobs.min(jobs.len()).max(1) {
            s.spawn(|| {
                loop {
                    let j = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(&(k, frame)) = jobs.get(j) else { break };
                    let r = probe_in(&phones[k].0, phones[k].1 == "vowel", frame, &o.body, o.f0, o.at, &freqs);
                    done.lock().unwrap().push((j, r));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|d| d.0);
    let mut rows: Vec<Row> = phones.into_iter().map(|(symbol, group, detail)| Row { symbol, group, detail, steady: None, between: None }).collect();
    for (j, r) in done {
        let (k, frame) = jobs[j];
        let m = r?;
        match frame {
            Frame::Steady => rows[k].steady = m,
            Frame::Between => rows[k].between = m,
        }
    }
    if o.json {
        let v = json!({
            "body": o.body,
            "f0": o.f0,
            "at": o.at,
            "frames": { "steady": "ˈV (vowels)", "between": "əˈCɑ (consonants), əˈVɑ (vowels)" },
            "phones": rows.iter().map(|r| json!({
                "symbol": r.symbol,
                "group": r.group,
                "detail": r.detail,
                "steady": r.steady.as_ref().map(to_json),
                "between": r.between.as_ref().map(to_json),
            })).collect::<Vec<_>>(),
        });
        println!("{}", serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?);
        return Ok(());
    }
    print!("{}", markdown(&rows, o));
    Ok(())
}

fn cell_hz(xs: impl Iterator<Item = f64>, n: usize) -> String {
    let v: Vec<String> = xs.take(n).map(hz).collect();
    if v.is_empty() { "–".into() } else { v.join(" / ") }
}

/// A valley is listed in the tables from this depth (dB): shallower ones are ripples.
const TABLE_ZERO_DEPTH_DB: f64 = 6.0;

fn formant_cell(m: &Option<Measured>, n: usize) -> String {
    match m {
        None => "not in the plan".into(),
        Some(m) if m.sealed => "sealed".into(),
        Some(m) => cell_hz(m.poles.iter().map(|p| p.freq), n),
    }
}

fn markdown(rows: &[Row], o: &Opts) -> String {
    let mut s = format!("{} body, f0 {} Hz, measured at {:.0} % of the segment.\n", o.body, o.f0, o.at * 100.0);
    s += "\n### Vowels\n\n| Phone | Example | Steady `ˈV`: F1 / F2 / F3 / F4 (Hz) | In `əˈVɑ`: F1 / F2 / F3 (Hz) | Narrowest, steady (cm²) | ms, steady |\n| --- | --- | --- | --- | --- | --- |\n";
    for r in rows.iter().filter(|r| r.group == "vowel") {
        s += &format!(
            "| {} | {} | {} | {} | {} | {} |\n",
            r.symbol,
            r.detail,
            formant_cell(&r.steady, 4),
            formant_cell(&r.between, 3),
            r.steady.as_ref().map_or("–".into(), |m| fixed(m.narrowest().0, 2)),
            r.steady.as_ref().map_or("–".into(), |m| fixed((m.seg.t1 - m.seg.t0) * 1000.0, 0))
        );
    }
    s += &format!("\n### Consonants, in `əˈCɑ`\n\n| Phone | What | Poles (Hz) | Valleys of \\|H\\| below 5 kHz, at least {TABLE_ZERO_DEPTH_DB:.0} dB deep (Hz) | Narrowest (cm²) | Velum port (cm²) | ms |\n| --- | --- | --- | --- | --- | --- | --- |\n");
    for r in rows.iter().filter(|r| r.group == "consonant") {
        match &r.between {
            None => s += &format!("| {} | {} | not in the plan | | | | |\n", r.symbol, r.detail),
            Some(m) => {
                s += &format!(
                    "| {} | {} | {} | {} | {} | {} | {} |\n",
                    r.symbol,
                    r.detail,
                    formant_cell(&r.between, 4),
                    if m.sealed { "–".into() } else { cell_hz(m.zeros.iter().filter(|z| z.freq < 5000.0 && z.depth_db >= TABLE_ZERO_DEPTH_DB).map(|z| z.freq), 4) },
                    fixed(m.narrowest().0, 2),
                    fixed(m.velum_port, 2),
                    fixed((m.seg.t1 - m.seg.t0) * 1000.0, 0)
                );
            }
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// |H| with two notches: at 1000 Hz 20 dB deep and at 3000 Hz 1 dB deep, over a flat 0 dB floor.
    fn notched() -> (Vec<f64>, Vec<f64>) {
        let freqs: Vec<f64> = (0..400).map(|i| 25.0 * i as f64).collect();
        let mag = freqs
            .iter()
            .map(|&f| {
                let n1 = 1.0 - 0.9 * (-((f - 1000.0) / 40.0).powi(2)).exp();
                let n2 = 1.0 - 0.109 * (-((f - 3000.0) / 40.0).powi(2)).exp();
                n1 * n2
            })
            .collect();
        (freqs, mag)
    }

    #[test]
    fn valleys_find_the_deep_notch_and_skip_the_shallow_one() {
        let (f, m) = notched();
        let v = find_valleys(&f, &m, 100.0, 3.0);
        assert_eq!(v.len(), 1, "{v:?}");
        assert!((v[0].freq - 1000.0).abs() < 2.0, "{v:?}");
        assert!(v[0].depth_db > 19.0 && v[0].depth_db < 21.0, "{v:?}");
        // the Gaussian notch 1 − 0.9·exp(−(Δf/40)²) is 20 dB down at its centre and 10 dB down 20.9 Hz
        // either side: 42 Hz wide at half depth (the grid is 25 Hz, so within a step)
        assert!(v[0].width_hz > 30.0 && v[0].width_hz < 55.0, "{v:?}");
        let v = find_valleys(&f, &m, 100.0, 0.5);
        assert_eq!(v.len(), 2, "{v:?}");
        assert!((v[1].freq - 3000.0).abs() < 2.0, "{v:?}");
    }

    #[test]
    fn valleys_honour_the_lowest_frequency() {
        let (f, m) = notched();
        assert!(find_valleys(&f, &m, 1500.0, 3.0).is_empty());
    }

    #[test]
    fn a_curve_with_no_valley_has_none() {
        let f: Vec<f64> = (0..100).map(|i| i as f64 * 10.0).collect();
        let m: Vec<f64> = f.iter().map(|x| 1.0 + x / 1000.0).collect();
        assert!(find_valleys(&f, &m, 0.0, 0.1).is_empty());
    }

    #[test]
    fn the_grid_runs_from_the_floor_to_the_top_in_steps() {
        let g = grid(4.0, 8000.0);
        assert_eq!((g[0], g[1]), (40.0, 44.0));
        assert!((*g.last().unwrap() - 8000.0).abs() < 4.0);
        assert!(g.windows(2).all(|w| (w[1] - w[0] - 4.0).abs() < 1e-9));
    }

    #[test]
    fn arguments_pick_segments_by_index_symbol_and_occurrence() {
        let args = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(parse(&args(&["əˈlɑ"])).unwrap().select, Select::All);
        assert_eq!(parse(&args(&["əˈlɑ", "--seg", "2"])).unwrap().select, Select::Index(2));
        assert_eq!(parse(&args(&["əˈlɑ", "--seg", "ɑ", "--nth", "1"])).unwrap().select, Select::Symbol("ɑ".into(), 1));
        assert!(parse(&args(&["əˈlɑ", "--at", "2"])).is_err());
        assert!(parse(&args(&["a", "b"])).is_err());
        assert!(parse(&args(&[])).is_err());
        assert!(parse(&args(&["--inventory", "x"])).is_err());
        assert!(parse(&args(&["a", "--nope"])).is_err());
    }

    #[test]
    fn set_takes_key_value_pairs_and_refuses_what_it_cannot_read() {
        let args = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let o = parse(&args(&["əˈlɑ", "--set", "tbX=1.8, root=-0.6", "--set", "velum=0.3"])).unwrap();
        let names: Vec<_> = o.set.iter().map(|(k, x)| (k.name(), *x)).collect();
        assert_eq!(names, [("tbX", 1.8), ("root", -0.6), ("velum", 0.3)]);
        assert!(parse(&args(&["a", "--set", "tbX"])).is_err(), "no value");
        assert!(parse(&args(&["a", "--set", "tbX=high"])).is_err(), "not a number");
        assert!(parse(&args(&["a", "--set", "tongue=1"])).is_err(), "not a key");
        assert!(parse(&args(&["--inventory", "--set", "tbX=1"])).is_err(), "nothing to force in an inventory");
    }
}

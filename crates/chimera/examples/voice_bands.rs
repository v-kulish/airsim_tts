//! The spectral balance of a steady vowel, the way the TSP judge measures a stressed vowel's
//! (`vowel band`, `H1-H2`), with the source's and the glottis's parameters one flag away, to see
//! where a band's level comes from before changing anything:
//!
//!   cargo run --release -q -p chimera --example voice_bands                       # six vowels, male, defaults
//!   cargo run --release -q -p chimera --example voice_bands -- --vowels ɑ,i --body female
//!   cargo run --release -q -p chimera --example voice_bands -- --vowels ɑ --sweep glottis.chink=0.008,0.004,0
//!   cargo run --release -q -p chimera --example voice_bands -- --vowels ɑ --set source.tension=0.7
//!
//! `--set source.<name>=<x>` (f0 pressure breathiness tension fry roughness brightness drift) changes the
//! voice's source; `--set glottis.<name>=<x>` (chink open_quotient skew closure_sharpness amplitude
//! effort jitter shimmer) changes the glottis after the source has set it; `--set airway.noise_scale=<x>`
//! scales every turbulence noise source of the airway (`airway.noise_glottis|noise_constriction|noise_teeth`
//! set one source's gain, in the airway's own units: 3.2e-6, 1.364e-6, 3.0e-6). `--sweep name=a,b,c` renders
//! once per value. Bands are each re the 0–8 kHz total, in dB, from a 4096-point Hann window over the
//! last 0.25 s of 1 s; `dBFS` is the window's RMS (the level a change has to hold); `noise` is the 4–8 kHz power between the harmonics (more than 0.3 f0 from a
//! multiple of f0) re the total, which is what the harmonics do not account for.
use chimera::analysis::fft::{Fft, hann};
use chimera::anatomy::human::{BODY_CHILD, BODY_FEMALE, BODY_MALE, BodyMix};
use chimera::phonetics::planner::vowel_artic;
use chimera::voice::human_voice::{HumanVoice, SourcePatch};

const FS: f64 = 48000.0;
const N: usize = 4096;
const BANDS: [(f64, f64); 5] = [(0.0, 500.0), (500.0, 1000.0), (1000.0, 2000.0), (2000.0, 4000.0), (4000.0, 8000.0)];

/// the TSP speakers' stressed vowels, median over tokens (`out/baseline/tsp/score.json`, training)
const SPEAKERS_MALE: ([f64; 5], f64) = ([-3.25, -4.29, -10.65, -18.56, -35.04], -3.99);
const SPEAKERS_FEMALE: ([f64; 5], f64) = ([-5.92, -3.43, -10.82, -16.39, -29.26], -2.94);

#[derive(Clone)]
struct Change {
    name: String,
    value: f64,
}

fn parse_change(s: &str) -> Change {
    let (name, value) = s.split_once('=').unwrap_or_else(|| panic!("{s:?}: write name=value"));
    Change { name: name.into(), value: value.parse().unwrap_or_else(|_| panic!("{s:?}: not a number")) }
}

fn apply_source(v: &mut HumanVoice, changes: &[Change], f0: f64) {
    let mut p = SourcePatch::f0(f0);
    for c in changes.iter().filter(|c| c.name.starts_with("source.")) {
        match &c.name["source.".len()..] {
            "f0" => p.f0 = Some(c.value),
            "pressure" => p.pressure = Some(c.value),
            "breathiness" => p.breathiness = Some(c.value),
            "tension" => p.tension = Some(c.value),
            "fry" => p.fry = Some(c.value),
            "roughness" => p.roughness = Some(c.value),
            "brightness" => p.brightness = Some(c.value),
            "drift" => p.drift = Some(c.value),
            other => panic!("unknown source parameter {other}"),
        }
    }
    v.set_source(&p);
    for c in changes.iter().filter(|c| c.name.starts_with("airway.")) {
        match &c.name["airway.".len()..] {
            "noise_scale" => v.airway.net.noise_scale = c.value,
            "noise_glottis" => v.airway.noise_gain.glottis = c.value,
            "noise_constriction" => v.airway.noise_gain.constriction = c.value,
            "noise_teeth" => v.airway.noise_gain.teeth = c.value,
            other => panic!("unknown airway parameter {other}"),
        }
    }
    for c in changes.iter().filter(|c| c.name.starts_with("glottis.")) {
        let g = &mut v.glottis.params;
        match &c.name["glottis.".len()..] {
            "chink" => g.chink = c.value,
            "open_quotient" => g.open_quotient = c.value,
            "skew" => g.skew = c.value,
            "closure_sharpness" => g.closure_sharpness = c.value,
            "amplitude" => g.amplitude = c.value,
            "effort" => g.effort = c.value,
            "jitter" => g.jitter = c.value,
            "shimmer" => g.shimmer = c.value,
            other => panic!("unknown glottis parameter {other}"),
        }
    }
}

struct Result {
    bands: [f64; 5],
    h1h2: f64,
    noise: f64,
    /// the window's RMS (dBFS): what holding the vowel's level means
    level: f64,
    /// harmonic levels re H1 (dB) at the k-th multiple of f0, for k = 1, 2, 4, 8, 16, 32
    harmonics: [f64; 6],
}

fn analyse(x: &[f32], f0: f64) -> Result {
    let fft = Fft::new(4 * N);
    let w = hann(N);
    let (mut re, mut im) = (vec![0.0; 4 * N], vec![0.0; 4 * N]);
    for i in 0..N {
        re[i] = x[i] as f64 * w[i];
    }
    fft.transform(&mut re, &mut im);
    let bin = FS / (4 * N) as f64;
    let pw: Vec<f64> = (0..2 * N).map(|k| re[k] * re[k] + im[k] * im[k]).collect();
    let band = |lo: f64, hi: f64| -> f64 { pw.iter().enumerate().filter(|(k, _)| (lo..hi).contains(&(*k as f64 * bin))).map(|(_, v)| v).sum() };
    let total = band(0.0, 8000.0) + 1e-30;
    let mut bands = [0.0; 5];
    for (k, (lo, hi)) in BANDS.iter().enumerate() {
        bands[k] = 10.0 * (band(*lo, *hi) / total).log10();
    }
    // the largest bin within 12 % of a multiple of f0 (f0 drifts and has jitter)
    let peak = |f: f64| -> f64 {
        let (a, b) = (((0.88 * f) / bin) as usize, ((1.12 * f) / bin) as usize);
        (a..=b.min(pw.len() - 1)).map(|k| pw[k]).fold(0.0, f64::max)
    };
    let h1 = peak(f0);
    let h1h2 = 10.0 * (h1 / peak(2.0 * f0).max(1e-30)).log10();
    let mut harmonics = [0.0; 6];
    for (i, k) in [1.0, 2.0, 4.0, 8.0, 16.0, 32.0].iter().enumerate() {
        harmonics[i] = 10.0 * (peak(k * f0) / h1.max(1e-30)).log10();
    }
    // 4-8 kHz power away from the harmonics
    let mut between = 0.0;
    for (k, v) in pw.iter().enumerate() {
        let f = k as f64 * bin;
        if (4000.0..8000.0).contains(&f) {
            let r = (f / f0).fract();
            let d = r.min(1.0 - r) * f0;
            if d > 0.3 * f0 {
                between += v;
            }
        }
    }
    // the in-between bins are 40 % of the band's: scale to the whole band for the comparison
    let noise = 10.0 * (between / 0.4 / total).log10();
    let level = 20.0 * (x[..N].iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>() / N as f64).sqrt().max(1e-9).log10();
    Result { bands, h1h2, noise, level, harmonics }
}

fn render(vowel: &str, body: &str, f0: f64, changes: &[Change]) -> Result {
    let (b, mix) = match body {
        "female" => (BODY_FEMALE, BodyMix::FEMALE),
        "child" => (BODY_CHILD, BodyMix::CHILD),
        _ => (BODY_MALE, BodyMix::MALE),
    };
    let mut v = HumanVoice::new(FS, b, 2);
    apply_source(&mut v, changes, f0);
    let patch = vowel_artic(vowel, mix).unwrap_or_else(|| panic!("{vowel} is not a vowel"));
    v.set_articulation(&patch, None);
    v.set_gate(1.0);
    let mut out = vec![0.0f32; FS as usize];
    for chunk in out.chunks_mut(128) {
        v.render(chunk);
    }
    analyse(&out[out.len() - (0.25 * FS) as usize..], f0)
}

fn row(label: &str, r: &Result) {
    println!(
        "{label:<34} {:>6.1} {:>6.1} {:>6.1} {:>6.1} {:>6.1}  {:>6.1}  {:>6.1}  {:>6.1}   {:>5.0} {:>5.0} {:>5.0} {:>5.0} {:>5.0}",
        r.bands[0], r.bands[1], r.bands[2], r.bands[3], r.bands[4], r.h1h2, r.noise, r.level, r.harmonics[1], r.harmonics[2], r.harmonics[3], r.harmonics[4], r.harmonics[5]
    );
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (mut vowels, mut body, mut sets, mut sweep) = (vec!["ɑ", "i", "u", "ɛ", "æ", "ɔ"].into_iter().map(String::from).collect::<Vec<_>>(), "male".to_string(), Vec::<Change>::new(), None::<(String, Vec<f64>)>);
    let mut i = 0;
    let value = |i: &mut usize| -> String {
        *i += 1;
        a.get(*i).cloned().unwrap_or_else(|| panic!("{} needs a value", a[*i - 1]))
    };
    while i < a.len() {
        match a[i].as_str() {
            "--vowels" => vowels = value(&mut i).split(',').map(String::from).collect(),
            "--body" => body = value(&mut i),
            "--set" => sets.push(parse_change(&value(&mut i))),
            "--sweep" => {
                let s = value(&mut i);
                let (n, vs) = s.split_once('=').expect("--sweep name=a,b,c");
                sweep = Some((n.to_string(), vs.split(',').map(|x| x.parse().expect("a number")).collect()));
            }
            o => panic!("unknown option {o}"),
        }
        i += 1;
    }
    let f0 = sets.iter().find(|c| c.name == "source.f0").map_or(if body == "female" { 200.0 } else if body == "child" { 250.0 } else { 110.0 }, |c| c.value);
    println!("{body} body, f0 {f0} Hz; bands re the 0-8 kHz total (dB), H1-H2 (dB), noise = 4-8 kHz between the harmonics, harmonics re H1 at 2 4 8 16 32 f0 (dB)");
    println!("{:<34} {:>6} {:>6} {:>6} {:>6} {:>6}  {:>6}  {:>6}  {:>6}   {:>5} {:>5} {:>5} {:>5} {:>5}", "", "0-.5k", ".5-1k", "1-2k", "2-4k", "4-8k", "H1-H2", "noise", "dBFS", "x2", "x4", "x8", "x16", "x32");
    let (bands, h1h2) = if body == "female" { SPEAKERS_FEMALE } else { SPEAKERS_MALE };
    println!("{:<34} {:>6.1} {:>6.1} {:>6.1} {:>6.1} {:>6.1}  {:>6.1}", "TSP speakers (all vowels)", bands[0], bands[1], bands[2], bands[3], bands[4], h1h2);
    if !sets.is_empty() {
        println!("changed: {}", sets.iter().map(|c| format!("{}={}", c.name, c.value)).collect::<Vec<_>>().join("  "));
    }
    for vowel in &vowels {
        match &sweep {
            None => row(&format!("/{vowel}/"), &render(vowel, &body, f0, &sets)),
            Some((name, values)) => {
                for v in values {
                    let mut ch = sets.clone();
                    ch.push(Change { name: name.clone(), value: *v });
                    row(&format!("/{vowel}/ {name}={v}"), &render(vowel, &body, f0, &ch));
                }
            }
        }
    }
}

//! The spectrum of one phone in a planned utterance, in the bands of the real speakers' long-term spectrum
//! (`tools/tsp`'s alignments: the middle half of each token), with the voice's noise sources one flag away:
//!
//!   cargo run --release -q -p chimera --example phone_bands -- "əˈhɑ" h
//!   cargo run --release -q -p chimera --example phone_bands -- "əˈhɑ" h --set airway.noise_glottis=1.6e-6
//!   cargo run --release -q -p chimera --example phone_bands -- "əˈhɑ" h --set airway.noise_constriction=0
//!   cargo run --release -q -p chimera --example phone_bands -- "əˈhɑ" h --sweep glottis_abduction=0.1,0.2,0.33
//!
//! Plans the IPA as English speech (`plan_utterance`), renders it with `speech_source`, and prints, for the
//! middle half of the first segment spelled `<symbol>`: its power in 0-1, 1-2, 2-3, 3-4, 4-6 and 6-8 kHz re the 0-8
//! kHz total (dB) and its centroid (Hz). `--set airway.noise_scale|noise_glottis|noise_constriction|noise_teeth=<x>`
//! overrides a noise gain after the control step sets it (so it is held by re-applying it every block).
use chimera::analysis::fft::Fft;
use chimera::anatomy::human::{BODY_CHILD, BODY_FEMALE, BODY_MALE};
use chimera::phonetics::Segment;
use chimera::phonetics::ipa::tokenize_ipa;
use chimera::phonetics::planner::{PlanOptions, plan_utterance};
use chimera::voice::human_voice::{HumanVoice, speech_source};

const FS: f64 = 48000.0;
const BANDS: [(f64, f64); 6] = [(0.0, 1000.0), (1000.0, 2000.0), (2000.0, 3000.0), (3000.0, 4000.0), (4000.0, 6000.0), (6000.0, 8000.0)];
/// the TSP speakers' /h/, middle half, mean over tokens (men n=234, women n=260)
const SPEAKERS_MALE: ([f64; 6], f64) = ([-3.4, -6.4, -7.7, -10.1, -14.2, -19.4], 1456.0);
const SPEAKERS_FEMALE: ([f64; 6], f64) = ([-4.0, -6.6, -7.7, -9.0, -11.6, -18.7], 1699.0);

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (ipa, symbol) = (a.first().expect("usage: phone_bands <ipa> <symbol> [--body b] [--set k=v]"), a.get(1).expect("a symbol"));
    let (mut body, mut sets) = ("male".to_string(), Vec::<(String, f64)>::new());
    let mut i = 2;
    while i < a.len() {
        match a[i].as_str() {
            "--body" => {
                i += 1;
                body = a[i].clone();
            }
            "--set" => {
                i += 1;
                let (k, v) = a[i].split_once('=').expect("k=v");
                sets.push((k.to_string(), v.parse().expect("a number")));
            }
            o => panic!("unknown option {o}"),
        }
        i += 1;
    }
    let b = match body.as_str() {
        "female" => BODY_FEMALE,
        "child" => BODY_CHILD,
        _ => BODY_MALE,
    };
    let f0 = if body == "female" { 200.0 } else if body == "child" { 250.0 } else { 110.0 };
    let segs: Vec<Segment> = tokenize_ipa(ipa);
    let plan = plan_utterance(&segs, &PlanOptions { body: body.as_str().into(), t0: 0.05, f0: Some(f0), english_speech: true, ..Default::default() });
    let s = plan.segments.iter().find(|s| s.ipa == *symbol).unwrap_or_else(|| panic!("no segment {symbol}"));
    let mut v = HumanVoice::new(FS, b, 2);
    v.set_source(&speech_source(f0));
    v.schedule(&plan.gestures);
    v.set_gate(1.0);
    let n = ((plan.end + 0.1) * FS) as usize;
    let mut out = vec![0.0f32; n];
    for chunk in out.chunks_mut(64) {
        for (k, x) in &sets {
            match k.as_str() {
                "airway.noise_scale" => v.airway.net.noise_scale = *x,
                "airway.noise_glottis" => v.airway.noise_gain.glottis = *x,
                "airway.noise_constriction" => v.airway.noise_gain.constriction = *x,
                "airway.noise_teeth" => v.airway.noise_gain.teeth = *x,
                other => panic!("unknown parameter {other}"),
            }
        }
        v.render(chunk);
    }
    let (t0, t1) = (s.t0 + 0.25 * (s.t1 - s.t0), s.t1 - 0.25 * (s.t1 - s.t0));
    let x = &out[(t0 * FS) as usize..(t1 * FS) as usize];
    let nfft = 4096;
    let fft = Fft::new(nfft);
    let (mut re, mut im) = (vec![0.0; nfft], vec![0.0; nfft]);
    let m = x.len().min(nfft);
    for i in 0..m {
        let w = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / m as f64).cos();
        re[i] = x[i] as f64 * w;
    }
    fft.transform(&mut re, &mut im);
    let bin = FS / nfft as f64;
    let pw: Vec<f64> = (0..nfft / 2).map(|k| re[k] * re[k] + im[k] * im[k]).collect();
    let band = |lo: f64, hi: f64| pw.iter().enumerate().filter(|(k, _)| (lo..hi).contains(&(*k as f64 * bin))).map(|(_, v)| v).sum::<f64>();
    let total = band(0.0, 8000.0) + 1e-30;
    let (mut num, mut den) = (0.0, 0.0);
    for (k, v) in pw.iter().enumerate() {
        let f = k as f64 * bin;
        if (100.0..8000.0).contains(&f) {
            num += f * v;
            den += v;
        }
    }
    let (ref_bands, ref_c) = if body == "female" { SPEAKERS_FEMALE } else { SPEAKERS_MALE };
    println!("{:<34} {}", "", BANDS.iter().map(|(a, b)| format!("{:>6}", format!("{}-{}k", (*a / 1000.0) as u32, (*b / 1000.0) as u32))).collect::<Vec<_>>().join(" ") + "   centroid");
    println!("{:<34} {}   {:>7.0}", "TSP speakers' /h/", ref_bands.iter().map(|x| format!("{x:>6.1}")).collect::<Vec<_>>().join(" "), ref_c);
    let label = format!("/{symbol}/ in {ipa} {}", sets.iter().map(|(k, x)| format!("{k}={x}")).collect::<Vec<_>>().join(" "));
    println!("{:<34} {}   {:>7.0}", label.chars().take(34).collect::<String>(), BANDS.iter().map(|(lo, hi)| format!("{:>6.1}", 10.0 * (band(*lo, *hi) / total).log10())).collect::<Vec<_>>().join(" "), num / den);
}

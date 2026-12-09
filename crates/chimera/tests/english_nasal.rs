//! The velum opens early in the vowel before an English coda nasal (airsim_tts, Phase 1): for the
//! share of the vowel in `NASAL_ANTICIPATION` (0.6), at the nasal vowel's port. It used to open for its last
//! 20 ms. Beddor et al. 2013: vowels before a nasal are typically produced with some velum lowering,
//! especially extensive when the vowel and nasal are tautosyllabic.
use chimera::control::score::Gesture;
use chimera::phonetics::planner::{PlanOptions, plan_utterance};
use chimera::phonetics::{Plan, Segment};

fn seg(ipa: &str, dur: Option<f64>, stress: Option<u8>) -> Segment {
    Segment { dur, stress, ..Segment::new(ipa) }
}

fn plan(segs: &[Segment], english_speech: bool, sung: Option<bool>) -> Plan {
    plan_utterance(segs, &PlanOptions { body: "male".into(), t0: 0.05, f0: Some(110.0), english_speech, sung, ..Default::default() })
}

fn velum(p: &Plan) -> Vec<&Gesture> {
    p.gestures.iter().filter(|g| g.label_str() == "velum").collect()
}

/// /b ɛ n t/: the vowel is 0.12 s
fn bent() -> Vec<Segment> {
    vec![seg("b", Some(0.07), Some(0)), seg("ɛ", Some(0.12), Some(1)), seg("n", Some(0.07), None), seg("t", Some(0.08), None)]
}

#[test]
fn an_english_coda_nasal_opens_the_velum_for_most_of_the_vowel_before_it() {
    let p = plan(&bent(), true, None);
    let (v, n) = (&p.segments[1], &p.segments[2]);
    let g = velum(&p);
    assert_eq!(g.len(), 2, "the nasal's own gesture and the vowel's: {g:?}");
    let lead = g.iter().map(|g| g.t0).fold(f64::MAX, f64::min);
    let share = (n.t0 - lead) / (v.t1 - v.t0);
    assert!((0.55..=0.65).contains(&share), "the velum starts {:.0} % of the vowel before the nasal", 100.0 * share);
    assert!(lead >= v.t0, "and not before the vowel");
}

#[test]
fn it_is_the_old_twenty_milliseconds_where_the_nasal_is_not_a_coda_or_the_speech_not_english() {
    // a nasal before a vowel ("any"), another language, sung English: one gesture, 20 ms ahead
    let any = vec![seg("ɛ", Some(0.1), Some(1)), seg("n", Some(0.07), None), seg("i", Some(0.1), Some(0))];
    for (name, segs, english, sung) in [("an onset nasal", any, true, None), ("not English speech", bent(), false, None), ("sung English", bent(), true, Some(true))] {
        let p = plan(&segs, english, sung);
        let n = p.segments.iter().find(|s| s.ipa == "n").unwrap();
        let g = velum(&p);
        assert_eq!(g.len(), 1, "{name}: {g:?}");
        assert!((n.t0 - g[0].t0 - 0.02).abs() < 1e-9, "{name}: {:.1} ms ahead", 1000.0 * (n.t0 - g[0].t0));
    }
}

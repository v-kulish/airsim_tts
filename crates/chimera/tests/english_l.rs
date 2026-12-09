//! English /l/ is dark in every position (airsim_tts, Canadian English; `DarkL` in
//! `phonetics/planner.rs`). An /l/ is a tongue-tip contact and a tongue-dorsum retraction
//! (Sproat & Fujimura 1993), and in a coda the dorsal one comes first.
//! The formants these gestures give (onset F2 about 1050 Hz, coda about 755 Hz) are pinned in
//! `crates/chimera-cli/tests/probe.rs`; this file pins the gestures, and that nothing else got them.
use chimera::anatomy::human::ArticKey;
use chimera::control::score::Gesture;
use chimera::phonetics::planner::{PlanOptions, plan_utterance};
use chimera::phonetics::{Plan, Segment};

fn seg(ipa: &str, dur: Option<f64>, stress: u8) -> Segment {
    Segment { dur, stress: Some(stress), ..Segment::new(ipa) }
}

fn plan(segs: &[Segment], english_speech: bool, sung: Option<bool>) -> Plan {
    plan_utterance(segs, &PlanOptions { body: "male".into(), t0: 0.05, f0: Some(110.0), english_speech, sung, ..Default::default() })
}

fn labelled<'a>(p: &'a Plan, label: &str) -> Vec<&'a Gesture> {
    p.gestures.iter().filter(|g| g.label_str() == label).collect()
}

/// the tip's gesture (it has a tongue-tip target) and the dorsal one (a tongue-body target, no tip)
fn tip_and_dorsum<'a>(g: &[&'a Gesture]) -> (&'a Gesture, &'a Gesture) {
    let tip = g.iter().find(|g| g.targets.has(ArticKey::TtX) && !g.targets.has(ArticKey::TbX)).expect("a gesture for the tip, without a body target");
    let dorsum = g.iter().find(|g| g.targets.has(ArticKey::TbX) && !g.targets.has(ArticKey::TtX)).expect("a gesture for the dorsum, without a tip target");
    (tip, dorsum)
}

fn onset() -> Vec<Segment> {
    vec![seg("ə", Some(0.08), 0), seg("l", Some(0.075), 0), seg("ɑ", Some(0.2), 1)]
}

fn coda() -> Vec<Segment> {
    vec![seg("ə", Some(0.08), 0), seg("ɑ", Some(0.2), 1), seg("ɫ", Some(0.085), 0)]
}

#[test]
fn an_english_coda_l_leads_with_its_dorsum() {
    let p = plan(&coda(), true, None);
    let g = labelled(&p, "ɫ");
    assert_eq!(g.len(), 2, "the tip's gesture and the dorsum's: {g:?}");
    let (tip, dorsum) = tip_and_dorsum(&g);
    assert!(dorsum.t0 < tip.t0 - 0.02, "the dorsum starts moving {:.0} ms before the tip, not at least 20", 1000.0 * (tip.t0 - dorsum.t0));
    assert!(dorsum.targets.get(ArticKey::TbX).unwrap() < 1.5, "retracted: {:?}", dorsum.targets.get(ArticKey::TbX));
}

#[test]
fn an_english_onset_l_has_the_dorsum_with_the_tip_not_before_it() {
    let p = plan(&onset(), true, None);
    let g = labelled(&p, "l");
    assert_eq!(g.len(), 2, "the tip's gesture and the dorsum's: {g:?}");
    let (tip, dorsum) = tip_and_dorsum(&g);
    assert!(dorsum.t0 >= tip.t0, "in an onset the dorsum doesn't lead: dorsum {:.1} ms, tip {:.1} ms", dorsum.t0 * 1000.0, tip.t0 * 1000.0);
    assert!(dorsum.targets.get(ArticKey::TbX).unwrap() < 1.6, "retracted: {:?}", dorsum.targets.get(ArticKey::TbX));
}

#[test]
fn only_english_speech_gets_it() {
    // Russian and Turkish also say /ɫ/ and Finnish its /l/; singing keeps its /l/ too
    for (name, english_speech, sung) in [("speech in another language", false, None), ("sung English", true, Some(true))] {
        let p = plan(&coda(), english_speech, sung);
        let g = labelled(&p, "ɫ");
        assert_eq!(g.len(), 1, "{name}: one gesture, as the inventory has it: {g:?}");
        assert!(g[0].targets.has(ArticKey::TtX) && g[0].targets.has(ArticKey::TbX), "{name}: the inventory's velarised /ɫ/");
        let p = plan(&onset(), english_speech, sung);
        let g = labelled(&p, "l");
        assert_eq!(g.len(), 1, "{name}: an /l/ is the tip's gesture alone");
        assert!(!g[0].targets.has(ArticKey::TbX), "{name}: no body target of its own");
    }
}

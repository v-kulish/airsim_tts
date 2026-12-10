//! `chimera probe` end to end: it plans with the real planner, runs the real voice to a segment's
//! midpoint and reads the poles and zeros off the airway's own transfer function. These tests pin
//! what the probe is (deterministic, selectable, honest about a sealed tract), and the numbers of
//! the phones whose measurement later phases must not move by accident: the nasals and /ɑ/, whose
//! baseline the owner took on commit ea1e935 (`docs/probe-baseline.md`). The liquids and /u/, which
//! Phase 1 means to change, are in that document, not pinned here.

use serde_json::Value;
use std::process::Command;

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_chimera")).args(args).output().expect("run chimera")
}

fn probe(args: &[&str]) -> Value {
    let mut a = vec!["probe"];
    a.extend_from_slice(args);
    a.push("--json");
    let out = run(&a);
    assert!(out.status.success(), "chimera {a:?} failed:\n{}", String::from_utf8_lossy(&out.stderr));
    serde_json::from_slice(&out.stdout).expect("probe prints JSON")
}

/// the one probe of a one-segment selection
fn one(ipa: &str, seg: &str) -> Value {
    let v = probe(&[ipa, "--seg", seg]);
    let probes = v["probes"].as_array().unwrap();
    assert_eq!(probes.len(), 1, "{ipa} --seg {seg}");
    probes[0].clone()
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("not a number: {v}"))
}

fn formants(p: &Value) -> Vec<f64> {
    p["formants"].as_array().unwrap().iter().map(f).collect()
}

fn zeros(p: &Value) -> Vec<(f64, f64)> {
    p["zeros"].as_array().unwrap().iter().map(|z| (f(&z["freq"]), f(&z["depthDb"]))).collect()
}

fn near(got: f64, want: f64, tol: f64, what: &str) {
    assert!((got - want).abs() <= tol, "{what}: {got} Hz, wanted {want} ± {tol}");
}

#[test]
fn a_probe_is_deterministic_and_names_the_plan() {
    let a = probe(&["əˈlɑ"]);
    let b = probe(&["əˈlɑ"]);
    assert_eq!(a, b, "two runs of the same probe differ");
    let names: Vec<&str> = a["segments"].as_array().unwrap().iter().map(|s| s["ipa"].as_str().unwrap()).collect();
    assert_eq!(names, ["ə", "l", "ɑ"]);
    assert_eq!(a["probes"].as_array().unwrap().len(), 3, "no --seg probes every segment");
    // times run forward, and the geometry belongs to a control step within 1.4 ms of the midpoint
    let mut last = 0.0;
    for p in a["probes"].as_array().unwrap() {
        let (t0, t1, want, state) = (f(&p["t0"]), f(&p["t1"]), f(&p["tWanted"]), f(&p["tState"]));
        assert!(t0 >= last && t1 > t0, "{p}");
        assert!((want - (t0 + t1) / 2.0).abs() < 1e-4, "midpoint of {p}");
        assert!(state >= want && state - want < 1.4e-3, "control step {state} for {want}");
        last = t1;
    }
}

#[test]
fn a_segment_is_picked_by_index_or_by_symbol_and_the_same_one_comes_back() {
    assert_eq!(one("əˈlɑ", "1"), one("əˈlɑ", "l"));
    assert_eq!(one("əˈlɑ", "ɑ")["index"], 2);
    // the second ɑ of a string that has two
    assert_eq!(probe(&["ɑlɑ", "--seg", "ɑ", "--nth", "1"])["probes"][0]["index"], 2);
    let miss = run(&["probe", "əˈlɑ", "--seg", "ʃ"]);
    assert!(!miss.status.success());
    assert!(String::from_utf8_lossy(&miss.stderr).contains("no segment"), "{}", String::from_utf8_lossy(&miss.stderr));
    let far = run(&["probe", "əˈlɑ", "--seg", "9"]);
    assert!(!far.status.success());
    assert!(String::from_utf8_lossy(&far.stderr).contains("the plan has 3"), "{}", String::from_utf8_lossy(&far.stderr));
    assert!(!run(&["probe"]).status.success(), "no IPA, no probe");
    assert!(!run(&["probe", "ɑ", "--at", "1.5"]).status.success());
}

#[test]
fn list_prints_the_plan_without_rendering() {
    let v: Value = serde_json::from_slice(&run(&["probe", "əˈlɑ", "--list", "--json"]).stdout).unwrap();
    assert_eq!(v["segments"].as_array().unwrap().len(), 3);
    let text = String::from_utf8(run(&["probe", "əˈlɑ", "--list"]).stdout).unwrap();
    assert_eq!(text.lines().count(), 3, "{text}");
}

#[test]
fn at_walks_through_the_segment_and_the_tongue_moves_with_it() {
    let early = one_at("əˈlɑ", "l", "0.05");
    let late = one_at("əˈlɑ", "l", "0.95");
    assert!(f(&early["tWanted"]) < f(&late["tWanted"]));
    assert_ne!(early["posture"], late["posture"], "the articulators did not move across /l/");
}

fn one_at(ipa: &str, seg: &str, at: &str) -> Value {
    probe(&[ipa, "--seg", seg, "--at", at])["probes"][0].clone()
}

#[test]
fn a_steady_vowel_sits_where_its_calibration_puts_it() {
    // ɑ: calibrated to Hillenbrand's male 768 / 1333 / 2522; i: 342 / 2322 / 3000
    let a = formants(&one("ˈɑ", "0"));
    near(a[0], 726.0, 40.0, "ɑ F1");
    near(a[1], 1348.0, 60.0, "ɑ F2");
    let i = formants(&one("ˈi", "0"));
    assert!(i[0] < 450.0 && i[1] > 2050.0, "i: {i:?}");
    // a female tract is shorter: every formant is higher
    let fa = formants(&probe(&["ˈɑ", "--seg", "0", "--body", "female"])["probes"][0]);
    assert!(fa[0] > a[0] * 1.05 && fa[1] > a[1] * 1.05, "female {fa:?} vs male {a:?}");
}

#[test]
fn a_nasal_has_its_velum_open_the_sinus_zero_and_its_oral_branch_zero() {
    // The owner's baseline (ea1e935): /m/ pole 325 and zero 695, /n/ pole 357 and zero 1830.
    let m = one("əˈmɑ", "m");
    let n = one("əˈnɑ", "n");
    for (p, name) in [(&m, "m"), (&n, "n")] {
        assert!(f(&p["velumPortCm2"]) > 0.3, "{name}: the velum is shut");
        assert_eq!(p["sealed"], false, "{name}: the nose is an open path");
        assert!(f(&p["area"]["narrowestCm2"]) < 0.01, "{name}: the mouth is open");
        let z = zeros(p);
        // the maxillary sinus's Helmholtz zero, near 700 Hz, is the same in both: it is not /m/'s
        assert!(z.iter().any(|&(fz, d)| (fz - 700.0).abs() < 25.0 && d > 20.0), "{name}: no sinus zero near 700 Hz in {z:?}");
    }
    near(formants(&m)[0], 325.0, 10.0, "m pole");
    near(formants(&n)[0], 357.0, 10.0, "n pole");
    // /n/'s oral branch, tongue tip to velum, zeros near 1830; /m/'s is longer and lower
    assert!(zeros(&n).iter().any(|&(fz, d)| (fz - 1830.0).abs() < 40.0 && d > 30.0), "n: {:?}", zeros(&n));
    assert!(zeros(&m).iter().any(|&(fz, d)| (fz - 1064.0).abs() < 40.0 && d > 8.0), "m: {:?}", zeros(&m));
}

#[test]
fn a_nasalised_vowel_pulls_a_nasal_pole_under_its_first_formant() {
    // The owner's baseline: the vowel in ˈɑ̃ (velum port 0.3 cm²) reads 528 / 779 / 1282.
    let p = one("ˈɑ̃", "0");
    assert!((f(&p["velumPortCm2"]) - 0.3).abs() < 0.02, "{}", p["velumPortCm2"]);
    let fm = formants(&p);
    near(fm[0], 528.0, 12.0, "ɑ̃ P1");
    near(fm[1], 779.0, 12.0, "ɑ̃ P2");
    near(fm[2], 1282.0, 15.0, "ɑ̃ P3");
}

#[test]
fn a_stop_is_sealed_at_its_midpoint_and_a_vowel_is_not() {
    let p = one("əˈpɑ", "p");
    assert_eq!(p["sealed"], true);
    assert!(f(&p["area"]["narrowestCm2"]) < 0.01);
    assert_eq!(one("əˈlɑ", "l")["sealed"], false);
}

#[test]
fn the_area_function_has_the_tubes_the_voice_has() {
    let p = one("ˈɑ", "0");
    let a = &p["area"];
    for tube in ["pharynx", "oral", "pharynxMin", "oralMin"] {
        assert!(a[tube].as_array().unwrap().len() >= 8, "{tube}");
    }
    assert_eq!(a["pharynx"].as_array().unwrap().len(), a["pharynxMin"].as_array().unwrap().len());
    let total = f(&a["pharynxLenCm"]) + f(&a["oralLenCm"]);
    assert!(total > 14.0 && total < 20.0, "a male tract is about 17 cm: {total}");
    for k in ["jaw", "tbX", "tbY", "ttX", "ttY", "ttCurl", "root", "lipAp", "lipProt", "lipWidth", "labiodental", "velum", "larynx", "epilarynx", "ventricular", "lateral", "dorsum"] {
        assert!(p["posture"][k].is_number(), "posture lacks {k}");
    }
}

#[test]
fn the_inventory_sweep_measures_every_phone_in_both_frames() {
    let v: Value = serde_json::from_slice(&run(&["probe", "--inventory", "--json"]).stdout).unwrap();
    let phones = v["phones"].as_array().unwrap();
    assert!(phones.len() > 100, "{} phones", phones.len());
    for p in phones {
        let name = p["symbol"].as_str().unwrap();
        assert!(!p["between"].is_null(), "{name} was not in the plan in its frame");
        if p["group"] == "vowel" {
            assert!(!p["steady"].is_null(), "{name}: no steady measurement");
            assert!(formants(&p["steady"]).len() >= 3, "{name}: fewer than three poles");
        }
    }
    // symbols IPA text cannot spell are measured too (Phase 3 closes that gap)
    let symbols: Vec<&str> = phones.iter().map(|p| p["symbol"].as_str().unwrap()).collect();
    for s in ["t̪", "l̪", "u̠", "ɑ̠"] {
        assert!(symbols.contains(&s), "{s} missing from the sweep");
    }
    // the markdown form is a table per group
    let md = String::from_utf8(run(&["probe", "--inventory"]).stdout).unwrap();
    assert!(md.contains("### Vowels") && md.contains("### Consonants"), "{md}");
}

#[test]
fn set_forces_a_target_on_the_picked_segment() {
    let base = probe(&["əˈlɑ", "--seg", "l"]);
    assert_eq!(base["set"].as_array().unwrap().len(), 0, "nothing forced, nothing echoed");
    // an English /l/'s dorsum goes back to tbX 1.4 (phase 1): forced forward it is clear again
    let clear = probe(&["əˈlɑ", "--seg", "l", "--set", "tbX=2.6"]);
    assert_eq!(clear["set"][0], "tbX=2.6");
    let (b, c) = (formants(&base["probes"][0]), formants(&clear["probes"][0]));
    assert!(c[1] > b[1] + 300.0, "a tongue body forced forward raises /l/'s F2: {} → {} Hz", b[1], c[1]);
    // the same what-if twice gives the same numbers
    assert_eq!(clear, probe(&["əˈlɑ", "--seg", "l", "--set", "tbX=2.6"]));
}

#[test]
fn set_names_what_it_cannot_do() {
    for args in [vec!["əˈlɑ", "--seg", "l", "--set", "tongue=1"], vec!["əˈlɑ", "--seg", "l", "--set", "tbX"]] {
        let out = run(&[&["probe"], &args[..]].concat());
        assert!(!out.status.success(), "{args:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("--set"), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }
}

/// The velum opens early in the vowel before an English coda nasal (phase 1): by its middle the port is
/// open, where it used to open in the last fifth. Before /d/ it stays shut. (Beddor et al. 2013.)
#[test]
fn the_velum_is_open_in_the_middle_of_a_vowel_before_a_coda_nasal() {
    let port = |ipa: &str, seg: &str, at: &str| f(&probe(&[ipa, "--seg", seg, "--at", at])["probes"][0]["velumPortCm2"]);
    assert!(port("ˈbɛnt", "ɛ", "0.5") > 0.15, "/ɛ/ before /nt/ at its middle: {} cm2 (0 before)", port("ˈbɛnt", "ɛ", "0.5"));
    assert!(port("ˈbɛnt", "ɛ", "0.1") < 0.05, "and shut at its start");
    assert!(port("ˈbɛd", "ɛ", "0.5") < 0.01, "not before /d/");
}

/// English /ɹ/ has the palatal constriction and the lip rounding of the MRI studies (phase 1): its F3 is at or
/// under 1900 Hz in /əˈɹɑ/ (Espy-Wilson 1992) and the oral constriction is in Alwan et al. 1997's 0.25-0.7 cm2.
/// Before (ea1e935): F3 2059 Hz, a constriction of 1.1 cm2.
#[test]
fn an_english_r_has_a_low_f3_and_a_constriction_in_the_measured_range() {
    let p = one("əˈɹɑ", "ɹ");
    let f = formants(&p);
    assert!(f[2] <= 1900.0, "/ɹ/ F3 {} Hz, wanted 1900 or under (was 2059)", f[2]);
    assert!(f[2] - f[1] < 600.0, "F3 stays near F2 ({} and {} Hz)", f[1], f[2]);
    // the narrowest section in the palatal part of the mouth (the lips and the glottis are narrower than a vowel's)
    let om: Vec<f64> = p["area"]["oralMin"].as_array().unwrap().iter().map(self::f).collect();
    let palatal = om[6..13].iter().cloned().fold(f64::MAX, f64::min);
    assert!((0.25..=0.7).contains(&palatal), "the palatal constriction is {palatal:.2} cm2, Alwan et al. measured 0.25-0.7");
}

/// English /æ/ is the Canadian one (phase 1): the TSP speakers' F2 1441 Hz (men) in running speech, a steady target of 1455.
/// Before (ea1e935): 1706 Hz steady.
#[test]
fn an_english_ae_is_further_back_than_the_american_one() {
    let steady = formants(&one("ˈæ", "æ"));
    assert!((1400.0..=1530.0).contains(&steady[1]), "steady /æ/ F2 {} Hz, wanted about 1455 (1706 before)", steady[1]);
    assert!((620.0..=700.0).contains(&steady[0]), "steady /æ/ F1 {} Hz, wanted about 663", steady[0]);
}

/// English /u/ is the Canadian one (phase 1): fronted, to the TSP speakers' F2 (men 1555 Hz in running
/// speech; the steady target is 1468). Before (ea1e935): 1040 Hz steady.
#[test]
fn an_english_u_is_fronted() {
    let steady = formants(&one("ˈu", "u"));
    assert!((1400.0..=1560.0).contains(&steady[1]), "steady /u/ F2 {} Hz, wanted about 1468", steady[1]);
    assert!((300.0..=380.0).contains(&steady[0]), "steady /u/ F1 {} Hz, wanted about 320", steady[0]);
}

/// English /l/ is dark in every position (phase 1): the male /l/'s F2 is within 15 % of Lehiste's
/// 1050 Hz in an onset and under 900 Hz in a coda (about 755), whatever vowel it sits next to.
/// Before (ea1e935): onset 1610 Hz, coda 1399 Hz.
#[test]
fn an_english_l_is_dark_in_every_vowel_context() {
    for ipa in ["əˈlɑ", "əˈlæ", "ˈli", "ˈlu"] {
        let f2 = formants(&one(ipa, "l"))[1];
        assert!((892.0..=1208.0).contains(&f2), "onset /l/ in {ipa}: F2 {f2} Hz, wanted 1050 ± 15 %");
    }
    for ipa in ["əˈɑɫ", "ˈɪɫ", "ˈiɫ", "ˈuɫ"] {
        let f2 = formants(&one(ipa, "ɫ"))[1];
        assert!(f2 < 900.0, "coda ɫ in {ipa}: F2 {f2} Hz, wanted under 900");
    }
}

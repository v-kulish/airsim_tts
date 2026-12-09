//! An accent's vowel table overrides the shared one for the vowels it names and for nothing else
//! (airsim_tts: `en-CA` now, Swedish dialects later). Turkish, Russian, Korean and every plan that
//! names no accent keep the shared table; English speech reads `en-CA` unless the plan says otherwise.
use chimera::anatomy::human::BodyMix;
use chimera::phonetics::Segment;
use chimera::phonetics::planner::{PlanOptions, VowelTable, accent_table, plan_utterance, vowel_artic, vowel_artic_from, vowel_artic_in, vowel_table};
use chimera::phonetics::vowel_data::{ACCENTS, VOWELS, accent_vowels};

const BODIES: [(&str, BodyMix); 3] = [("male", BodyMix::MALE), ("female", BodyMix::FEMALE), ("child", BodyMix::CHILD)];

fn table(json: &str) -> VowelTable {
    serde_json::from_str(json).unwrap()
}

#[test]
fn an_accent_table_is_read_first_and_the_shared_table_answers_for_the_rest() {
    // a made-up accent: a /u/ for the male body only
    let accent = table(r#"{"male": {"u": {"artic": {"tbX": 3.3, "tbY": 6.1, "jaw": 0.3, "lipAp": 0.4, "lipProt": 0.5, "lipWidth": 0.5, "root": 0.0, "larynx": 0.0, "ttCurl": 0}}}}"#);
    let tb_x = |p: Option<chimera::anatomy::human::ArticPatch>| p.unwrap().get(chimera::anatomy::human::ArticKey::TbX);
    assert_eq!(tb_x(vowel_artic_from("u", BodyMix::MALE, Some(&accent))), Some(3.3), "the accent's /u/ for the male body");
    assert_eq!(vowel_artic_from("i", BodyMix::MALE, Some(&accent)), vowel_artic("i", BodyMix::MALE), "a vowel the accent does not name is the shared one");
    assert_eq!(vowel_artic_from("u", BodyMix::FEMALE, Some(&accent)), vowel_artic("u", BodyMix::FEMALE), "a body the accent has no entry for is the shared one");
    assert_eq!(vowel_artic_from("u", BodyMix::MALE, None), vowel_artic("u", BodyMix::MALE), "no accent: the shared table");
    assert_eq!(vowel_artic_from("ʒ", BodyMix::MALE, Some(&accent)), None, "not a vowel in either");
}

#[test]
fn no_accent_and_an_unknown_one_leave_the_shared_table_alone() {
    assert!(accent_table("xx-XX").is_none());
    let en_ca = accent_table("en-CA").expect("en-CA has a table");
    for vw in VOWELS {
        for (name, body) in BODIES {
            let shared = vowel_artic(vw.ipa, body);
            assert_eq!(vowel_artic_in(vw.ipa, body, None), shared, "/{}/ {name}, no accent", vw.ipa);
            assert_eq!(vowel_artic_in(vw.ipa, body, Some("xx-XX")), shared, "/{}/ {name}, an unknown accent", vw.ipa);
            // a vowel the en-CA table does not name is the shared one (today none is named)
            if !en_ca.get(name).is_some_and(|t| t.contains_key(vw.ipa)) {
                assert_eq!(vowel_artic_in(vw.ipa, body, Some("en-CA")), shared, "/{}/ {name}, en-CA but not in its table", vw.ipa);
            }
        }
    }
}

#[test]
fn every_accent_table_holds_the_vowels_of_its_rows_and_only_vowels_the_shared_table_has() {
    for (id, rows) in ACCENTS {
        let t = accent_table(id).unwrap_or_else(|| panic!("{id} has rows but no table"));
        let full = accent_vowels(id).unwrap();
        assert_eq!(full.len(), rows.len());
        for (name, _) in BODIES {
            let mut have: Vec<&str> = t.get(name).map(|b| b.keys().map(String::as_str).collect()).unwrap_or_default();
            have.sort();
            let mut want: Vec<&str> = rows.iter().map(|r| r.ipa).collect();
            want.sort();
            assert_eq!(have, want, "{id} {name}: the table and its rows (regenerate with `chimera calibrate vowels --accent {id}`)");
            for v in &have {
                assert!(vowel_table()[name].contains_key(*v), "{id} {name}: /{v}/ is not in the shared table, so is_vowel would not know it");
            }
        }
    }
    assert!(accent_vowels("xx-XX").is_none());
}

#[test]
fn english_u_is_fronted_and_no_other_plan_gets_it() {
    // Canadian English /u/ (the TSP speakers: F2 1555 Hz men, 1572 women, against the American 997
    // and 1105 the shared table was calibrated to). Turkish, Russian, Korean... keep the shared /u/.
    use chimera::anatomy::human::ArticKey::TbX;
    for (name, body) in [("male", BodyMix::MALE), ("female", BodyMix::FEMALE)] {
        let shared = vowel_artic("u", body).unwrap().get(TbX).unwrap();
        let ca = vowel_artic_in("u", body, Some("en-CA")).unwrap().get(TbX).unwrap();
        assert!(ca > shared + 0.2, "{name}: the tongue body of en-CA /u/ ({ca:.2}) is further forward than the shared one ({shared:.2})");
        assert_eq!(vowel_artic_in("i", body, Some("en-CA")), vowel_artic("i", body), "{name}: /i/ is not an en-CA vowel");
    }
    let segs = [seg("h", None), seg("u", Some(1))];
    let opts = |english_speech: bool| PlanOptions { body: "male".into(), t0: 0.05, f0: Some(110.0), english_speech, ..Default::default() };
    let tb_x = |p: &chimera::phonetics::Plan| p.gestures.iter().find(|g| g.label_str() == "u").and_then(|g| g.targets.get(TbX)).unwrap();
    assert!(tb_x(&plan_utterance(&segs, &opts(true))) > tb_x(&plan_utterance(&segs, &opts(false))) + 0.2, "English speech fronts /u/, other speech does not");
}

#[test]
fn a_diphthongs_off_glide_keeps_the_shared_vowel() {
    // /oʊ/ is planned as [o u]: its glide toward [u] must not take en-CA's fronted /u/ (a fronted off-glide
    // made "rose" a monophthong to the owner's ear), while a /u/ of its own does
    use chimera::anatomy::human::ArticKey::TbX;
    let tb_x = |ipa: &str, label: &str, english_speech: bool| -> f64 {
        let segs = [seg("ɹ", None), seg(ipa, Some(1)), seg("z", None)];
        let p = plan_utterance(&segs, &PlanOptions { body: "male".into(), t0: 0.05, f0: Some(110.0), english_speech, ..Default::default() });
        p.gestures.iter().find(|g| g.label_str() == label).and_then(|g| g.targets.get(TbX)).unwrap_or_else(|| panic!("no {label} gesture"))
    };
    let shared_u = vowel_artic("u", BodyMix::MALE).unwrap().get(TbX).unwrap();
    assert!((tb_x("oʊ", "u", true) - shared_u).abs() < 1e-9, "the off-glide of /oʊ/ is the shared /u/");
    assert!(tb_x("u", "u", true) > shared_u + 0.2, "a /u/ of its own is the fronted one");
}

fn seg(ipa: &str, stress: Option<u8>) -> Segment {
    Segment { stress, ..Segment::new(ipa) }
}

/// A plan as JSON: its targets mark an absent key with NaN, which is not equal to itself, so plans
/// are compared the way the golden tests compare them.
fn json(p: &chimera::phonetics::Plan) -> serde_json::Value {
    serde_json::to_value(p).unwrap()
}

#[test]
fn english_speech_reads_en_ca_unless_the_plan_names_another_accent() {
    let segs = [seg("h", None), seg("u", Some(1)), seg("l", None), seg("ɪ", Some(0)), seg("ɹ", None), seg("ɑ", Some(1))];
    let opts = |english_speech: bool, accent_id: Option<&str>| PlanOptions { body: "male".into(), t0: 0.05, f0: Some(110.0), english_speech, accent_id: accent_id.map(String::from), ..Default::default() };
    let plan = |english_speech, accent_id| json(&plan_utterance(&segs, &opts(english_speech, accent_id)));
    assert_eq!(plan(true, None), plan(true, Some("en-CA")), "English speech is en-CA by default");
    // a plan that is not English speech and names no accent never sees an accent's table, and an
    // accent with no table is the shared one
    assert_eq!(plan(false, None), plan(false, Some("xx-XX")));
}

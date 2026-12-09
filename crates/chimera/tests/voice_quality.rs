//! The voice's quality in a vowel (airsim_tts, Phase 1): the male posterior gap, the glottal noise
//! while the folds vibrate, and the vowels' level held. The owner heard the voice as "stuffed" and
//! "noisy"; the TSP speakers' stressed vowels have a 4-8 kHz band of -35 dB re their total (male)
//! where the synth's held -26 to -29, and all of that floor was the glottal noise source.
use chimera::anatomy::human::{BODY_CHILD, BODY_FEMALE, BODY_MALE, BodyMix, HumanBody};
use chimera::phonetics::planner::vowel_artic;
use chimera::voice::human_airway::GLOTTIS_NOISE;
use chimera::voice::human_voice::{HumanVoice, SourcePatch, VOICED_GLOTTAL_NOISE};

const FS: f64 = 48000.0;

fn voice(body: HumanBody) -> HumanVoice {
    let mut v = HumanVoice::new(FS, body, 2);
    v.set_source(&SourcePatch::f0(110.0));
    v
}

fn render(v: &mut HumanVoice, seconds: f64) -> Vec<f32> {
    let mut out = vec![0.0f32; (FS * seconds) as usize];
    for chunk in out.chunks_mut(128) {
        v.render(chunk);
    }
    out
}

#[test]
fn a_mans_gap_is_a_share_of_a_womans_and_a_childs_is_a_womans() {
    let (m, f, c) = (voice(BODY_MALE).glottis.params.chink, voice(BODY_FEMALE).glottis.params.chink, voice(BODY_CHILD).glottis.params.chink);
    assert!(m < 0.5 * f, "his gap is under half of hers: {m} against {f} cm2 (women's are the larger, Södersten & Lindestad 1990)");
    // hers and the child's are the law's own: (0.008 + 0.03 · breathiness) · k², breathiness 0.15
    assert!((f - 0.0125 * 0.9 * 0.9).abs() < 1e-9, "{f}");
    assert!((c - 0.0125 * 0.74 * 0.74).abs() < 1e-9, "{c}");
    // a body between the two has a gap between them
    let mid = voice(BodyMix { female: 0.5, child: 0.0 }.body()).glottis.params.chink;
    assert!(m < mid && mid < f, "{m} < {mid} < {f}");
}

#[test]
fn the_glottal_noise_is_a_share_while_the_folds_vibrate_and_whole_without_voicing() {
    let mut v = voice(BODY_MALE);
    v.set_articulation(&vowel_artic("ɑ", BodyMix::MALE).unwrap(), None);
    v.set_gate(1.0);
    render(&mut v, 0.4);
    let voiced = v.airway.noise_gain.glottis / GLOTTIS_NOISE;
    assert!((voiced - VOICED_GLOTTAL_NOISE).abs() < 0.05, "a vowel keeps {voiced:.3} of the glottal noise, wanted {VOICED_GLOTTAL_NOISE}");
    // a whisper has no voicing: /h/ and aspiration keep all of it
    v.set_source(&SourcePatch { voiced: Some(false), ..Default::default() });
    render(&mut v, 0.4);
    let whisper = v.airway.noise_gain.glottis / GLOTTIS_NOISE;
    assert!(whisper > 0.95, "a whisper keeps {whisper:.3} of the glottal noise");
}

#[test]
fn a_male_vowels_level_is_what_it_was() {
    // /ɑ/ at f0 110 Hz, the loudest 0.25 s: -18.8 dBFS on ea1e935. The smaller gap lifts a vowel by
    // 1-2 dB and the area is scaled to hold it; a consonant's level is read against the vowels'.
    let mut v = voice(BODY_MALE);
    v.set_articulation(&vowel_artic("ɑ", BodyMix::MALE).unwrap(), None);
    v.set_gate(1.0);
    let x = render(&mut v, 1.0);
    let w = &x[x.len() - (0.25 * FS) as usize..];
    let db = 20.0 * ((w.iter().map(|s| (*s as f64).powi(2)).sum::<f64>() / w.len() as f64).sqrt()).log10();
    assert!((-20.3..=-17.3).contains(&db), "/ɑ/ reads {db:.1} dBFS, was -18.8 on ea1e935");
}

#[test]
fn speech_asks_for_an_abrupter_closure_and_holds_the_vowels_level_with_it() {
    use chimera::voice::human_voice::{BRIGHTNESS_LEVEL, DEFAULT_SOURCE, SPEECH_BRIGHTNESS, speech_source};
    let p = speech_source(110.0);
    assert_eq!((p.f0, p.brightness), (Some(110.0), Some(SPEECH_BRIGHTNESS)));
    assert!(SPEECH_BRIGHTNESS > DEFAULT_SOURCE.brightness);
    // the default source is what it was: its pulse is the area times the gap's hold, with no brightness factor
    let mut v = HumanVoice::new(FS, BODY_FEMALE, 2);
    v.set_source(&SourcePatch::f0(200.0));
    let default_area = v.glottis.params.amplitude;
    v.set_source(&speech_source(200.0));
    let speech_area = v.glottis.params.amplitude;
    let want = 1.0 - BRIGHTNESS_LEVEL * (SPEECH_BRIGHTNESS - DEFAULT_SOURCE.brightness);
    assert!((speech_area / default_area - want).abs() < 1e-9, "the speech pulse is {:.3} of the default's, wanted {want:.3}", speech_area / default_area);
    // and the closure is sharper
    let mut d = HumanVoice::new(FS, BODY_FEMALE, 2);
    d.set_source(&SourcePatch::f0(200.0));
    assert!(v.glottis.params.closure_sharpness > d.glottis.params.closure_sharpness + 0.1);
}

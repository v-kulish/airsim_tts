# Known issues, open assumptions and the owner's notes

The backlog for the trained model and for later tuning, written at the close of Phase 1 (2026-12-10). The English target is Canadian English, the accent of the TSP
reference speakers. The original is CHIMERA at `ea1e935` (`upstream-main`). Numbers are from the TSP judge's training speakers unless they say held-out; builds are named by commit.
`docs/hill-climb/log.md` has the experiments, with their evidence and the waiver table.

## 1. The owner's notes from the listening sets

The whole-voice A/B tool (`tools/listen/whole_voice.py`) writes `results.csv` and `answers/key.json` under `out/listen/whole-voice/<set>/` (never committed: the repo is public).
**Keep every CSV: they are the owner's pairwise preferences, training data for Phase 6.**

| Set | A and B were | The owner |
| --- | --- | --- |
| first four pairs, `out/listen/phase1/exp1-dark-l/` | `ea1e935` against the dark /l/ (`75703ea`), two sentences, male and female | "I can hear where the dark l is, and it is better than l"; as for the accent, "far away from clean speech or distinct accent still" |
| set 1, `2026-12-09-efd430f` | `ea1e935` against the dark /l/ (ten sentences, male) | 3 of 10 answered, the current preferred overall in all 3; the rest "not enough for a preference" |
| set 2, `2026-12-09-vq-proto1` | `ea1e935` against a **prototype never committed** (male gap 0.0015 cm², glottal noise halved everywhere, vowel amplitude 0.13 for every body) | **the prototype preferred overall in 10 of 10**; "more Canadian" not answered. Beforehand: the voice "as if the mouth was stuffed", some sentences "noisier" |
| set 3, `2026-12-09-vq1e` | `ea1e935` against `a7d2560` (the clean version of the prototype) | not heard |
| set 4, `2026-12-09-rho` | `ea1e935` against `6b53dd7` (dark /l/, voice quality, /u/, nasalisation, /ɹ/) | overall: current 4, original 3, none 2, one left open; the notes below |
| set 5, `2026-12-10-bright` | `ea1e935` against `7a46f53` (adds the speech brightness preset) | not heard |

**Set 4's notes**, with the build each refers to (decoded from the key):

| Pair | Sentence | Note | About |
| --- | --- | --- | --- |
| 01 | A large size in stockings is hard to sell. | "sell - l is too dark and too intense" | current |
| 02 | Help the woman get back to her feet. | "l too dark" | current |
| 03 | The thin road hears a loud milk. | "l too hard" | current |
| 04 | The girl at the booth sold fifty bonds. | "fifty sounds like spitting" | not attributable from the key (the owner preferred the original) |
| 05 | One short badge teaches the fast cushion. | "badge almost has no dg sound" | not attributable (no preference) |
| 06 | Some shy chairs jump over the cold page. | "cold sounds like corldr" | current |
| 07 | The birch canoe slid on the smooth planks. | "Almost can't hear the l in B" | the original |
| 08 | The boy was there when the sun rose. | "A has no diphthong in rose" | current. **A bug, fixed** (`bfe4522`): /oʊ/'s off-glide took the fronted /u/ |
| 09 | Rice is often served in round bowls. | "A sounds like bowrlrs" | current |

My guesses, untested (the owner asked not to chase them now): **"corldr", "bowrlrs"**: the coda dark /l/'s dorsal gesture starts 35 ms before the tip's (an assumption, §4), and
its F2 is low, so the vowel before it takes a vowel-like quality; a shorter lead is the first thing to try. **"fifty sounds like spitting"**: the voice-quality changes moved the vowels'
level and the glottal noise against the voiceless consonants' aspiration (a stop's burst and an /f/'s noise were set against the old vowels), or a hissy /f/ (see /h/ below). **"badge has no dg"**: the affricate's
frication, which is a fricative's noise and shares the tract's undamped high modes (§3). **"l too dark / too hard / too intense"**: the owner chose the middle of three strengths
(onset F2 1135 Hz, coda 823 Hz) and also said the right strength **depends on coarticulation and context**: the dorsal target is the same next to every vowel.

**Free remarks, 2026-12-09 and 10:**
- **/h/ is "weird and too harsh", "closer to Russian kh (x)".** Measured: the synth's /h/ is a hiss loudest at 6-8 kHz (centroid 4.2 kHz; the speakers' /h/ is the vowel's formants, centroid 1.5 kHz). See §3.
- Vowels are "mostly too short"; very limited coarticulation.
- The voice production is constant, unlike real speech during articulation, which makes some vowels "robotic"; the frequency is "too perfect" and there is no real pitch yet.
- "I only care about speech, don't care about singing."

## 2. TSP diagnostics still far from the speakers

At `8607e02` (the end of Phase 1), cost = distance in the speakers' spreads; a real speaker scores 0.277 (training) against the synth's 0.511 (original 0.520).
`vowel band` and `H1-H2` are re the 0-8 kHz total, men / women.

- **Spectrum (diagnostic):** `spectrum b` 4.96 / 3.77, `spectrum k` 3.33 / 3.91, `spectrum h` 3.50 / 2.98, `spectrum g` 2.17 / 1.63, `spectrum t` 2.15, `spectrum p` 1.85 / 2.53, `spectrum ð` 1.73 / 2.80, `spectrum s` 1.40. The consonants' spectra are the biggest unexplained cost.
- **Voicing:** `voiced w` 2.49 (men), `voiced z` 2.35 / 2.87, `voiced h` 2.01 (women; the synth 0.00 against the speakers' 0.31: an intervocalic /h/ is partly voiced).
- **Vowels:** `F2 ɑ` 3.01 / 3.31 (a fitted fix exists, §5), `F1 ɔ` 2.86 / 2.89, `F2 ɔ` 2.24 (women), `F1 i` 1.76 (women). **Voice quality:** `H1-H2` −0.1 dB against the speakers' −4.0 (men); the vowel bands after the speech preset: 1-2 kHz −15.3 against −10.7, 2-4 kHz −23.4 against −18.6 (men); `level m` 0.66 / 1.41 and `level n` 0.90 / 0.60 (the nasals' murmur against the vowels).
- **Scored, women:** `level tʃ` 4.33 and `level ʃ` 4.23 (the synth −16.8 and −15.6 dB against the speakers' −8.8 and −7.0: 8-9 dB too quiet, the largest scored costs), `centroid z` 1.98 and `centroid ʃ` 1.85, `duration v` 2.01, `duration z` 1.71, `duration ŋ` 1.67. **Men:** `duration j` 1.67, `burst p` 1.54.
- **Prosody (diagnostic):** the `intonation` group 0.82 / 1.28: no real pitch model (Phase 5).

## 3. Physics that is wrong or missing (engine items, not tuning)

- **No frequency-dependent loss in the tract.** The probe's poles above 5 kHz have bandwidths of 12-22 Hz where a real tract's are a few hundred, so the glottal noise rings in them: the /h/ "x", the 4-8 kHz noise of every vowel, and the colour of every fricative's top octave
  (`phone_bands`, `voice_bands`). Phase 4, row 1.
- **No pharyngeal constriction for /ɹ/:** `root` barely moves a 2.9 cm² pharynx (Alwan et al. 1997: 0.25-2 cm²). No sublingual space (F3 is 1896 Hz without it; Espy-Wilson et al. 2000 give 1884-2168 Hz for the supralingual shape alone). Phase 4, row 7.
- **No lateral zero** for /l/ (a single-tube minimum area, not side branches), and /ʎ/ seals the tract. Phase 4, row 6.
- **The speech preset is not in the Speak screen.** `speech_source` (closure abruptness 0.5, the vowels' level held) is used by the CLI, the probe and both judges; the engine's source in the browser is set by the sliders. Phase 2: source keys as gestures.
- **The dark /l/ has one target for every vowel context** (onset tbX 1.55, coda 1.18; the coda's dorsal gesture leads the tip by 35 ms).
- **Nasal murmur's level is not tied to the vowels'** when the vowels' source changes (`level m`, `level n`).
- **Sung English also takes the new /ɹ/**: the inventory entry changed, not an English-speech override. The owner does not care about singing.
- **Aligned durations move with the spectrum.** The TSP judge's scored `duration X` terms come from aligner boundaries on our audio; the planned durations did not change in any experiment.

## 4. Assumptions in code (marked, with their basis)

| Name | Value | Where | Basis |
| --- | --- | --- | --- |
| `NASAL_ANTICIPATION` | 0.6 of the vowel | `planner.rs` | between Beddor et al. 2013's two conditions (40 % and 80 % of the vowel nasalized; a perception study, two points); no velum measure of the speakers |
| coda dorsal lead | 35 ms | `DARK_L_CODA.lead` | Sproat & Fujimura 1993 give the order (dorsal first in a coda), not a duration; about the time a tongue body takes to get there |
| `DARK_L_ONSET`, `DARK_L_CODA` | tbX 1.55 / 1.18, tbY 6.0 / 6.2 | `planner.rs` | calibrated to F2 1135 and 823 Hz; the owner chose the middle of three strengths (the literature's 1050 / 755 Hz is darker); `root` is no lever (10-20 Hz) |
| `DARK_L_RELEASE` | 34 ms | `planner.rs` | the release latency `oral_gestures_into` measured for body-only consonants |
| child /u/, /æ/ | the men's, scaled by 1.33 | `EN_CA`, `vowelTargets.en-CA.generated.json` | nothing measured a child: a fronted /u/ at 1951 Hz is probably too high (Hillenbrand's child /u/ is at 1345) |
| `HumanBody::gap` | male 0.3 of the law | `anatomy/human.rs` | the literature ratio is 0.14 (Södersten & Lindestad 1990; Patel et al. 2026 via the log); 0.14 broke the nasals' levels |
| `VOICED_GLOTTAL_NOISE`, `NOISE_FULL_ABDUCTION` | 0.5, 0.09 cm² | `human_voice.rs` | half takes the vowels' 4-8 kHz floor to about -31 dB; the opening is a voiced fricative's |
| `GAP_LEVEL`, `BRIGHTNESS_LEVEL` | 0.2, 0.62 | `human_voice.rs` | the vowels' level held on the TSP renders (-0.02 dB men for the gap; +0.00 men, -0.19 women for the brightness) |
| `SPEECH_BRIGHTNESS` | 0.5 | `human_voice.rs` | `voice_bands`: +2.8 dB at 1-2 kHz and +5.4 at 2-4 kHz on /ɑ/; not tuned beyond it |
| /ɹ/ | TtY 9.6, LipProt 1.0 | `inventory.rs` | the constriction (0.47 cm² over 1.6 cm, about 4 cm from the lips) is inside Alwan et al.'s ranges; where in the range, and the lips' 1.0, are choices; F1 439 Hz is inside Espy-Wilson et al.'s 250-550 |
| en-CA vowel targets | steady = TSP running value + the probe's steady-minus-in-context difference | `EN_CA` | feedback 1, Q1; /u/ and /æ/ only; the `back` priors (0.6, 0.35) are choices |

## 5. Ready-made improvements not applied

- **/ɑ/** was fitted and judged and **not committed**, because brief v2 dropped the vowel items. Add to `EN_CA`: `AccentVowel { ipa: "ɑ", male: [646.0, 1085.0], female: [798.0, 1255.0], height: None, back: Some(0.95) }` (running 639 / 1104 and 789 / 1275, steady - in context +7 / -19 and +9 / -20), then
  `chimera calibrate vowels all --accent en-CA --missing`. It read: male `F2 ɑ` 1364 → 1141 Hz and female 1601 → 1345 (cost 3.01 → 0.00 and 3.31 → 0.01, held-out the same), TSP training 0.511 → 0.507, held-out 0.496 → 0.509, Whisper training 27.48 %, no scored term broken. /ɔ/ (running 485 / 895 and 552 / 938; steady - in context 0 / -46 and -1 / -58) was not tried. The TSP categories are the aligner's dictionary's (AA and AO), not acoustic: /ɑ/ and /ɔ/ are two vowels in this data (men's F1 639 and 485 Hz).
- **The prototype's 10-of-10 preference** (set 2) is the strongest evidence in the repository that the glottal noise and the male gap were audible problems.
- **`tools/analysis/stressed_vowel_level.py`** measures how far a change moved the stressed vowels' level on two TSP render folders (to 0.05 dB). Every source change needs it, because the judge reads a consonant against the vowels.

## 6. Waivers (from the log, at the close)

| Experiment | Term | Status |
| --- | --- | --- |
| 2, male gap and glottal noise | male `level v` 0.85 → 1.52, 1.23 after the speech preset | **open**: lead 38 of the log (the lips' timing, blocked by `an_f_does_not_click`) |
| 2 | male `duration b` | aligned only: waived |
| 3, /u/ | male `duration j`, `duration θ` | aligned only: waived |
| 4, nasalisation | female `duration ŋ` | aligned only: waived |
| 7, speech brightness | female `duration tʃ`, `duration v` | aligned only: waived |
| 8, /æ/ | male `duration ŋ`, `duration tʃ` near a break | aligned only: waived |

The English regression guard at the close (cumulative, against the original): TSP training 0.511 and held-out 0.496 (0.520 / 0.510), Whisper training 25.50 % (26.82 %). See the Phase 1 report.

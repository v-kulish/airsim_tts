# airsim_tts

An articulatory speech synthesizer whose articulation, timing and pitch are explicit, measurable
controls, for English and Swedish, including Swedish dialects. Every sound comes from a simulated
airway (lungs, vocal folds, a branched vocal tract, lips, nose), not from samples. The goal is an
instrument that a learned controller can steer later: every control the planner uses can be
exported, edited, imported and rendered deterministically. Training that controller is a separate
project; this one builds the instrument and its control interface.

The engine is Rust. It is compiled to WebAssembly for the browser, and the same code runs natively
for tests and the `chimera` command line.

## Credit

airsim_tts is a standalone fork of [CHIMERA](https://github.com/jamesondh/chimera-vocal-synth), the
physical-modeling voice synthesizer by Jameson Hodge (MIT). The airway physics, the Rust engine, the
web app and the plugin are his work, and this fork keeps his history and his [license](LICENSE). The
branch `upstream-main` is CHIMERA exactly as it was forked, at commit `ea1e935`. Nothing here is
proposed back upstream.

## Where it stands

| Phase | Content | State |
| --- | --- | --- |
| 0 | Setup, `chimera probe`, baseline judges | done |
| 1 | English /l/, /ɹ/, /u/ and nasalisation timing | started |
| 2 | Engine controls: lateral channels, lips, noise sources, voicing, nose | planned |
| 3 | Coarse IPA and diacritics: the symbols of a Swedish dialect table | planned |
| 4 | A Swedish front end, and dialects as data profiles in one sandbox | planned |
| 5 | Durations, f0 and accent layers as data | planned |
| 6 | One control score, Python bindings and hooks for a learned controller | planned |

The Swedish work, the new controls and the control score do not exist yet. What exists today is
CHIMERA's engine and front ends, plus `chimera probe` and its baseline
([docs/probe-baseline.md](docs/probe-baseline.md)).

## Vision & scope

1. **One instrument**: a physically modeled voice. No samples and no neural audio inside the voice.
2. **Controls as data**: articulator targets, segment and gesture timing, and f0 are parameters that
   a person, a language or dialect profile, or a controller can set, and that a score can carry.
3. **English and Swedish**, with Swedish dialects as profiles over one Swedish front end.
   Each language is a front end ([docs/language-front-ends.md](docs/language-front-ends.md)); a
   native speaker checks it, and it leaves English unchanged.
4. **Measured, not tuned**: every acoustic change names its physical cause, the value the
   literature gives and its source, and is measured before and after against real speech.
5. **An interface for a learned controller**: a control score in three layers (symbolic, gestures,
   dense), Python bindings, and telemetry taken from the simulation. Training is out of scope.
6. **Deterministic and real-time-safe**; MIT; nothing copyrighted in git. Everything committed here
   is public.

Out of scope here: training the controller, redesigning the UI, the plugin, the creature voices and
other languages. They stay in the tree, inherited from CHIMERA, and must keep working; nothing built
here should block them later.

## Target accents

- **English is Canadian English**, the accent of the TSP reference speakers (McGill University; the
  database describes them as mostly Canadian English speakers,
  [docs/speech-comparison.md](docs/speech-comparison.md)). CHIMERA's English vowels were calibrated
  to Hillenbrand et al. (1995, Michigan). They move toward the TSP speakers one vowel at a time, and
  the header of [`vowel_data.rs`](crates/chimera/src/phonetics/vowel_data.rs) says which have moved.
- **Swedish** starts with Standard (Central) Swedish, then dialects. The project owner, a native
  speaker, checks every Swedish change by ear. Dialect transcriptions come from landsmål through a
  converter that lives outside this repository. The landsmål table and its glyphs, and any dialect
  recordings, are not in git.

## How the work is judged

| Tool | What it says |
| --- | --- |
| `chimera probe` | A phone's formants and antiresonances, read from the engine's own airway at a planned segment's midpoint, not estimated from audio |
| `chimera compare tsp` | Phone-by-phone distance from 23 real speakers ([docs/speech-comparison.md](docs/speech-comparison.md)) |
| Whisper word error rate | Whether the synth's sentences are understood (`tools/asr/`) |
| `chimera compare csd` | A guard: the singing voice against a real singer ([docs/csd-comparison.md](docs/csd-comparison.md)) |
| `cargo run --release -p chimera --example bench` | Speed |

Baseline on `ea1e935` (macOS arm64): TSP score 0.520 on the training speakers' sentences (a real
speaker scores 0.277 the same way), Whisper `small.en` 26.82 % word error rate, singer score 0.442,
male voice at 2x oversampling 21.8 to 22.5 % of one core.

The rules: judges are never edited; a change that moves the sound fails the golden tests by design
and is re-blessed with a stated reason; a new control defaults to today's output; Swedish work does
not change English output. [AGENTS.md](AGENTS.md) has the full list and
[docs/hill-climb/](docs/hill-climb/README.md) the experiment log format.

## Run it

Needs Rust with the `wasm32-unknown-unknown` target, and Bun.

```sh
bun install
bun run dev        # builds the wasm, then Vite on 127.0.0.1:5317
bun run test       # wasm build, cargo test --workspace, bun test tests
bun run typecheck
```

The AudioWorklet needs a secure context, so open the app on localhost or over HTTPS.

The command line renders and measures:

```sh
cargo build --release -p chimera-cli
target/release/chimera render text out/hello "How are you today?" male     # out/hello.wav
target/release/chimera render speech out/ipa "əˈlɑ" male                   # IPA in
target/release/chimera probe "əˈlɑ" --seg l --full                         # one phone, measured
target/release/chimera probe --inventory                                   # every vowel and consonant
```

The judges need data, fetched by script and never committed: `tools/tsp/fetch.sh` and
`tools/tsp/setup.sh` (the speakers and their aligner), `tools/asr/setup.sh` (Whisper) and
`tools/fetch-csd.sh` (the singer). These scripts currently assume Linux x86-64 and GNU coreutils.

## Inherited from CHIMERA

The browser app (Play, Speak, Sing, Beatbox, Bestiary, Duet), the CLAP, VST3 and AU plugin, the
English, Turkish, Finnish, Korean, Japanese and Russian front ends, the 3D head and its body rig, and
the creature voices are all in the tree. The plugin's release installer and website are CHIMERA's,
not this fork's; build the plugin from source if you need it ([docs/plugin.md](docs/plugin.md)).

## Docs

- [docs/probe-baseline.md](docs/probe-baseline.md): what `chimera probe` measures, how to read it,
  and every phone as the engine measures it before any change.
- [docs/architecture.md](docs/architecture.md): the acoustic model (FDTD airway, sources, anatomy,
  gestures), and its [references and credits](docs/architecture.md#references-and-credits).
- [docs/rust-engine.md](docs/rust-engine.md): the engine's real-time and determinism contract.
- [docs/language-front-ends.md](docs/language-front-ends.md): how a language plugs in.
- [docs/speech-comparison.md](docs/speech-comparison.md) and
  [docs/csd-comparison.md](docs/csd-comparison.md): the real-speaker and singer judges.
- [docs/hill-climb/](docs/hill-climb/): the rules and log for tuning the voice one measured step at a
  time.
- [docs/finnish.md](docs/finnish.md), [docs/turkish.md](docs/turkish.md),
  [docs/russian.md](docs/russian.md): the calibrated front ends Swedish will follow.
- [docs/ui-redesign.md](docs/ui-redesign.md), [docs/rig.md](docs/rig.md),
  [docs/plugin.md](docs/plugin.md): the UI, the body rig and the plugin, as inherited.

Working on the code: see [AGENTS.md](AGENTS.md). [CONTRIBUTING.md](CONTRIBUTING.md) is CHIMERA's.

## License

[MIT](LICENSE), which keeps Jameson Hodge's copyright notice. Bundled third-party files keep their
own licenses: the CMU Pronouncing Dictionary
([public/data/CMUDICT-LICENSE.txt](public/data/CMUDICT-LICENSE.txt)), the fonts
([public/fonts/](public/fonts/)) and the body rig's mesh (CC0, MakeHuman and MPFB2:
[docs/rig.md](docs/rig.md#provenance)). The TSP speech database is used under its own licence
([tools/tsp/README.md](tools/tsp/README.md)); its audio is fetched, not committed.

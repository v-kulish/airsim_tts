# The whole-voice check

A per-experiment listening pair tests one sound. It cannot show whether the voice as a whole got
better or worse than the original, and a series of small kept changes can add up to a voice that
is worse. The whole-voice check puts the current build next to the original, on the same ten
sentences, and asks the owner two questions.

- **The set.** Ten fixed sentences from [`tools/asr/sentences.tsv`](../tools/asr/sentences.tsv):
  five of Whisper's training sentences and five held-out ones (three Harvard and two unpredictable
  sentences in each half, evenly spaced; see `PICK` in the script). Male body, the app's defaults
  (`chimera render text`).
- **Fairness.** Each pair is loudness-matched (both scaled down to the quieter one's RMS, so
  nothing is boosted into clipping), and which build is A is random per pair. The order of the
  pairs is shuffled too, so training and held-out sentences cannot be told apart by position.
- **The questions**, per pair: *which sounds better overall*, and *which sounds more like a native
  Canadian English speaker*: A, B or no preference, with an optional note.
- **The stop rule.** If the owner prefers the original in more than 3 of the 10 pairs on either
  question, stop and report before the next experiment.
- **When.** After experiment 1 of Phase 1 against `ea1e935`, then after every second kept
  experiment, and at the end of each phase. A progress report gives the tally next to Whisper's
  training and held-out word error rates.

```sh
# the original is a worktree of ea1e935 with its own target/ (never share one between checkouts)
git worktree add ../ref-ea1e935 ea1e935 && (cd ../ref-ea1e935 && cargo build --release -p chimera-cli)
cargo build --release -p chimera-cli
tools/listen/whole_voice.py make --original ../ref-ea1e935/target/release/chimera --current target/release/chimera
tools/listen/whole_voice.py serve out/listen/whole-voice/<date>-<head>   # then open http://127.0.0.1:8765
tools/listen/whole_voice.py tally out/listen/whole-voice/<date>-<head>
```

The answers are saved as they are given, to `results.csv` next to the pairs; the key that says
which build was A is in `answers/` and the page cannot reach it. **The audio is generated and
never committed**: the repository is public, so everything this writes stays under `out/`.

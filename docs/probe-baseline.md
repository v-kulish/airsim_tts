# Probe baseline

What the engine's phones measure as, taken with `chimera probe` on commit `ea1e935`, before any
change of the sound. Later phases are judged against these numbers: a change that moves a phone
says so, with the probe's before and after, in its commit.

**Which English.** This fork's English target is Canadian English, the accent of the TSP reference
speakers (`docs/speech-comparison.md`). The probe numbers below are what the engine does today; the
vowel references they were calibrated to are still Hillenbrand et al. (1995, American English,
Michigan), so a vowel that differs from a Canadian target is a Phase 1 item, not a measurement error.

## The probe

```sh
cargo build --release -p chimera-cli
target/release/chimera probe "əˈlɑ"                      # every segment, one line each
target/release/chimera probe "əˈlɑ" --seg l --full       # one segment: posture, gestures, area function, poles, zeros
target/release/chimera probe "əˈlɑ" --seg l --json       # the same as JSON
target/release/chimera probe --inventory [--body female] # the tables at the end of this page
```

It plans the IPA with the real planner (`plan_utterance`, as `render speech` does), runs the real
`HumanVoice` through the plan up to the midpoint of the chosen segment (`--at` moves it), and there
reads:

- **the posture**: the 17 articulators, and the targets the gestures were pulling them to;
- **the gestures active** at that moment, with their strength and activation;
- **the area function**: the pharynx and oral tubes' section areas, and their narrowest sub-section;
- **the transfer function** from `airway::frequency::transfer_function`: a unit flow injected at the
  first pharynx node, the glottis port cut, the total flow radiated from the lips and nostrils, as the
  UI's transfer view takes it. 40 Hz to 8 kHz in 4 Hz steps.

The voice is the one that renders audio, so the geometry includes the contact correction and the
slew limits. It belongs to the control step (1.33 ms) that contains the midpoint: the probe prints
that step's time. The numbers come from the airway's lumped elements, not from LPC on a render.

**Poles** are the peaks of |H| above 150 Hz (formants; parabolic refinement, as the UI's readout).
**Valleys** are the minima of |H| at least 3 dB deep. A valley is an antiresonance when a side branch
makes it (the nasal tract, a closed oral branch, a sinus), but also the plain trough between two
formants: a vowel's valleys (`ɑ`: 1042, 1995, 3185 Hz) are the latter. The probe prints each valley's
depth and half-depth width; they do not separate the two reliably (a sinus zero 40 dB deep is 460 Hz
wide at half depth, a trough 18 dB deep 520 Hz). To attribute a valley, probe the same posture with
the branch closed and see which valley goes (Phase 2's controls make that a one-line experiment).
**Sealed** means no open acoustic path joins the glottis to the lips or nostrils (a stop's closure):
only the walls radiate, and the poles listed are not formants.

## The owner's baseline, reproduced

The owner measured these on `ea1e935` with a prototype of the probe (male body, `/əˈCɑ/`, chain-matrix
model, not LPC). The probe reproduces them to within 1–3 Hz. The prototype's file was not supplied, so
this is a rewrite against the code; the agreement is the check.

| Phone | Owner (Hz) | `chimera probe` (Hz) | Frame |
| --- | --- | --- | --- |
| /l/ onset | 390 / 1615 / 2542 | 391 / 1610 / 2554 | `əˈlɑ` |
| ɫ coda | 453 / 1399 / 2554 | 453 / 1399 / 2553 | `əˈɑɫ` |
| /ɹ/ onset | 488 / 1492 / 2058 | 488 / 1495 / 2059 | `əˈɹɑ` |
| /u/ | 391 / 1040 / 2233 | 391 / 1040 / 2233 | `ˈu` (steady). In `əˈuɑ` it is 423 / 1127 / 2235 |
| /m/ | pole 325, zero 695 | pole 324, zero 695 | `əˈmɑ` |
| /n/ | pole 357, zero 1830 | pole 357, zero 1831 | `əˈnɑ` |
| nasalised /ɑ/ | 528 / 779 / 1282, port 0.3 cm² | 528 / 779 / 1282, port 0.30 cm² | `ˈɑ̃` |

## What the probe shows that the table did not

1. **/u/ depends on its frame.** 391 / 1040 / 2233 is /u/ held long enough to reach its target. Between
   a schwa and /ɑ/ it is 118 ms long and gets only to 423 / 1127. The inventory below gives vowels in
   both frames. Phase 1's /u/ target (F2 about 1560 Hz for the TSP speakers) must say which it means.
2. **The 695 Hz zero is shared with /n/.** /n/ has one at 705 Hz, and /m/ and /n/ differ by 770 Hz in their oral
   branch zeros (/m/ 1064, /n/ 1831, both from the closed oral branch, tongue tip or lips to velum). The
   zero common to both is consistent with the maxillary sinus, the cavity `HumanAirway::new` hangs on the
   nasal tube: a Helmholtz resonator of 14 cm³ through a 0.12 cm² neck is 715 Hz by the textbook formula.
   Phase 2's nasal-tract work should confirm this by closing the sinus's port, and then the owner's
   "oral side-branch zeros present" for /m/ should read 1064 Hz.
3. **/l/ and ɫ have no lateral zero.** /l/'s valleys (1006, 2010, 3494 Hz) are /ɑ/'s troughs (1042, 1995,
   3185 Hz). The lateral channel is one rule in the area function (`anatomy/human.rs`, "lateral channel":
   the area is held at 0.35 cm² within 1.4 cm of the tongue tip), a constriction in a single tube, so no
   side branch exists to make a zero. This is the baseline Phase 2's lateral channels start from.
4. **/ʎ/ seals the tract.** Its lateral rule keeps the passage open near the tongue *tip*, but /ʎ/
   closes with the tongue *body* at the palate, so nothing is open: the probe reads it as a stop. /ɬ ɮ/ use
   the same rule at a lateral target of 0.35 on an alveolar fricative, so they too have one constriction and
   no side branch. All three are in Phase 2's lateral row.
5. **A retroflex stop seals only about halfway through.** /ʈ/ and /ɖ/ have the same targets, and the tract
   is open (0.03 to 0.04 cm²) at 20 % of the closure and sealed at 80 %. The middle of /ɖ/ (61 ms) falls
   just before the seal and reads a leak; /ʈ/'s (70 ms) just after. The curled tip is slow to arrive. Phase 2's
   "closure seals in every vowel context" check should measure the time to seal, not only the midpoint.
6. **Symbols IPA text cannot spell are measured anyway.** `t̪`, `l̪` and the Mandarin and Finnish vowels
   `u̠ ʊ̠ æ̞ u̝ ɑ̠` are in the inventory, but the tokenizer drops the mark that spells them (Phase 3). The
   sweep puts them into the plan directly.
7. **Vowels barely reach their targets in running speech.** /i/'s F2 is 2200 Hz held and 1979 Hz in `əˈiɑ`.
   A controller driving the articulators sees the second.

## Speed

`cargo run --release -p chimera --example bench`, three runs back to back on an Apple silicon laptop
(macOS 14, with other applications running, load average 40):

| | share of one core | per 128-sample block |
| --- | --- | --- |
| male, 2x oversampling (the app's default) | 21.8 to 22.5 % (4.5x real time) | 0.58 to 0.60 ms |
| male, 1x | 9.5 to 9.6 % | 0.25 ms |

The runs are in `out/baseline/bench-raw.txt` (git-ignored). The owner's 4x on a 2.4 s sentence agrees.

## Inventory

Generated by `target/release/chimera probe --inventory`. Female and child: `--body female`,
`--body child` (with the speakers' f0, 200 and 250 Hz). A consonant is measured in `/əˈCɑ/`, as the
owner did. A vowel is measured steady (`ˈV`) and in `/əˈVɑ/`. Stops and affricates are measured at
the middle of their closure, so most read as sealed (see 5 above for the exception).

male body, f0 110 Hz, measured at 50 % of the segment.

### Vowels

| Phone | Example | Steady `ˈV`: F1 / F2 / F3 / F4 (Hz) | In `əˈVɑ`: F1 / F2 / F3 (Hz) | Narrowest, steady (cm²) | ms, steady |
| --- | --- | --- | --- | --- | --- |
| i | “heed” | 353 / 2200 / 2794 / 3880 | 435 / 1979 / 2433 | 0.59 | 195 |
| ɪ | “hid” | 430 / 2010 / 2565 / 3712 | 484 / 1807 / 2398 | 0.95 | 173 |
| e | “hayed” | 469 / 1977 / 2570 / 3762 | 482 / 1891 / 2494 | 0.95 | 238 |
| ɛ | “head” | 570 / 1760 / 2538 / 3727 | 564 / 1709 / 2485 | 0.95 | 182 |
| æ | “had” | 619 / 1706 / 2584 / 3805 | 614 / 1691 / 2560 | 0.95 | 290 |
| a | “front open (Fr. patte)” | 719 / 1454 / 2539 / 3994 | 705 / 1463 / 2522 | 0.95 | 290 |
| ɑ | “hod” | 726 / 1348 / 2525 / 3972 | 719 / 1367 / 2513 | 0.95 | 296 |
| ɒ | “Br. lot” | 613 / 945 / 2487 / 3927 | 620 / 1007 / 2461 | 0.50 | 296 |
| ɔ | “hawed” | 628 / 1047 / 2423 / 3936 | 628 / 1093 / 2410 | 0.76 | 296 |
| o | “hoed” | 505 / 949 / 2299 / 3769 | 516 / 1019 / 2293 | 0.42 | 276 |
| ʊ | “hood” | 472 / 1149 / 2280 / 3705 | 491 / 1253 / 2281 | 0.66 | 200 |
| u | “who'd” | 391 / 1040 / 2233 / 3717 | 423 / 1127 / 2235 | 0.24 | 266 |
| ʌ | “hud” | 620 / 1229 / 2385 / 3797 | 591 / 1315 / 2368 | 0.95 | 172 |
| ə | “sofa” | 505 / 1460 / 2340 / 3591 | 505 / 1459 / 2341 | 0.80 | 144 |
| ɐ | “near-open central” | 634 / 1379 / 2408 / 3746 | 582 / 1430 / 2383 | 0.95 | 93 |
| ɝ | “heard” | 465 / 1395 / 1854 / 3168 | 476 / 1439 / 1995 | 0.81 | 220 |
| y | “Fr. tu” | 316 / 1774 / 2138 / 3654 | 394 / 1615 / 2194 | 0.32 | 195 |
| ø | “Fr. peu” | 398 / 1554 / 2216 / 3459 | 421 / 1546 / 2244 | 0.33 | 238 |
| œ | “Fr. peur” | 519 / 1466 / 2295 / 3530 | 517 / 1472 / 2326 | 0.95 | 93 |
| ɨ | “close central” | 347 / 1610 / 2263 / 3732 | 458 / 1532 / 2281 | 0.28 | 138 |
| ɯ | “close back unrounded” | 357 / 1373 / 2284 / 3724 | 452 / 1418 / 2275 | 0.23 | 173 |
| ɤ | “close-mid back unrounded” | 471 / 1272 / 2278 / 3712 | 515 / 1377 / 2300 | 0.40 | 93 |
| ɿ | “Mandarin si (apical)” | 373 / 1469 / 2327 / 3764 | 413 / 1534 / 2406 | 0.27 | 93 |
| ʅ | “Mandarin shi (apical, retroflex)” | 429 / 1613 / 2090 / 2935 | 464 / 1621 / 2323 | 0.25 | 93 |
| u̠ | “Mandarin wu, hu (back u)” | 399 / 731 / 2461 / 3845 | 434 / 900 / 2405 | 0.17 | 266 |
| ʊ̠ | “Mandarin ong (back ʊ)” | 434 / 815 / 2344 / 3834 | 473 / 1032 / 2311 | 0.16 | 200 |
| æ̞ | “Finnish ä (open front)” | 699 / 1656 / 2642 / 4122 | 685 / 1629 / 2605 | 0.95 | 290 |
| u̝ | “Finnish u (close back)” | 374 / 839 / 2188 / 3470 | 408 / 974 / 2200 | 0.16 | 266 |
| ɑ̠ | “Finnish a (open back)” | 695 / 1211 / 2515 / 3914 | 693 / 1245 / 2500 | 0.95 | 296 |

### Consonants, in `əˈCɑ`

| Phone | What | Poles (Hz) | Valleys of \|H\| below 5 kHz, at least 6 dB deep (Hz) | Narrowest (cm²) | Velum port (cm²) | ms |
| --- | --- | --- | --- | --- | --- | --- |
| p | bilabial stop | sealed | – | 0.00 | 0.00 | 80 |
| b | bilabial stop | sealed | – | 0.00 | 0.00 | 81 |
| t | alveolar stop | sealed | – | 0.00 | 0.00 | 71 |
| t̪ | dental stop | sealed | – | 0.00 | 0.00 | 71 |
| d | alveolar stop | sealed | – | 0.00 | 0.00 | 71 |
| ʈ | retroflex stop | sealed | – | 0.00 | 0.00 | 70 |
| ɖ | retroflex stop | 237 / 1726 / 3070 / 4004 | 1139 / 2688 / 3440 / 4996 | 0.00 | 0.00 | 61 |
| c | palatal stop | sealed | – | 0.00 | 0.00 | 75 |
| ɟ | palatal stop | sealed | – | 0.00 | 0.00 | 66 |
| k | velar stop | sealed | – | 0.00 | 0.00 | 77 |
| g | velar stop | sealed | – | 0.00 | 0.00 | 77 |
| q | uvular stop | sealed | – | 0.00 | 0.00 | 80 |
| ɢ | uvular stop | sealed | – | 0.00 | 0.00 | 71 |
| ʔ | glottal glottal | 527 / 1466 / 2355 / 3616 | 1000 / 1931 / 2987 / 3878 | 0.95 | 0.00 | 39 |
| m | bilabial nasal | 324 / 583 / 876 / 1154 | 695 / 1064 / 1233 / 1785 | 0.00 | 0.44 | 69 |
| ɱ | labiodental nasal | 481 / 641 / 1310 / 2347 | 593 / 940 / 1863 / 2528 | 0.02 | 0.44 | 71 |
| n | alveolar nasal | 357 / 598 / 1379 / 1631 | 705 / 1517 / 1831 / 3278 | 0.00 | 0.44 | 59 |
| ɳ | retroflex nasal | 366 / 602 / 1376 / 1787 | 707 / 1579 / 2433 / 3374 | 0.00 | 0.44 | 66 |
| ɲ | palatal nasal | 339 / 598 / 1397 / 2227 | 710 / 1734 / 3201 / 4204 | 0.00 | 0.44 | 71 |
| ŋ | velar nasal | 376 / 608 / 1367 / 2320 | 713 / 1761 / 3278 / 4197 | 0.00 | 0.45 | 87 |
| ɴ | uvular nasal | 406 / 556 / 1188 / 2290 | 702 / 1688 / 2511 / 3300 | 0.00 | 0.44 | 75 |
| ɸ | bilabial fricative | 433 / 1300 / 2330 / 3667 | 901 / 1863 / 3001 / 3901 | 0.12 | 0.00 | 103 |
| β | bilabial fricative | 439 / 1315 / 2326 / 3644 | 909 / 1865 / 2989 / 3890 | 0.14 | 0.00 | 85 |
| f | labiodental fricative | 512 / 1391 / 2372 / 3692 | 962 / 1906 / 3011 / 3918 | 0.14 | 0.00 | 97 |
| v | labiodental fricative | 508 / 1433 / 2365 / 3651 | 977 / 1917 / 2993 / 3899 | 0.21 | 0.00 | 57 |
| θ | dental fricative | 351 / 1412 / 2481 / 3768 | 944 / 1973 / 3120 / 3956 | 0.16 | 0.00 | 86 |
| ð | dental fricative | 359 / 1439 / 2453 / 3725 | 954 / 1968 / 3089 / 3937 | 0.20 | 0.00 | 47 |
| s | alveolar fricative | 351 / 1615 / 2422 / 3727 | 1017 / 2016 / 3045 / 3927 | 0.09 | 0.00 | 98 |
| z | alveolar fricative | 355 / 1604 / 2437 / 3716 | 1013 / 2015 / 3033 / 3918 | 0.12 | 0.00 | 70 |
| ʃ | postalveolar fricative | 396 / 1572 / 2176 / 2884 | 973 / 1866 / 2570 / 3478 | 0.21 | 0.00 | 101 |
| ʒ | postalveolar fricative | 392 / 1594 / 2121 / 2853 | 974 / 1851 / 2537 / 3453 | 0.25 | 0.00 | 66 |
| ʂ | retroflex fricative | 380 / 1648 / 2037 / 3030 | 987 / 2615 / 3550 / 4087 | 0.16 | 0.00 | 113 |
| ʐ | retroflex fricative | 382 / 1668 / 2013 / 3014 | 990 / 2603 / 3541 / 4078 | 0.19 | 0.00 | 85 |
| ç | palatal fricative | 272 / 2148 / 3067 / 3745 | 1233 / 2513 / 3946 / 4208 | 0.18 | 0.00 | 113 |
| ʝ | palatal fricative | 282 / 2151 / 2908 / 3709 | 1216 / 2471 / 3259 / 3927 | 0.23 | 0.00 | 85 |
| x | velar fricative | 458 / 1520 / 2216 / 3699 | 991 / 1882 / 2955 / 3902 | 0.44 | 0.00 | 113 |
| ɣ | velar fricative | 462 / 1509 / 2226 / 3673 | 988 / 1882 / 2948 / 3889 | 0.56 | 0.00 | 85 |
| χ | uvular fricative | 501 / 1161 / 2129 / 3714 | 851 / 1719 / 2921 / 3916 | 0.23 | 0.00 | 113 |
| ʁ | uvular fricative | 506 / 1132 / 2145 / 3708 | 839 / 1719 / 2921 / 3911 | 0.27 | 0.00 | 85 |
| ħ | pharyngeal fricative | 599 / 921 / 2497 / 3949 | 769 / 1869 / 3193 / 4174 | 0.29 | 0.00 | 113 |
| ʕ | pharyngeal fricative | 604 / 935 / 2473 / 3948 | 778 / 1859 / 3172 / 4176 | 0.37 | 0.00 | 85 |
| h | glottal glottal | 551 / 1469 / 2372 / 3646 | 1011 / 1943 / 3007 / 3893 | 0.95 | 0.00 | 71 |
| ɦ | glottal glottal | 561 / 1469 / 2380 / 3658 | 1015 / 1947 / 3015 / 3899 | 0.95 | 0.00 | 75 |
| ɬ | alveolar fricative | 331 / 1774 / 2669 / 3836 | 1043 / 2072 / 3416 / 3991 | 0.12 | 0.00 | 113 |
| ɮ | alveolar fricative | 340 / 1767 / 2516 / 2705 | 1039 / 2060 / 3416 / 3991 | 0.15 | 0.00 | 85 |
| ts | alveolar affricate | 323 / 1656 / 2404 / 3740 | 1030 / 2024 / 3035 / 3933 | 0.05 | 0.00 | 132 |
| dz | alveolar affricate | 326 / 1655 / 2412 / 3735 | 1028 / 2026 / 3024 / 3931 | 0.06 | 0.00 | 113 |
| tʃ | postalveolar affricate | 384 / 1566 / 2155 / 2888 | 969 / 1856 / 2566 / 3485 | 0.11 | 0.00 | 119 |
| dʒ | postalveolar affricate | 379 / 1586 / 2105 / 2866 | 969 / 1843 / 2539 / 3468 | 0.11 | 0.00 | 94 |
| ɕ | alveolo-palatal fricative | 303 / 2102 / 2673 / 3302 | 1159 / 2350 / 2977 / 3606 | 0.18 | 0.00 | 113 |
| ʑ | alveolo-palatal fricative | 306 / 2102 / 2605 / 3294 | 1152 / 2329 / 2947 / 3598 | 0.21 | 0.00 | 85 |
| tɕ | alveolo-palatal affricate | 281 / 2116 / 2701 / 3252 | 1172 / 2368 / 3592 / 4005 | 0.07 | 0.00 | 132 |
| dʑ | alveolo-palatal affricate | 281 / 2121 / 2658 / 3263 | 1170 / 2360 / 3594 / 4005 | 0.08 | 0.00 | 113 |
| tʂ | retroflex affricate | 361 / 1637 / 2021 / 3043 | 982 / 2617 / 3557 / 4095 | 0.09 | 0.00 | 132 |
| dʐ | retroflex affricate | 362 / 1653 / 2000 / 3035 | 983 / 2610 / 3552 / 4091 | 0.10 | 0.00 | 113 |
| pf | labiodental affricate | 500 / 1352 / 2370 / 3716 | 941 / 1893 / 3018 / 3927 | 0.32 | 0.00 | 132 |
| w | labial-velar approximant | 390 / 1017 / 2200 / 3701 | 743 / 1698 / 2885 / 3864 | 0.21 | 0.00 | 77 |
| ʋ | labiodental approximant | 544 / 1493 / 2384 / 3655 | 1017 / 1956 / 3019 / 3902 | 0.94 | 0.00 | 56 |
| ɹ | postalveolar approximant | 488 / 1495 / 2059 / 3085 | 970 / 1782 / 2629 / 3544 | 0.95 | 0.00 | 73 |
| ɻ | retroflex approximant | 433 / 1660 / 2097 / 3054 | 1006 / 1880 / 2643 / 3556 | 0.53 | 0.00 | 61 |
| j | palatal approximant | 270 / 2154 / 3098 / 3734 | 1241 / 2525 / 3946 / 4208 | 0.19 | 0.00 | 74 |
| ɥ | labial-palatal approximant | 269 / 2092 / 2218 / 3646 | 1132 / 2988 / 3876 / 4208 | 0.21 | 0.00 | 52 |
| ɰ | velar approximant | 413 / 1323 / 2208 / 3703 | 901 / 1805 / 2947 / 3905 | 0.19 | 0.00 | 56 |
| l | alveolar lateral | 391 / 1610 / 2554 / 2866 | 1006 / 2010 / 3494 / 4032 | 0.34 | 0.00 | 74 |
| l̪ | dental lateral | 406 / 1556 / 2524 / 2815 | 988 / 1968 / 3446 / 4006 | 0.34 | 0.00 | 75 |
| ɫ | alveolar lateral | 435 / 1398 / 2470 / 2733 | 932 / 1872 / 3386 / 3986 | 0.34 | 0.00 | 74 |
| ɭ | retroflex lateral | 376 / 1724 / 1956 / 3144 | 1000 / 2668 / 3627 / 4199 | 0.34 | 0.00 | 61 |
| ʎ | palatal lateral | sealed | – | 0.00 | 0.00 | 66 |
| ɾ | alveolar tap | 295 / 1666 / 2402 / 2671 | 1013 / 1976 / 3397 / 3999 | 0.06 | 0.00 | 20 |
| ɽ | retroflex tap | 277 / 1739 / 3088 / 4009 | 998 / 2624 / 3584 / 4941 | 0.04 | 0.00 | 28 |
| r | alveolar trill | 531 / 1528 / 2515 / 3672 | 1028 / 2016 / 3035 / 4201 | 0.95 | 0.00 | 103 |
| ʀ | uvular trill | 591 / 1399 / 2344 / 3690 | 995 / 1904 / 3000 / 3902 | 0.95 | 0.00 | 103 |
| ʙ | bilabial trill | 541 / 1397 / 2370 / 3688 | 978 / 1918 / 3025 / 3912 | 0.95 | 0.00 | 113 |

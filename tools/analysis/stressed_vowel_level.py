#!/usr/bin/env python3
"""How far did a change move the stressed vowels' level?

The TSP judge reads a consonant's level against the stressed vowels', so any change to the voice
source (gap, noise, closure abruptness) has to hold the vowels' level or a dozen scored terms move.
This compares two `chimera compare tsp` output folders (each holds `mfa/aligned/<utt>/<utt>.json`
and `mfa/corpus/<utt>/<utt>.wav`): the median change, in dB, of the mean square of the middle half
of every stressed (ARPAbet stress 1) vowel, per sex. It is reliable to about 0.05 dB.

  python3 -I tools/analysis/stressed_vowel_level.py out/baseline/tsp out/hill/try/tsp

Run the first folder's judge on the build before the change and the second's on the build after.
Python standard library only. Not a judge: it reads the judge's renders and alignments and edits
neither.
"""
import json, glob, os, sys, re, wave, array, math, statistics as st
base, new = sys.argv[1], sys.argv[2]
VOW=('AA','AE','AH','AO','AW','AY','EH','ER','EY','IH','IY','OW','OY','UH','UW')
def wav(p):
    w=wave.open(p); a=array.array('h'); a.frombytes(w.readframes(w.getnframes())); return a, w.getframerate()
def ms(a,sr,t0,t1):
    seg=a[int(t0*sr):int(t1*sr)]
    return sum(x*x for x in seg)/max(1,len(seg))
diffs={'male':[],'female':[]}; 
for d in sorted(glob.glob(f'{base}/mfa/aligned/*/')):
    n=os.path.basename(d.rstrip('/'))
    sex='male' if n.startswith('male') else 'female'
    try:
        ph=json.load(open(f'{d}{n}.json'))['tiers']['phones']['entries']
    except Exception: continue
    wa=f'{base}/mfa/corpus/{n}/{n}.wav'; wb=f'{new}/mfa/corpus/{n}/{n}.wav'
    if not (os.path.exists(wa) and os.path.exists(wb)): continue
    a,sr=wav(wa); b,_=wav(wb)
    for t0,t1,l in ph:
        if re.sub(r'\d','',l) in VOW and l.endswith('1'):
            m0=t0+0.25*(t1-t0); m1=t1-0.25*(t1-t0)
            x=ms(a,sr,m0,m1); y=ms(b,sr,m0,m1)
            if x>0 and y>0: diffs[sex].append(10*math.log10(y/x))
for s,v in diffs.items(): print(s, len(v), 'median shift of stressed-vowel mid RMS: %+.2f dB'%st.median(v), ' mean %+.2f'%st.mean(v))

#!/usr/bin/env python3
"""Render controlled performer trials from the frozen baseline and current Rust engine."""
import array
import hashlib
import html
import json
import math
from pathlib import Path
import shutil
import subprocess
import sys
import wave

ROOT = Path(__file__).resolve().parents[1]
BASE = ROOT / 'output/before-performer'
OUT = ROOT / 'output/performer-trials'
MOODS = ['ready','curious','happy','alarm','celebrate','wrong','waiting']
SEEDS = [1,42,1901]
TONE_PATCH = '// Controlled trial: preserve every pitch, duration, level and amplitude curve.\n// Only the harmonic trajectory changes, globally instead of once per note.\npub(crate) fn expression(mood: Mood, seed: u32) -> Phrase {\n    let mut p = old_expression(mood, seed);\n    if matches!(mood, Mood::Awake | Mood::Sad | Mood::Bored) { return p; }\n    let duration: f32 = p.gestures().iter().map(|g| g.duration_ms+g.gap_ms).sum();\n    let mut time = 0.;\n    for g in &mut p.gestures[..p.len] {\n        g.articulation.harmonics = [trial_colour(time/duration), trial_colour((time+g.duration_ms)/duration)];\n        time += g.duration_ms + g.gap_ms;\n    }\n    p\n}\nfn trial_colour(t: f32) -> [f32;4] {\n    const COLOURS: [[f32;4];5] = [[0.50,0.10,0.35,0.03],[0.21,0.66,0.09,0.025],[0.77,0.13,0.07,0.02],[0.94,0.025,0.015,0.005],[0.77,0.13,0.07,0.02]];\n    let x = t.clamp(0.,1.)*4.;\n    let i = (x as usize).min(3);\n    let f=x-i as f32;\n    core::array::from_fn(|k| COLOURS[i][k]+f*(COLOURS[i+1][k]-COLOURS[i][k]))\n}\n'


def digest(file): return hashlib.sha256(file.read_bytes()).hexdigest()


def read(file):
    with wave.open(str(file)) as w:
        assert (w.getnchannels(),w.getsampwidth(),w.getframerate()) == (1,2,44100)
        samples=array.array('h',w.readframes(w.getnframes()))
    if sys.byteorder != 'little': samples.byteswap()
    return samples


def metrics(samples):
    # Fixed 20 ms windows; gate relative to each take's maximum window RMS.
    blocks=[samples[i:i+882] for i in range(0,len(samples),882)]
    levels=[sum(v*v for v in b)/len(b) for b in blocks]
    selected=[b for b,e in zip(blocks,levels) if e > max(levels)*.01]
    active=math.sqrt(sum(v*v for b in selected for v in b)/sum(map(len,selected)))/32768
    rms=math.sqrt(sum(v*v for v in samples)/len(samples))/32768
    return dict(duration_s=len(samples)/44100,peak=max(abs(v) for v in samples)/32768,
        rms_dbfs=20*math.log10(rms),active_rms_dbfs=20*math.log10(active),active_rms=active)


def write(file,samples):
    if sys.byteorder != 'little': samples.byteswap()
    with wave.open(str(file),'wb') as w:
        w.setparams((1,2,44100,0,'NONE','not compressed'));w.writeframes(samples.tobytes())


def main():
    baseline=json.loads((BASE/'manifest.json').read_text())
    for p,h in baseline['source_sha256'].items(): assert digest(BASE/p)==h
    OUT.mkdir(parents=True,exist_ok=True)
    tone=OUT/'tone-source';tone.mkdir(exist_ok=True)
    shutil.copytree(BASE/'src',tone/'src',dirs_exist_ok=True)
    for name in ['Cargo.toml','Cargo.lock','build.rs']: shutil.copy2(BASE/name,tone/name)
    original=(BASE/'src/voice.rs').read_text()
    patched=original.replace('pub(crate) fn expression(mood: Mood, seed: u32) -> Phrase {','fn old_expression(mood: Mood, seed: u32) -> Phrase {',1)+TONE_PATCH
    # Verify that the isolated tone trial has not silently changed performance.
    patched += r"""
#[cfg(test)] mod isolation {
    use super::*;
    #[test] fn tone_trial_changes_only_harmonics() {
        for mood in Mood::ALL {
            if matches!(mood,Mood::Yawn|Mood::Shaken) {continue;}
            for seed in [1,42,1901] {
                let a=old_expression(mood,seed);let b=expression(mood,seed);
                assert_eq!(a.gestures().len(),b.gestures().len());
                for (x,y) in a.gestures().iter().zip(b.gestures()) {
                    assert_eq!(x.pitch,y.pitch);assert_eq!(x.duration_ms,y.duration_ms);
                    assert_eq!(x.gap_ms,y.gap_ms);assert_eq!(x.level,y.level);
                    assert_eq!(x.vibrato_hz,y.vibrato_hz);assert_eq!(x.vibrato_depth,y.vibrato_depth);
                    assert_eq!(x.breath,y.breath);assert_eq!(x.articulation.amplitude,y.articulation.amplitude);
                    assert_eq!(x.articulation.pulse_hz,y.articulation.pulse_hz);
                    assert_eq!(x.articulation.pulse_depth,y.articulation.pulse_depth);
                    assert_eq!(x.articulation.joined,y.articulation.joined);
                    assert_eq!(x.articulation.resonance,y.articulation.resonance);
                    assert_eq!(x.articulation.presence,y.articulation.presence);
                    assert_eq!(x.articulation.pulse_skew,y.articulation.pulse_skew);
                }
            }
        }
    }
}
"""
    (tone/'src/voice.rs').write_text(patched)
    for source,target in [(BASE,OUT/'baseline-build'),(tone,OUT/'build')]:
        subprocess.run(['cargo','build','--release','--manifest-path',str(source/'Cargo.toml'),'--target-dir',str(target),'--bin','r2d2'],check=True)
    subprocess.run(['cargo','test','--release','--manifest-path',str(tone/'Cargo.toml'),'--target-dir',str(OUT/'build'),'--lib'],check=True)
    subprocess.run(['cargo','build','--release','--bin','r2d2'],cwd=ROOT,check=True)
    binaries={'previous':OUT/'baseline-build/release/r2d2','tone':OUT/'build/release/r2d2','rebuilt':ROOT/'target/release/r2d2'}
    records=[]
    for mood in MOODS:
        for seed in SEEDS:
            group=[]
            for variant,binary in binaries.items():
                name=f'{mood}-{variant}-{seed}.wav';file=OUT/name
                subprocess.run([str(binary),'say',mood,str(file),'--seed',str(seed)],check=True,capture_output=True)
                samples=read(file);m=metrics(samples)
                assert samples[0]==samples[-1]==0 and 0<m['peak']<.30
                group.append((samples,dict(mood=mood,seed=seed,variant=variant,file=name,sha256=digest(file),**m)))
            target=min(row['active_rms'] for _,row in group)
            for samples,row in group:
                gain=target/row['active_rms'];assert 0<gain<=1.000001
                matched=array.array('h',(round(v*gain) for v in samples))
                name=row['file'].replace('.wav','-matched.wav');write(OUT/name,matched)
                row.update(matched_file=name,matched_sha256=digest(OUT/name),comparison_gain=gain,
                    matched_active_rms_dbfs=metrics(matched)['active_rms_dbfs'])
                assert abs(row['matched_active_rms_dbfs']-20*math.log10(target))<.02
                records.append(row)
    sources={str(p.relative_to(ROOT)):digest(p) for p in sorted((ROOT/'src').rglob('*.rs'))}
    manifest=dict(source_sha256=sources,baseline_source_sha256=baseline['source_sha256'],
        tone_source_sha256={str(p.relative_to(tone)):digest(p) for p in sorted((tone/'src').rglob('*.rs'))},
        preserved=baseline['scope']['preserve'],rebuilt=MOODS,seeds=SEEDS,takes=records,
        selected='rebuilt',selection_basis='Engineering candidate: distinct action vocabulary, phase/pressure continuity, contrast between flutter and clear voicing, and intended phrase shape. Not a claim of listener preference.',
        matching='20 ms window RMS, gate at 10% of maximum window RMS; attenuate each group to its quietest active RMS. Approximate level control, not perceptual loudness normalization. Original files retain firmware 35% gain.',
        reproducible='python3 tools/performer_trials.py; requires the frozen output/before-performer snapshot.')
    (OUT/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
    sections=[]
    descriptions={'ready':'A small gathering sound and a clear acknowledgement.','curious':'A hesitation grows into a rising question.','happy':'A fluttering tumble with a light chirped reply.','alarm':'A pressured high–low call, then a clearer insistence.','celebrate':'A rising flourish that opens into a whistle.','wrong':'A brief protest drops into a soft murmur.','waiting':'One continuous staggered effort, retaining bored’s moving tone and renewed swell.'}
    for mood in MOODS:
        players=''.join(f'<div><h3>{label}</h3><audio controls preload="none" data-mood="{mood}" data-variant="{variant}" src="/trials/{mood}-{variant}-1-matched.wav" aria-label="{mood} {label}"></audio></div>' for variant,label in [('previous','Previous'),('tone','Tone change only'),('rebuilt','Rebuilt')])
        sections.append(f'<section><h2>{mood.title()}</h2><p>{html.escape(descriptions[mood])}</p><div class="players">{players}</div></section>')
    (OUT/'index.html').write_text("""<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Poppy · seven new performances</title>
<style>:root{color-scheme:dark}*{box-sizing:border-box}body{max-width:1150px;margin:auto;padding:36px 24px;background:#101a1c;color:#e5eeeb;font:16px/1.6 system-ui}h1{font-size:38px;line-height:1.15}h2{margin:0}h3{font-size:14px;color:#c6d5bf}p{color:#adbfba}a{color:#c8e8a4}section{padding:24px;margin:24px 0;border:1px solid #304441;border-radius:14px;background:#172427}.players{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:22px}audio{width:100%}.controls{display:flex;align-items:center;gap:24px;flex-wrap:wrap}select{padding:9px;font:inherit}input{accent-color:#c8e8a4}@media(max-width:700px){.players{grid-template-columns:1fr}h1{font-size:30px}}</style>
<h1>Seven new performances.</h1><p>Yawn, awake, shaken, sad and bored are preserved. Compare the previous voices, a change of tone alone, and the rebuilt performances.</p><p><a href="/">Live studio →</a> · <a href="/showcase">Character scene</a></p>
<div class="controls"><label>Take <select id="seed"><option>1</option><option>42</option><option>1901</option></select></label><label><input id="matched" type="checkbox" checked> Match playback level</label></div><p id="level-note">Active RMS matched to reduce level bias. This is an approximate comparison, not a perceptual loudness match. Nothing plays automatically.</p>
"""+''.join(sections)+"""<p>The rebuilt column is the current studio voice. Your listening judgement determines whether the character works.</p><p><a href="/trials/manifest.json">Reproduction settings and measurements</a></p>
<script>const players=[...document.querySelectorAll('audio')];function update(){const seed=document.querySelector('#seed').value;const match=document.querySelector('#matched').checked;for(const a of players){a.pause();a.src=`/trials/${a.dataset.mood}-${a.dataset.variant}-${seed}${match?'-matched':''}.wav`;a.load()}document.querySelector('#level-note').textContent=match?'Active RMS matched to reduce level bias. This is an approximate comparison, not a perceptual loudness match. Nothing plays automatically.':'Original engine levels, including the firmware 35% gain. Nothing plays automatically.'}document.querySelector('#seed').addEventListener('change',update);document.querySelector('#matched').addEventListener('change',update);document.addEventListener('play',e=>players.forEach(a=>{if(a!==e.target)a.pause()}),true)</script></html>""")
    print(f'PASS: {len(records)} takes, tone-only isolation, bounded PCM, matched-level comparisons. {OUT/"index.html"}')


if __name__ == '__main__': main()

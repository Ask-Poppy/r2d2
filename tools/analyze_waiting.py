#!/usr/bin/env python3
# /// script
# dependencies = ["numpy==2.4.6", "scipy==1.17.1", "matplotlib==3.10.9"]
# ///
"""Compare approved anchors, rejected waiting and controlled alternatives in PCM."""
import array
import hashlib
import html
import json
from pathlib import Path
import shutil
import subprocess
import wave
import numpy as np
from scipy import signal
import matplotlib.pyplot as plt
from analyze_audio import analyze, db
from performer_trials import read, write, metrics

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT/'output/waiting-study'
ARCHIVE = ROOT/'output/listening-reviews/234302f9ca5983963014/audio'


def sha(file): return hashlib.sha256(file.read_bytes()).hexdigest()


def main():
    OUT.mkdir(exist_ok=True, parents=True)
    subprocess.run(['cargo','run','--quiet','--release','--example','waiting_study'],cwd=ROOT,check=True)
    sources = {}
    for mood in ['yawn','awake','shaken','sad','bored']:
        sources[mood] = ARCHIVE/f'{mood}-candidate-1.wav'
    for version in ['previous','candidate']:
        sources[f'rejected-{version}'] = ARCHIVE/f'waiting-{version}-1.wav'
    # Freeze the quick shared-gather revision as an explicit comparison, even
    # if a later production selection changes waiting again.
    quick = OUT/'gather-1.wav'
    if not quick.exists(): shutil.copy2(ROOT/'output/waiting.wav', quick)
    sources['gather'] = quick
    for variant in ['bored-body','bored-presence','shaken-body']:
        sources[variant] = OUT/f'{variant}-1.wav'
    records, data = {}, {}
    for name, file in sources.items():
        samples = read(file)
        x = np.array(samples, dtype=float)/32768
        summary, d = analyze(x)
        # Analyse actual signal energy, not control weights. 120 ms smoothing
        # separates phrase pressure from the faster intentional pulse texture.
        macro = np.sqrt(np.maximum(0., signal.convolve(x*x, np.ones(5292)/5292, mode='same')))
        active = d['envelope'] > max(d['envelope'])*.1
        intervals = summary['activity_spans_s']
        longest_gap = max([b[0]-a[1] for a,b in zip(intervals,intervals[1:])] or [0.])
        f, p = signal.periodogram(x, 44100, window='hann')
        band = lambda low,high: float(p[(f>=low)&(f<high)].sum()/p.sum())
        quantiles = np.percentile(d['frames']['centroid'][d['frames']['active']], [10,50,90]).tolist()
        # Modulation spectrum of a 5 ms RMS envelope, excluding the DC/slow
        # phrase envelope; descriptive, not an emotional-quality objective.
        env = signal.resample_poly(d['envelope'],1,220)
        mf, mp = signal.periodogram(env, 44100/220, window='hann')
        band_p = (mf>=5)&(mf<=25)
        records[name] = dict(file=str(file.relative_to(ROOT)), sha256=sha(file),
            **(summary | metrics(samples)), active_fraction=float(active.mean()), longest_internal_gap_s=longest_gap,
            centroid_hz_p10_p50_p90=quantiles, energy_800_2500=band(800,2500), energy_below_300=band(0,300),
            envelope_modulation_5_25_hz_share=float(mp[band_p].sum()/max(mp[mf>=1].sum(),1e-20)))
        d['macro'] = macro; data[name] = d
    plotted = ['bored','shaken','rejected-candidate','gather','bored-body','bored-presence','shaken-body']
    fig, axes = plt.subplots(3,len(plotted),figsize=(22,9),constrained_layout=True,sharey='row')
    for c,name in enumerate(plotted):
        d = data[name]; duration=len(d['x'])/44100
        axes[0,c].set_title(name)
        axes[0,c].plot(d['t']/duration,d['envelope']/max(d['envelope']),color='#91bbb1',lw=.7)
        axes[0,c].plot(d['t']/duration,d['macro']/max(d['macro']),color='#71418f',lw=1.5)
        axes[1,c].pcolormesh(d['st']/duration,d['f'],db(abs(d['z'])),shading='auto',cmap='magma',vmin=-80,vmax=-25,rasterized=True)
        axes[1,c].set(yscale='log',ylim=(75,4000))
        axes[1,c].set_yticks([100,300,1000,3000],labels=['100','300','1k','3k'])
        axes[2,c].plot(d['frames']['time']/duration,np.where(d['frames']['active'],d['frames']['centroid'],np.nan),color='#267d72')
        axes[2,c].set(ylim=(0,1600),xlabel=f'Fraction of phrase ({duration:.2f}s)')
        for r in range(3): axes[r,c].set_xlim(0,1); axes[r,c].grid(alpha=.15)
    axes[0,0].set_ylabel('RMS / own peak\nfast (green), 120ms (purple)')
    axes[1,0].set_ylabel('Spectrum (Hz)')
    axes[2,0].set_ylabel('Spectral centroid (Hz)')
    fig.suptitle('Waiting: approved voices, rejected pattern, shared-gather revision, anchor-derived alternatives\nNormalized time for shape comparison; spectrograms share actual playback-level scale. Seed 1.',fontsize=14)
    fig.savefig(OUT/'comparison.png',dpi=140);plt.close(fig)
    # Match every new direction to the quietest active RMS, per seed. No gain-up.
    for seed in [1,42,1901]:
        variants=['bored-body','bored-presence','shaken-body']
        rows={v:read(OUT/f'{v}-{seed}.wav') for v in variants}
        target=min(metrics(s)['active_rms'] for s in rows.values())
        for v,s in rows.items():
            gain=target/metrics(s)['active_rms']
            write(OUT/f'{v}-{seed}-matched.wav',array.array('h',(round(x*gain) for x in s)))
    for name in ['bored','shaken','rejected-previous','rejected-candidate']:
        shutil.copy2(sources[name],OUT/f'{name}-reference.wav')
    assets = {p.name:sha(p) for p in OUT.glob('*.wav')}
    result=dict(takes=records, source_sha256={str(p.relative_to(ROOT)):sha(p) for p in sorted((ROOT/'src').rglob('*.rs'))},
        experiment_sha256=sha(ROOT/'examples/waiting_study.rs'), files=assets,
        limits='No emotional classifier or simulated listener. Time normalization is for plot comparison only. Broad spectral metrics are affected by register and envelope. Upper-band energy does not directly measure perceptual richness. Alternatives retain mathematical control trajectories, not audio samples.')
    (OUT/'analysis.json').write_text(json.dumps(result,indent=2)+'\n')
    cards = []
    for variant,title,description in [
        ('bored-presence','A thought in progress','Selected candidate. Bored’s staggered pressure and moving tone, compressed into one quiet utterance with a little more upper detail.'),
        ('bored-body','The same gesture, less upper detail','Controlled comparison: identical pitch, timing, envelope and pulse motion; only the fifth/seventh partial level differs.'),
        ('shaken-body','A busier flutter','Alternative: the first continuous body of shaken, lowered and shortened, without its separate high reply.')]:
        cards.append(f'<section><h2>{html.escape(title)}</h2><p>{html.escape(description)}</p><audio controls preload="none" data-variant="{variant}" src="/waiting/{variant}-1-matched.wav" aria-label="{html.escape(title)}"></audio></section>')
    refs = ''.join(f'<div><h3>{label}</h3><audio controls preload="none" src="/waiting/{name}-reference.wav" aria-label="{label}"></audio></div>' for name,label in [('bored','Approved bored'),('shaken','Approved shaken'),('rejected-previous','Rejected waiting · earlier'),('rejected-candidate','Rejected waiting · reviewed candidate')])
    (OUT/'index.html').write_text('''<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Poppy · waiting study</title><link rel="stylesheet" href="/listen.css">
<header><a href="/">← Voice studio</a><p class="eyebrow">POPPY / WAITING STUDY</p><h1>A thought in progress.</h1><p class="intro">One continuous, staggered utterance. The new waiting candidate keeps the movement inside the sounds you liked.</p></header>
<main><div class="settings"><label>Take <select id="seed"><option>1</option><option>42</option><option>1901</option></select></label><label><input type="checkbox" id="match" checked> Compare at similar level</label></div>
<p class="small" id="note">The three alternatives are approximately matched by active RMS. Reference players below retain original levels. Nothing plays automatically.</p>'''+''.join(cards)+'''
<details><summary>The approved anchors and rejected pattern</summary><div id="anchor-list">'''+refs+'''</div></details>
<details><summary>What changed and why</summary><p>The rejected 1.35-second pattern leaves roughly 0.9 seconds between its two active sounds. The new 1.05-second cue carries one evolving pressure and harmonic trajectory. It retains bored’s uneven flutter and renewed swell, with a modest register lift.</p><p>The alternatives test complete gesture transfer and a separate upper-partial change. These measurements guide the design; they do not establish listening preference. The selected candidate is available as Waiting in the live studio.</p><a href="/waiting/comparison.png">Waveform and spectrum comparison</a> · <a href="/waiting/analysis.json">Measurements and exact sources</a></details></main>
<style>section{margin:22px 0}section p{color:#bdcdc5}section audio{margin-top:20px}details{margin-top:24px}</style>
<script>const players=[...document.querySelectorAll('audio')];function update(){for(const a of players){a.pause();if(a.dataset.variant){a.src=`/waiting/${a.dataset.variant}-${document.querySelector('#seed').value}${document.querySelector('#match').checked?'-matched':''}.wav`;a.load()}}document.querySelector('#note').textContent=document.querySelector('#match').checked?'The three alternatives are approximately matched by active RMS. Reference players below retain original levels. Nothing plays automatically.':'All players use original engine levels, including the firmware 35% gain.'}document.querySelector('#seed').onchange=update;document.querySelector('#match').onchange=update;document.addEventListener('play',e=>players.forEach(a=>{if(a!==e.target)a.pause()}),true);</script></html>''')
    for name,r in records.items():
        print(name, 'active',round(r['active_fraction'],2),'gap',round(r['longest_internal_gap_s'],2),'centroid',round(r['centroid_hz_median']),
              '800–2500',round(r['energy_800_2500'],3),'peaks',r['peaks_within_20db_median'])


if __name__ == '__main__': main()

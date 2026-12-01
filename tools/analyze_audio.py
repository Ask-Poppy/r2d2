#!/usr/bin/env python3
# /// script
# dependencies = ["numpy==2.4.6", "scipy==1.17.1", "matplotlib==3.10.9"]
# ///
"""Time-resolved reference/synth comparison; no synthesis parameters are fitted here.
Run: uv run tools/analyze_audio.py
"""
import argparse
import csv
import hashlib
import json
from pathlib import Path
import wave
import numpy as np
from scipy import signal
import matplotlib
matplotlib.use('Agg')
import matplotlib.pyplot as plt

FS = 44100
PAIRS = {'startup_awake': 'awake', 'startup_yawn': 'yawn', 'startup_shaken': 'shaken',
         'ready': 'ready', 'touch_down': 'touch-down', 'touch_click': 'touch-click'}
COLORS = ['#2166ac', '#bf812d']


def db(value):
    return 20 * np.log10(np.maximum(value, 1e-12))


def spans(mask, times, min_length=0.0, bridge=0.0):
    edges = np.diff(np.r_[False, mask, False].astype(int))
    segments = [(float(times[a]), float(times[min(b, len(times)-1)]))
                for a, b in zip(np.where(edges == 1)[0], np.where(edges == -1)[0])]
    merged = []
    for a, b in segments:
        if merged and a-merged[-1][1] <= bridge:
            merged[-1] = (merged[-1][0], b)
        else:
            merged.append((a, b))
    return [(a, b) for a, b in merged if b-a >= min_length]


def periodic_pitch(x):
    # YIN difference function and cumulative-mean normalization; 46 ms frames,
    # 5 ms hops at 11.025 kHz. Report no pitch when periodicity is insufficient.
    y = signal.resample_poly(x, 1, 4)
    rate = FS/4
    size, hop = 512, 55
    padded = np.pad(y, (size//2, size//2))
    tracks = []
    low, high = int(rate/2500), int(rate/75)
    for center in range(0, len(y), hop):
        v = padded[center:center+size].copy()
        v -= np.mean(v)
        rms = np.sqrt(np.mean(v*v))
        corr = np.fft.irfft(abs(np.fft.rfft(v, 2*size))**2)[:high+1]
        energy = np.r_[0., np.cumsum(v*v)]
        lag = np.arange(high+1)
        difference = np.maximum(energy[size-lag] + energy[size] - energy[lag] - 2*corr, 0.)
        cumulative = np.cumsum(difference[1:])
        cmnd = np.ones(high+1)
        cmnd[1:] = difference[1:] * np.arange(1, high+1) / np.maximum(cumulative, 1e-20)
        candidates = np.where(cmnd[low:high] < .15)[0]
        pitch, confidence = np.nan, 0.
        if candidates.size:
            k = int(candidates[0]+low)
            while k < high-1 and cmnd[k+1] < cmnd[k]:
                k += 1
            confidence = 1-cmnd[k]
            denominator = cmnd[k-1] - 2*cmnd[k] + cmnd[k+1]
            shift = .5*(cmnd[k-1]-cmnd[k+1])/denominator if abs(denominator)>1e-12 else 0.
            pitch = rate/(k+np.clip(shift, -.5, .5))
        tracks.append((center/rate, pitch, confidence, rms))
    return np.array(tracks)


def analyze(x, short=False):
    t = np.arange(len(x))/FS
    env_size = round(FS * (.0005 if short else .005))
    envelope = np.sqrt(np.maximum(signal.convolve(x*x, np.ones(env_size)/env_size, mode='same'), 0.))
    activity = envelope >= max(np.max(envelope)*.1, .001)
    energy = np.cumsum(x*x)
    fractions = [float(t[min(np.searchsorted(energy, q*energy[-1]),len(t)-1)]) for q in [.01,.05,.5,.95,.99]]
    # 23.2 ms time resolution for voices, 2.9 ms for touch. Zero padding only
    # interpolates the frequency grid, it does not improve physical resolution.
    nperseg = 128 if short else 1024
    hop = 22 if short else 220
    f, st, z = signal.stft(x, FS, window='hann', nperseg=nperseg, noverlap=nperseg-hop,
                         nfft=4096, boundary='zeros', padded=True)
    power = abs(z)**2
    valid_bins = (f >= 75) & (f <= 12000)
    p = power[valid_bins]
    frequencies = f[valid_bins]
    total = np.sum(p, axis=0)
    frame_rms = np.interp(st, t, envelope)
    active = frame_rms >= max(np.max(envelope)*.1, .001)
    dominant = frequencies[np.argmax(p, axis=0)]
    centroid = np.sum(p*frequencies[:,None], axis=0)/np.maximum(total,1e-20)
    cdf = np.cumsum(p,axis=0)/np.maximum(total,1e-20)
    width = frequencies[np.argmax(cdf>=.9,axis=0)]-frequencies[np.argmax(cdf>=.1,axis=0)]
    upper = np.sum(power[f>=3000],axis=0)/np.maximum(np.sum(power,axis=0),1e-20)
    peak_count = [len(signal.find_peaks(abs(z[valid_bins,j]), height=np.max(abs(z[valid_bins,j]))*.1,
                                       distance=max(1,round(FS/nperseg/(FS/4096))))[0]) for j in range(len(st))]
    pitch = periodic_pitch(x) if not short else np.empty((0,4))
    if len(pitch):
        audible = np.interp(pitch[:,0],t,envelope) >= max(np.max(envelope)*.1,.001)
        good = audible & np.isfinite(pitch[:,1])
        pitch[~good,1] = np.nan
        coverage = float(np.sum(good)/max(1,np.sum(audible)))
        f0_quantiles = np.percentile(pitch[good,1],[10,50,90]).tolist() if np.any(good) else None
    else:
        coverage, f0_quantiles = None, None
    short_frequency_windows = []
    instantaneous = None
    if short:
        filtered = signal.sosfiltfilt(signal.butter(3,[80,2500],btype='bandpass',fs=FS,output='sos'),x)
        analytic = signal.hilbert(filtered)
        instantaneous = signal.savgol_filter(np.gradient(np.unwrap(np.angle(analytic)))*FS/(2*np.pi),45,2)
        valid_phase = abs(analytic) > .1*max(abs(analytic))
        windows = [(.025,.03),(.03,.035),(.035,.04),(.04,.05)] if len(x)/FS > .1 else [(.002,.003),(.003,.004),(.004,.005),(.005,.006)]
        for lo,hi in windows:
            selected = (t>=lo)&(t<hi)&valid_phase
            short_frequency_windows.append(dict(window_s=[lo,hi],frequency_hz_p10_p50_p90=np.percentile(instantaneous[selected],[10,50,90]).tolist() if np.any(selected) else None))
    # Prominent envelope pulses, not beats or semantic syllables.
    smooth_size = round(FS*(.0003 if short else .012))
    smoothed = signal.convolve(envelope, np.ones(smooth_size)/smooth_size, mode='same')
    peaks, props = signal.find_peaks(smoothed, distance=round(FS*(.001 if short else .04)),
                                    prominence=np.max(smoothed)*.15, height=np.max(smoothed)*.15)
    pulse_times = t[peaks]
    if short:
        pulse_times = np.array([t[np.argmax(smoothed)]])  # do not label carrier cycles as events
    modulation = []
    if len(pitch):
        good = np.isfinite(pitch[:,1])
        # Each uninterrupted confident pitch run stands alone; no gap interpolation.
        edges = np.diff(np.r_[False,good,False].astype(int))
        for a,b in zip(np.where(edges==1)[0], np.where(edges==-1)[0]):
            if b-a < 70: continue
            semitones = 12*np.log2(pitch[a:b,1])
            if np.max(abs(np.diff(semitones))) > 2: continue  # octave/note transitions
            w = min(51, (b-a)//2*2-1)
            residual = semitones - signal.savgol_filter(semitones,w,2)
            mf, mp = signal.periodogram(residual,fs=(FS/4)/55, window='hann', nfft=2048)
            band = (mf>=3)&(mf<=35)
            k = np.argmax(mp[band]); freq = mf[band][k]
            total_mod = np.sum(mp[band])
            share = np.sum(mp[(mf>=freq-1)&(mf<=freq+1)])/max(total_mod,1e-20)
            modulation.append(dict(start_s=float(pitch[a,0]),end_s=float(pitch[b-1,0]),
                                   candidate_hz=float(freq),band_share=float(share),
                                   residual_p10_p90_semitones=np.percentile(residual,[10,90]).tolist()))
    pulse_sensitivity = []
    for threshold in [.1,.15,.2]:
        candidate,_=signal.find_peaks(smoothed,distance=round(FS*.04),prominence=np.max(smoothed)*threshold,height=np.max(smoothed)*threshold)
        for lo,hi in [(.49,1.1),(1.2,1.8),(1.9,2.3),(2.3,2.7)]:
            pt=t[candidate[(t[candidate]>=lo)&(t[candidate]<=hi)]]
            if len(pt)>2:
                pulse_sensitivity.append(dict(threshold_fraction=threshold,window_s=[lo,hi],pulse_times_s=pt.tolist(),median_rate_hz=float(1/np.median(np.diff(pt)))))
    result = dict(short_frequency_windows=short_frequency_windows,pulse_rate_sensitivity=pulse_sensitivity,duration_s=len(x)/FS, peak=float(np.max(abs(x))),rms_dbfs=float(db(np.sqrt(np.mean(x*x)))),
                  rms_peak_time_ms=float(t[np.argmax(envelope)]*1000),
                  energy_time_s=dict(zip(['p01','p05','p50','p95','p99'],fractions)),
                  activity_spans_s=spans(activity,t,.001 if short else .025,.001 if short else .025),
                  envelope_pulses_s=pulse_times.tolist(), pulse_intervals_s=np.diff(pulse_times).tolist(),
                  dominant_hz_p10_p50_p90=np.percentile(dominant[active],[10,50,90]).tolist(),
                  centroid_hz_median=float(np.median(centroid[active])),
                  bandwidth_p10_p90_hz_median=float(np.median(width[active])),
                  peaks_within_20db_median=float(np.median(np.array(peak_count)[active])),
                  energy_above_3khz_median=float(np.median(upper[active])),
                  periodic_pitch_coverage=coverage, periodic_pitch_hz_p10_p50_p90=f0_quantiles,
                  pitch_modulation_candidates=modulation)
    frames = dict(time=st,dominant=dominant,centroid=centroid,width=width,active=active)
    return result, dict(t=t,x=x,envelope=envelope,f=f,st=st,z=z,pitch=pitch,frames=frames)


def plot_pair(name, pair, out):
    short = name.startswith('touch')
    fig, axes = plt.subplots(3,2,figsize=(14,9),constrained_layout=True,sharex='col')
    fig.suptitle(name.replace('_',' ').title()+' — reference / procedural',fontsize=18)
    max_time = max(p[1]['t'][-1] for p in pair)
    xmax = min(max_time,.03 if name=='touch_click' else .09) if short else max_time
    for col, ((summary,d),title,color) in enumerate(zip(pair,['Firmware reference','Current procedural'],COLORS)):
        multiplier = 1000 if short else 1
        time = d['t']*multiplier
        axes[0,col].plot(time,d['x'],color=color,alpha=.35,lw=.5)
        axes[0,col].plot(time,d['envelope'],color=color,lw=1.4,label='RMS envelope')
        axes[0,col].set_title(title,fontsize=13)
        axes[0,col].set_ylim(-.42,.42) if name=='touch_click' else axes[0,col].set_ylim(-1,1)
        axes[0,col].set_ylabel('Source PCM amplitude')
        axes[0,col].legend(loc='upper right',frameon=False)
        mesh = axes[1,col].pcolormesh(d['st']*multiplier,d['f'],db(abs(d['z'])),shading='auto',
                               cmap='magma',vmin=-70,vmax=-10,rasterized=True)
        axes[1,col].set_yscale('log'); axes[1,col].set_ylim(100,8000)
        axes[1,col].set_yticks([100,300,1000,3000,8000],labels=['100','300','1k','3k','8k'])
        axes[1,col].set_ylabel('Spectrogram · Hz')
        if short:
            f,psd=signal.periodogram(d['x'],FS,nfft=16384)
            # Independent frequency axis for the bottom row of touch plots.
            axes[2,col].remove()
            ax=fig.add_subplot(3,2,5+col)
            ax.plot(f,10*np.log10(np.maximum(psd,1e-16)),color=color,lw=1)
            ax.set(xlim=(100,8000),ylim=(-100,-35),xlabel='Frequency · Hz',ylabel='PSD · dBFS/Hz')
            ax.grid(alpha=.18)
        else:
            fr=d['frames']; ridge=np.where(fr['active'],fr['dominant'],np.nan)
            axes[2,col].plot(fr['time'],ridge,color='#888888',lw=.8,label='Strongest spectral ridge')
            axes[2,col].plot(d['pitch'][:,0],d['pitch'][:,1],color=color,lw=1.1,label='Confident periodic pitch')
            axes[2,col].set(ylim=(75,3000),yscale='log',ylabel='Frequency · Hz',xlabel='Time · seconds')
            axes[2,col].legend(loc='upper right',frameon=False,fontsize=8)
        for row in [0,1] if short else [0,1,2]:
            axes[row,col].set_xlim(0,xmax*multiplier)
            axes[row,col].grid(alpha=.13)
        if short:
            axes[1,col].set_xlabel('Time · milliseconds (onset zoom)')
            axes[1,col].tick_params(axis='x',labelbottom=True)
    fig.colorbar(mesh, ax=[axes[1,0],axes[1,1]], label='Magnitude · dBFS', shrink=.85)
    fig.savefig(out/f'{name}.png',dpi=150)
    plt.close(fig)


def plot_yawn(pair,out):
    fig,axes=plt.subplots(3,1,figsize=(12,9),sharex=True,constrained_layout=True)
    fig.suptitle('Yawn: rising pitch and changing pulse rate',fontsize=18)
    for (summary,d),label,color in zip(pair,['Reference','Procedural'],COLORS):
        env=d['envelope']/max(d['envelope'])
        axes[0].plot(d['t'],env,color=color,lw=1,label=label)
        peaks=np.array(summary['envelope_pulses_s'])
        axes[0].scatter(peaks,np.interp(peaks,d['t'],env),s=13,color=color)
        axes[1].plot(d['pitch'][:,0],d['pitch'][:,1],color=color,lw=1,label=label)
        axes[2].scatter((peaks[1:]+peaks[:-1])/2,1/np.diff(peaks),color=color,s=20,label=label)
    axes[0].set(ylabel='RMS / own peak',ylim=(0,1.1))
    axes[1].set(ylabel='Periodic pitch · Hz',ylim=(75,1200))
    axes[2].set(ylabel='Local pulse rate · Hz',ylim=(0,25),xlabel='Time · seconds',xlim=(0,3))
    for ax in axes: ax.grid(alpha=.2); ax.legend(frameon=False,loc='upper right')
    fig.savefig(out/'yawn-timing.png',dpi=150);plt.close(fig)


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--references',type=Path,default=Path('../device/firmware/assets'))
    parser.add_argument('--generated',type=Path,default=Path('output'))
    parser.add_argument('--out',type=Path,default=Path('output/analysis'))
    args=parser.parse_args();args.out.mkdir(parents=True,exist_ok=True)
    all_results={}
    for reference,mood in PAIRS.items():
        source=args.references/(reference+'.pcm');raw=source.read_bytes()
        x=np.frombuffer(raw,dtype='<i2').astype(float)/32768
        target=args.generated/(mood+'.wav')
        with wave.open(str(target)) as wav:
            assert (wav.getframerate(),wav.getnchannels(),wav.getsampwidth())==(FS,1,2)
            synth_bytes=wav.readframes(wav.getnframes())
        synth=np.frombuffer(synth_bytes,dtype='<i2').astype(float)/(32768*.35)
        results=[]
        for label,values in [('reference',x),('procedural',synth)]:
            summary,detail=analyze(values,reference.startswith('touch'))
            centers = {'startup_yawn':[.15,.55,1.4,2.4], 'startup_awake':[.3,.9], 'ready':[.15,.35,.65], 'startup_shaken':[.35,.65,1.53]}.get(reference,[])
            slices=[]
            for center in centers:
                k=round(center*FS)
                if k+1024>len(values): continue
                v=values[k-1024:k+1024]
                spectrum=abs(np.fft.rfft(v*np.hanning(2048),16384))
                frequencies=np.fft.rfftfreq(16384,1/FS)
                peaks,_=signal.find_peaks(spectrum,height=max(spectrum)*.05,distance=round(80/(FS/16384)))
                peaks=peaks[(frequencies[peaks]>=80)&(frequencies[peaks]<5000)]
                strongest=sorted(peaks,key=lambda p:spectrum[p],reverse=True)[:8]
                slices.append(dict(center_s=center,window_ms=2048/FS*1000,components=[dict(hz=float(frequencies[p]),relative_db=float(db(spectrum[p]/max(spectrum)))) for p in strongest]))
            summary['spectral_slices']=slices
            summary['source_path']=str((source if label=='reference' else target).resolve())
            summary['sha256']=hashlib.sha256(raw if label=='reference' else target.read_bytes()).hexdigest()
            results.append((summary,detail))
            with (args.out/f'{reference}-{label}-frames.csv').open('w') as file:
                writer=csv.writer(file);writer.writerow(['time_s','dominant_hz','energy_centroid_hz','energy_bandwidth_hz','active'])
                fr=detail['frames']
                writer.writerows(zip(fr['time'],fr['dominant'],fr['centroid'],fr['width'],fr['active']))
            if len(detail['pitch']):
                np.savetxt(args.out/f'{reference}-{label}-pitch.csv',detail['pitch'],delimiter=',',
                           header='time_s,periodic_pitch_hz,confidence,frame_rms',comments='')
        all_results[reference]={'reference':results[0][0],'procedural':results[1][0]}
        plot_pair(reference,results,args.out)
        if reference=='startup_yawn':
            plot_yawn(results,args.out)
        print(reference)
        for label,(s,_) in zip(['reference','procedural'],results):
            print(label,json.dumps(s,default=float))
    (args.out/'method.json').write_text(json.dumps(dict(sample_rate=FS,reference_format='s16le mono PCM',procedural_gain_removed=0.35,voice_stft_window=1024,touch_stft_window=128,fft_size=4096,pitch_frame_ms=512/(FS/4)*1000,pitch_hop_ms=55/(FS/4)*1000,pitch_cmnd_threshold=0.15,pulse_min_separation_ms=40,pulse_prominence_fraction=0.15,numpy_version=np.__version__,matplotlib_version=matplotlib.__version__),indent=2)+'\n')
    (args.out/'measurements.json').write_text(json.dumps(all_results,indent=2)+'\n')
    # Sanity checks with known signals: constant pitch and a frequency-modulated tone.
    t=np.arange(FS)/FS
    for hz in [220,880,1500]:
        track=periodic_pitch(.3*np.sin(2*np.pi*hz*t))
        valid=track[(track[:,0]>.1)&(track[:,0]<.9),1]
        assert abs(np.nanmedian(valid)-hz)/hz < .015,(hz,np.nanmedian(valid))
    phase=2*np.pi*700*t + (700*.04/8)*np.sin(2*np.pi*8*t)
    truth=700*(1+.04*np.cos(2*np.pi*8*t))
    track=periodic_pitch(.3*np.sin(phase)); keep=(track[:,0]>.1)&(track[:,0]<.9)
    assert np.nanmedian(abs(track[keep,1]-np.interp(track[keep,0],t,truth))) < 15
    print('Pitch sanity checks passed: 220/880/1500 Hz tones and 8 Hz warble.')


if __name__=='__main__':main()

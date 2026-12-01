// Shared Poppy OLED Character Stage & WebAudio Polyphonic Analyser (zero dependencies).
window.PoppyStage = (() => {
  let ctx = null;
  let analyser = null;
  let timeBuf = null;
  let activeVoices = 0;

  function ensureAudio() {
    if (!ctx) {
      const AC = window.AudioContext || window.webkitAudioContext;
      ctx = new AC();
      analyser = ctx.createAnalyser();
      analyser.fftSize = 512;
      analyser.smoothingTimeConstant = 0.65;
      analyser.connect(ctx.destination);
      timeBuf = new Float32Array(analyser.fftSize);
    }
    if (ctx.state === 'suspended') ctx.resume();
    return ctx;
  }

  function sampleLevel() {
    if (!analyser || activeVoices <= 0) return { rms: 0, wave: null };
    analyser.getFloatTimeDomainData(timeBuf);
    let sum = 0;
    for (let i = 0; i < timeBuf.length; i++) sum += timeBuf[i] * timeBuf[i];
    return { rms: Math.sqrt(sum / timeBuf.length), wave: timeBuf };
  }

  function mount(el, opts = {}) {
    if (!el) return null;
    el.innerHTML = `
      <div class="oled-top">
        <span class="oled-badge"><span class="oled-led" id="oled-led"></span><span id="oled-posture">${opts.posture || 'READY'}</span></span>
        <span class="oled-telemetry" id="oled-telemetry">${opts.telemetry || '48 kHz · no_std'}</span>
      </div>
      <div class="oled-face-wrap" id="oled-face-wrap">
        <div class="oled-face" id="oled-face">
          <div class="oled-eye" id="oled-eye-l"><span class="oled-pupil"></span></div>
          <div class="oled-eye" id="oled-eye-r"><span class="oled-pupil"></span></div>
        </div>
        <svg class="oled-mouth" viewBox="0 0 120 26" aria-hidden="true">
          <path id="oled-mouth-path" d="M 38 13 Q 60 15 82 13" />
        </svg>
      </div>
      <div class="oled-bottom">
        <span class="oled-caption" id="oled-caption">${opts.caption || 'Tap any keycap or press [1–9, Q–Y]'}</span>
        <span class="haptic-pill" id="oled-haptic" title="Haptic sync">HAPTIC</span>
      </div>
    `;

    const face = el.querySelector('#oled-face');
    const eyeL = el.querySelector('#oled-eye-l');
    const eyeR = el.querySelector('#oled-eye-r');
    const mouth = el.querySelector('#oled-mouth-path');
    const led = el.querySelector('#oled-led');
    const postureEl = el.querySelector('#oled-posture');
    const telemetryEl = el.querySelector('#oled-telemetry');
    const captionEl = el.querySelector('#oled-caption');
    const hapticEl = el.querySelector('#oled-haptic');

    let lookX = 0, lookY = 0, targetX = 0, targetY = 0;
    let blinkUntil = 0, nextBlink = performance.now() + 2600;
    let currentMood = '';
    let moodUntil = 0;

    window.addEventListener('pointermove', e => {
      const r = el.getBoundingClientRect();
      const cx = r.left + r.width * 0.5;
      const cy = r.top + r.height * 0.45;
      targetX = Math.max(-1, Math.min(1, (e.clientX - cx) / 280));
      targetY = Math.max(-1, Math.min(1, (e.clientY - cy) / 220));
    }, { passive: true });

    // Click Poppy's face directly for a playful blink/perk!
    el.querySelector('#oled-face-wrap').addEventListener('click', () => {
      blinkUntil = performance.now() + 140;
      if (opts.onPoke) opts.onPoke();
    });

    function tick(now) {
      lookX += (targetX - lookX) * 0.14;
      lookY += (targetY - lookY) * 0.14;

      if (now > nextBlink) {
        blinkUntil = now + 125;
        nextBlink = now + 2400 + Math.random() * 3100;
      }
      const blinking = now < blinkUntil;
      const mood = now < moodUntil ? currentMood : '';
      const { rms, wave } = sampleLevel();
      const energy = Math.min(1, rms * 11.5);

      led.classList.toggle('singing', energy > 0.03);

      let sx = 1 - 0.10 * energy;
      let sy = blinking ? 0.10 : (1 + 0.34 * energy);
      let rotL = 0, rotR = 0, lift = -3.5 * energy;

      if (mood === 'listen-perk' || mood === 'curious') {
        sy *= 1.14; rotL = -6; rotR = 6; lift -= 2;
      } else if (mood === 'warm-smile' || mood === 'happy') {
        sy *= 0.84; sx *= 1.12; lift -= 2;
      } else if (mood === 'gentle-wiggle' || mood === 'oops') {
        const w = Math.sin(now * 0.035) * 5;
        face.style.transform = `translate(${(lookX * 6 + w).toFixed(1)}px, ${(lookY * 4).toFixed(1)}px)`;
        rotL = -8; rotR = 8; sy *= 0.82;
      } else if (mood === 'nod') {
        lift += Math.sin(now * 0.025) * 3.5;
      } else if (mood === 'sleep' || mood === 'yawn') {
        sy = Math.min(sy, 0.22); sx = 1.08; lift += 3;
      }

      if (mood !== 'gentle-wiggle' && mood !== 'oops') {
        face.style.transform = `translate(${(lookX * 6).toFixed(1)}px, ${(lookY * 4 + lift).toFixed(1)}px)`;
      }

      eyeL.style.transform = `scale(${sx.toFixed(3)}, ${sy.toFixed(3)}) rotate(${rotL}deg)`;
      eyeR.style.transform = `scale(${sx.toFixed(3)}, ${sy.toFixed(3)}) rotate(${rotR}deg)`;
      el.dataset.mood = mood;

      // Live audio-driven oscilloscope / smile arc
      if (wave && energy > 0.02) {
        let d = '';
        const pts = 24;
        const step = Math.floor(wave.length / pts);
        for (let i = 0; i <= pts; i++) {
          const x = 22 + (i / pts) * 76;
          const envWin = Math.sin((i / pts) * Math.PI);
          const v = (wave[Math.min(wave.length - 1, i * step)] || 0) * 42 * envWin;
          const y = 13 + Math.max(-11, Math.min(11, v));
          d += (i === 0 ? `M ${x.toFixed(1)} ${y.toFixed(1)}` : ` L ${x.toFixed(1)} ${y.toFixed(1)}`);
        }
        mouth.setAttribute('d', d);
        mouth.style.opacity = '0.95';
      } else {
        const smile = (mood === 'warm-smile' || mood === 'happy') ? 20 : (mood === 'oops' ? 9 : 15);
        mouth.setAttribute('d', `M 42 13 Q 60 ${smile} 78 13`);
        mouth.style.opacity = '0.42';
      }

      requestAnimationFrame(tick);
    }
    requestAnimationFrame(tick);

    return {
      setCaption(t) { captionEl.textContent = t; },
      setPosture(p) { postureEl.textContent = p; },
      setTelemetry(t) { telemetryEl.textContent = t; },
      triggerMood(m, ms = 650) { currentMood = m; moodUntil = performance.now() + ms; },
      pulseHaptic() {
        hapticEl.classList.add('fire');
        setTimeout(() => hapticEl.classList.remove('fire'), 170);
      },
    };
  }

  async function playWav(arrayBufOrBytes, opts = {}) {
    const ac = ensureAudio();
    const raw = arrayBufOrBytes instanceof Uint8Array
      ? arrayBufOrBytes.buffer.slice(arrayBufOrBytes.byteOffset, arrayBufOrBytes.byteOffset + arrayBufOrBytes.byteLength)
      : arrayBufOrBytes.slice(0);
    const audioBuf = await ac.decodeAudioData(raw);
    const src = ac.createBufferSource();
    src.buffer = audioBuf;
    src.connect(analyser);

    activeVoices++;
    const startAt = ac.currentTime;
    const dur = audioBuf.duration;
    let ended = false;

    if (opts.stage && opts.mood) {
      opts.stage.triggerMood(opts.mood, Math.max(450, dur * 1000));
    }
    if (opts.stage && opts.haptic) {
      opts.stage.pulseHaptic();
    }

    function progressLoop() {
      if (ended) return;
      const elapsed = ac.currentTime - startAt;
      const u = dur > 0 ? Math.min(1, elapsed / dur) : 1;
      if (opts.onProgress) opts.onProgress(u, elapsed * 1000, dur * 1000);
      if (u < 1) requestAnimationFrame(progressLoop);
    }
    if (opts.onProgress) requestAnimationFrame(progressLoop);

    src.onended = () => {
      ended = true;
      activeVoices = Math.max(0, activeVoices - 1);
      if (opts.onProgress) opts.onProgress(1, dur * 1000, dur * 1000);
      if (opts.onEnded) opts.onEnded();
    };
    src.start();
    return { stop: () => { try { src.stop(); } catch (_) {} }, duration: dur };
  }

  function drawWaveSvg(svgEl, bytesOrBuf, playheadU = -1) {
    const u8 = bytesOrBuf instanceof Uint8Array ? bytesOrBuf : new Uint8Array(bytesOrBuf);
    if (u8.byteLength <= 44) return 0;
    const dv = new DataView(u8.buffer, u8.byteOffset, u8.byteLength);
    const samples = (u8.byteLength - 44) >> 1;
    const rate = dv.getUint32(24, true) || 48000;
    const cols = 148;
    const step = Math.max(1, Math.floor(samples / cols));
    let d = '';
    for (let x = 0; x < cols; x++) {
      let peak = 0;
      const base = 44 + x * step * 2;
      for (let j = 0; j < step && base + j * 2 + 1 < u8.byteLength; j += 2) {
        const v = Math.abs(dv.getInt16(base + j * 2, true)) / 32768;
        if (v > peak) peak = v;
      }
      const h = Math.max(0.8, Math.min(18.5, peak * 68));
      const px = (x / (cols - 1) * 320).toFixed(1);
      d += `M${px} ${(21 - h).toFixed(1)}V${(21 + h).toFixed(1)}`;
    }
    let head = '';
    if (playheadU >= 0 && playheadU < 1) {
      const hx = (playheadU * 320).toFixed(1);
      head = `<line x1="${hx}" y1="2" x2="${hx}" y2="40" class="wave-playhead"/>`;
    }
    svgEl.innerHTML = `<path d="${d}" class="wave-line"/>${head}`;
    return samples / rate;
  }

  // Interactive 2D XY pad binder
  function bindXY(el, state, onChange, onRelease) {
    if (!el) return null;
    const puck = el.querySelector('.xy-puck');
    const crossX = el.querySelector('.xy-cross-x');
    const crossY = el.querySelector('.xy-cross-y');

    function sync(x, y) {
      const px = Math.max(0, Math.min(1, x)) * 100;
      const py = (1 - Math.max(0, Math.min(1, y))) * 100;
      puck.style.left = `${px}%`;
      puck.style.top = `${py}%`;
      if (crossX) crossX.style.left = `${px}%`;
      if (crossY) crossY.style.top = `${py}%`;
    }

    let dragging = false;
    function updateFromEvent(ev) {
      const r = el.getBoundingClientRect();
      const x = Math.max(0, Math.min(1, (ev.clientX - r.left) / r.width));
      const y = Math.max(0, Math.min(1, 1 - (ev.clientY - r.top) / r.height));
      sync(x, y);
      onChange(x, y);
    }

    el.addEventListener('pointerdown', ev => {
      dragging = true;
      el.setPointerCapture(ev.pointerId);
      updateFromEvent(ev);
    });
    el.addEventListener('pointermove', ev => {
      if (dragging) updateFromEvent(ev);
    });
    el.addEventListener('pointerup', () => {
      if (!dragging) return;
      dragging = false;
      if (onRelease) onRelease();
    });

    sync(state.x ?? 0.5, state.y ?? 0.5);
    return { set: sync };
  }

  return { mount, playWav, drawWaveSvg, bindXY, ensureAudio };
})();

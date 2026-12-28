/* Procedural table sounds. No audio files. */

const MUTE_KEY = "coup.muted";

let ctx = null;
let master = null;
let muted = localStorage.getItem(MUTE_KEY) === "1";

function ensure() {
  if (ctx) return ctx;
  const AudioCtx = window.AudioContext || window.webkitAudioContext;
  if (!AudioCtx) return null;
  ctx = new AudioCtx();
  master = ctx.createGain();
  master.gain.value = muted ? 0 : 0.22;
  master.connect(ctx.destination);
  return ctx;
}

export function isMuted() {
  return muted;
}

export function setMuted(next) {
  muted = Boolean(next);
  localStorage.setItem(MUTE_KEY, muted ? "1" : "0");
  if (master) master.gain.value = muted ? 0 : 0.22;
}

export function unlockAudio() {
  const audio = ensure();
  if (audio && audio.state === "suspended") {
    audio.resume().catch(() => {});
  }
}

function envGain(duration, peak = 1) {
  const g = ctx.createGain();
  const now = ctx.currentTime;
  g.gain.setValueAtTime(0.0001, now);
  g.gain.exponentialRampToValueAtTime(peak, now + 0.012);
  g.gain.exponentialRampToValueAtTime(0.0001, now + duration);
  g.connect(master);
  return g;
}

function noiseBuffer(seconds) {
  const length = Math.floor(ctx.sampleRate * seconds);
  const buffer = ctx.createBuffer(1, length, ctx.sampleRate);
  const data = buffer.getChannelData(0);
  for (let i = 0; i < length; i++) data[i] = Math.random() * 2 - 1;
  return buffer;
}

function playNoise({ duration, peak, filterFreq, filterType = "bandpass", q = 1.2 }) {
  const src = ctx.createBufferSource();
  src.buffer = noiseBuffer(duration);
  const filter = ctx.createBiquadFilter();
  filter.type = filterType;
  filter.frequency.value = filterFreq;
  filter.Q.value = q;
  const gain = envGain(duration, peak);
  src.connect(filter);
  filter.connect(gain);
  src.start();
}

function playTone({ freq, duration, peak, type = "sine", slideTo }) {
  const osc = ctx.createOscillator();
  osc.type = type;
  const now = ctx.currentTime;
  osc.frequency.setValueAtTime(freq, now);
  if (slideTo) osc.frequency.exponentialRampToValueAtTime(slideTo, now + duration);
  const gain = envGain(duration, peak);
  osc.connect(gain);
  osc.start();
  osc.stop(now + duration + 0.02);
}

export function play(name) {
  if (muted) return;
  const audio = ensure();
  if (!audio) return;
  if (audio.state === "suspended") audio.resume().catch(() => {});

  switch (name) {
    case "flick":
      playNoise({ duration: 0.09, peak: 0.55, filterFreq: 2400, q: 0.8 });
      playTone({ freq: 920, duration: 0.05, peak: 0.12, type: "triangle", slideTo: 420 });
      break;
    case "deal":
      playNoise({ duration: 0.12, peak: 0.4, filterFreq: 1800, q: 0.7 });
      break;
    case "clink":
      playTone({ freq: 1860, duration: 0.18, peak: 0.28, type: "triangle" });
      playTone({ freq: 2480, duration: 0.12, peak: 0.16, type: "sine" });
      playNoise({ duration: 0.06, peak: 0.18, filterFreq: 4200, q: 2 });
      break;
    case "thump":
      playTone({ freq: 92, duration: 0.42, peak: 0.85, type: "sine", slideTo: 38 });
      playNoise({ duration: 0.18, peak: 0.35, filterFreq: 180, filterType: "lowpass", q: 0.7 });
      break;
    case "chime":
      playTone({ freq: 620, duration: 0.28, peak: 0.22, type: "sine" });
      playTone({ freq: 930, duration: 0.34, peak: 0.16, type: "triangle" });
      break;
    case "fanfare":
      [392, 494, 587, 784].forEach((freq, i) => {
        setTimeout(() => {
          if (!ctx || muted) return;
          playTone({ freq, duration: 0.38, peak: 0.22, type: "triangle" });
        }, i * 110);
      });
      break;
    case "click":
      playTone({ freq: 540, duration: 0.05, peak: 0.1, type: "square" });
      break;
    default:
      break;
  }
}

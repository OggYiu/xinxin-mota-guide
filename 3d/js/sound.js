/** Sounds, once the player has clicked somewhere: browsers keep quiet until then. */
const NAMES = ["sword", "crack", "squish", "splat", "bat", "bones", "groan", "fall", "hurt", "step", "key", "gem", "potion", "door", "gate", "stairs"];

export class Sound {
  on = true;
  #clips = new Map();

  constructor() {
    try { this.on = localStorage.getItem("tower-sound") !== "off"; } catch { /* private window */ }
  }

  /** Call it from a click. */
  start() {
    if (this.context) return this.context.resume();
    const Audio = window.AudioContext ?? window.webkitAudioContext;
    if (!Audio) return;
    this.context = new Audio();
    this.loud = this.context.createGain();
    this.loud.gain.value = this.on ? 1 : 0;
    this.loud.connect(this.context.destination);
    // a short echo, as between stone walls
    const long = 1.5, rate = this.context.sampleRate, hall = this.context.createBuffer(2, long * rate, rate);
    for (let c = 0; c < 2; c++) { const d = hall.getChannelData(c); for (let i = 0; i < d.length; i++) d[i] = (Math.random() * 2 - 1) * (1 - i / d.length) ** 3.2; }
    this.echo = this.context.createConvolver();
    this.echo.buffer = hall;
    const wet = this.context.createGain();
    wet.gain.value = 0.16;
    this.echo.connect(wet).connect(this.loud);
    for (const n of [...NAMES, "music"]) {
      fetch(new URL(`../audio/${n}.mp3`, import.meta.url)).then((r) => r.arrayBuffer()).then((b) => this.context.decodeAudioData(b)).then((clip) => { this.#clips.set(n, clip); if (n === "music") this.#music(); }).catch(() => { /* the game goes on without it */ });
    }
  }

  /** The music goes round without a gap: its end fades into its beginning. */
  #music() {
    const clip = this.#clips.get("music"), over = 4, level = 0.34;
    const play = (at) => {
      const s = this.context.createBufferSource(), g = this.context.createGain();
      s.buffer = clip;
      g.gain.setValueAtTime(0, at);
      g.gain.linearRampToValueAtTime(level, at + over);
      g.gain.setValueAtTime(level, at + clip.duration - over);
      g.gain.linearRampToValueAtTime(0, at + clip.duration);
      s.connect(g).connect(this.loud);
      s.start(at);
      s.onended = () => { s.disconnect(); g.disconnect(); };
      setTimeout(() => play(at + clip.duration - over), Math.max((at + clip.duration - over - this.context.currentTime - 2) * 1000, 0));
    };
    play(this.context.currentTime + 0.1);
  }

  play(name, { loud = 1, pitch = 1, vary = 0.08, wait = 0 } = {}) {
    const clip = this.#clips.get(name);
    if (!clip || !this.on) return;
    const s = this.context.createBufferSource(), g = this.context.createGain();
    s.buffer = clip;
    s.playbackRate.value = pitch * (1 + vary * (Math.random() * 2 - 1));
    g.gain.value = loud;
    s.connect(g);
    g.connect(this.loud);
    g.connect(this.echo);
    s.start(this.context.currentTime + wait);
    s.onended = () => { s.disconnect(); g.disconnect(); };
  }

  toggle() {
    this.on = !this.on;
    try { localStorage.setItem("tower-sound", this.on ? "on" : "off"); } catch { /* private window */ }
    if (this.context) this.loud.gain.setTargetAtTime(this.on ? 1 : 0, this.context.currentTime, 0.05);
    return this.on;
  }
}

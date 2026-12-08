const COMBAT_SOUND = Object.freeze({ HIT: "hit", CRITICAL: "critical", MISS: "miss", SKILL: "skill", WARNING: "warning", TEAM: "team" });

class CombatAudio {
  enabled = true;
  context;
  output;
  noise;

  unlock() {
    const Audio = window.AudioContext ?? window.webkitAudioContext;
    if (!Audio || !this.enabled) return;
    if (!this.context) {
      this.context = new Audio();
      this.output = this.context.createGain();
      this.output.gain.value = .55;
      this.output.connect(this.context.destination);
      this.noise = this.context.createBuffer(1, Math.ceil(this.context.sampleRate * .16), this.context.sampleRate);
      const samples = this.noise.getChannelData(0);
      for (let i = 0; i < samples.length; i += 1) samples[i] = Math.random() * 2 - 1;
    }
    if (this.context.state === "suspended") this.context.resume().catch(() => {});
  }

  toggle() {
    this.enabled = !this.enabled;
    if (this.output) this.output.gain.value = this.enabled ? .55 : 0;
    if (this.enabled) this.unlock();
  }

  envelope(source, time, duration, volume) {
    const gain = this.context.createGain();
    gain.gain.setValueAtTime(.001, time);
    gain.gain.exponentialRampToValueAtTime(volume, time + .008);
    gain.gain.exponentialRampToValueAtTime(.001, time + duration);
    source.connect(gain).connect(this.output);
    return () => gain.disconnect();
  }

  tone(time, duration, first, last, volume, type = "sine") {
    const voice = this.context.createOscillator();
    voice.type = type;
    voice.frequency.setValueAtTime(first, time);
    voice.frequency.exponentialRampToValueAtTime(last, time + duration);
    voice.onended = this.envelope(voice, time, duration, volume);
    voice.start(time);
    voice.stop(time + duration);
  }

  air(time, duration, frequency, volume) {
    const voice = this.context.createBufferSource();
    voice.buffer = this.noise;
    const filter = this.context.createBiquadFilter();
    filter.type = "bandpass";
    filter.frequency.setValueAtTime(frequency, time);
    filter.frequency.exponentialRampToValueAtTime(frequency * .45, time + duration);
    voice.connect(filter);
    const release = this.envelope(filter, time, duration, volume);
    voice.onended = () => { filter.disconnect(); release(); };
    voice.start(time);
    voice.stop(time + duration);
  }

  play(sound) {
    if (!this.enabled || this.context?.state !== "running") return;
    const time = this.context.currentTime;
    if (sound === COMBAT_SOUND.TEAM) {
      if (time < (this.lastTeamAt ?? -Infinity) + .08) return;
      this.lastTeamAt = time;
    }
    switch (sound) {
      case COMBAT_SOUND.TEAM:
        this.tone(time, .13, 196, 65, .22, "triangle");
        this.air(time, .10, 2800, .20);
        this.tone(time + .025, .16, 660, 880, .12);
        this.tone(time + .085, .19, 990, 1320, .09);
        break;
      case COMBAT_SOUND.HIT:
        this.tone(time, .115, 138, 51, .28, "triangle");
        this.air(time, .083, 1500, .25);
        break;
      case COMBAT_SOUND.CRITICAL:
        this.tone(time, .12, 174, 57, .27, "triangle");
        this.tone(time, .16, 790, 510, .13, "triangle");
        this.air(time, .09, 2200, .23);
        break;
      case COMBAT_SOUND.MISS:
        this.air(time, .12, 1600, .16);
        break;
      case COMBAT_SOUND.SKILL:
        this.tone(time, .14, 215, 435, .13, "triangle");
        this.tone(time + .045, .16, 330, 660, .085);
        break;
      case COMBAT_SOUND.WARNING:
        this.tone(time, .13, 175, 113, .12, "triangle");
        this.tone(time + .16, .14, 175, 103, .10, "triangle");
        break;
    }
  }
}

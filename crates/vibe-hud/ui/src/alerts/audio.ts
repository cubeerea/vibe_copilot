// ALRT-04: Web Audio API chime system
// AudioContext is created lazily after user gesture to avoid NotAllowedError.
// Call initAudio() in the tray-click / window-show handler.
// Chimes are generated via OscillatorNode — no asset file fetch needed,
// avoids Tauri asset protocol path issues in production DMG bundle
// (see research open question 4).

let _ctx: AudioContext | null = null;

export function initAudio(): void {
  if (typeof AudioContext !== 'undefined' && !_ctx) {
    _ctx = new AudioContext();
  }
}

/**
 * Reset the AudioContext singleton.
 * ONLY for use in tests — call in beforeEach to prevent _ctx state from leaking
 * across test cases. Do NOT call in production code.
 */
export function resetAudioContext(): void {
  _ctx = null;
}

export async function playChime(type: 'amber' | 'red', muted: boolean): Promise<void> {
  if (muted) return;
  if (!_ctx) return; // Not initialized — user hasn't interacted yet

  const oscillator = _ctx.createOscillator();
  const gain = _ctx.createGain();

  oscillator.connect(gain);
  gain.connect(_ctx.destination);

  // amber: softer 440Hz chime; red: sharper 880Hz tone
  oscillator.frequency.value = type === 'amber' ? 440 : 880;
  oscillator.type = type === 'amber' ? 'sine' : 'triangle';

  gain.gain.setValueAtTime(0.3, _ctx.currentTime);
  gain.gain.exponentialRampToValueAtTime(0.001, _ctx.currentTime + 0.5);

  oscillator.start(_ctx.currentTime);
  oscillator.stop(_ctx.currentTime + 0.5);
}

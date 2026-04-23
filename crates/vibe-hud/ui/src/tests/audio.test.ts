import { describe, it, expect, vi, beforeEach } from 'vitest';

// Mock Web Audio API before importing audio.ts
const mockStop = vi.fn();
const mockStart = vi.fn();
const mockConnect = vi.fn();
const mockSetValueAtTime = vi.fn();
const mockExponentialRamp = vi.fn();
const mockCreateOscillator = vi.fn(() => ({
  connect: mockConnect,
  frequency: { value: 0 },
  type: 'sine',
  start: mockStart,
  stop: mockStop,
}));
const mockCreateGain = vi.fn(() => ({
  connect: mockConnect,
  gain: {
    setValueAtTime: mockSetValueAtTime,
    exponentialRampToValueAtTime: mockExponentialRamp,
  },
}));

vi.stubGlobal('AudioContext', vi.fn(() => ({
  createOscillator: mockCreateOscillator,
  createGain: mockCreateGain,
  destination: {},
  currentTime: 0,
})));

// Import after stubGlobal so audio.ts picks up the mock AudioContext
import { initAudio, playChime, resetAudioContext } from '../alerts/audio';

describe('audio', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    // Reset _ctx singleton so each test starts with a clean slate.
    // Without this, tests share _ctx state: if test A calls initAudio() and test B
    // runs after, B's "muted" guard test would pass vacuously (_ctx already set from A)
    // or fail spuriously (mock calls accumulate from A into B).
    resetAudioContext();
  });

  it('playChime amber calls oscillator start when not muted (ALRT-04)', async () => {
    initAudio(); // Populate _ctx with mock AudioContext
    await playChime('amber', false);
    expect(mockStart).toHaveBeenCalled();
  });

  it('playChime red calls oscillator start (ALRT-04)', async () => {
    initAudio();
    await playChime('red', false);
    expect(mockStart).toHaveBeenCalled();
  });

  it('playChime does not call oscillator when muted (ALRT-05)', async () => {
    // initAudio() IS called here — _ctx is set — so the muted guard is what stops the chime,
    // not the null _ctx guard. This gives real coverage of ALRT-05.
    initAudio();
    await playChime('amber', true);
    expect(mockStart).not.toHaveBeenCalled();
  });
});

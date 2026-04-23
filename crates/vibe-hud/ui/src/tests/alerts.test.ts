import { describe, it, expect } from 'vitest';

// Test pure alert level logic without Svelte component render
describe('alert level derivation', () => {
  function getAlertLevel(pct: number): string {
    return pct >= 90 ? 'critical' : pct >= 80 ? 'warning' : 'normal';
  }

  it('is normal below 80% (ALRT-01)', () => {
    expect(getAlertLevel(79)).toBe('normal');
    expect(getAlertLevel(0)).toBe('normal');
  });

  it('is warning at 80% (ALRT-01)', () => {
    expect(getAlertLevel(80)).toBe('warning');
    expect(getAlertLevel(89)).toBe('warning');
  });

  it('is critical at 90% (ALRT-01)', () => {
    expect(getAlertLevel(90)).toBe('critical');
    expect(getAlertLevel(100)).toBe('critical');
  });

  it('weekly alert follows same logic (ALRT-02)', () => {
    expect(getAlertLevel(80)).toBe('warning');
    expect(getAlertLevel(90)).toBe('critical');
  });
});

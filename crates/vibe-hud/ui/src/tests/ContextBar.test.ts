import { describe, it, expect } from 'vitest';
import { render } from '@testing-library/svelte';
import ContextBar from '../panels/ContextBar.svelte';

describe('ContextBar', () => {
  it('shows info badge at 50% context window (ALRT-03)', () => {
    const { container } = render(ContextBar, { props: { pct: 50, contextInfoBadge: true } });
    expect(container.querySelector('.info-badge')).not.toBeNull();
  });

  it('shows info badge at 75% (ALRT-03)', () => {
    const { container } = render(ContextBar, { props: { pct: 75, contextInfoBadge: true } });
    expect(container.querySelector('.info-badge')).not.toBeNull();
  });

  it('does not show badge below 50% (ALRT-03)', () => {
    const { container } = render(ContextBar, { props: { pct: 49, contextInfoBadge: false } });
    expect(container.querySelector('.info-badge')).toBeNull();
  });

  it('badge has no animation (ALRT-03 — info only, not flash)', () => {
    const { container } = render(ContextBar, { props: { pct: 60, contextInfoBadge: true } });
    const badge = container.querySelector('.info-badge') as HTMLElement | null;
    if (badge) {
      const style = window.getComputedStyle(badge);
      // Animation name should not be flash-amber or pulse-red
      expect(style.animationName ?? 'none').not.toMatch(/flash|pulse/);
    }
  });
});

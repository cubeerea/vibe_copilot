import { describe, it, expect, vi } from 'vitest';
import { render } from '@testing-library/svelte';

// Mock @tauri-apps/plugin-store
vi.mock('@tauri-apps/plugin-store', () => ({
  LazyStore: vi.fn().mockImplementation(() => ({
    get: vi.fn().mockResolvedValue(false),
  })),
}));

// Mock store.svelte.ts — Vitest cannot run Svelte 5 runes in JSDOM without svelte plugin
vi.mock('../store.svelte', () => ({
  appStore: {
    snapshot: null,
    sessionPct: 75,
    weeklyPct: 30,
    contextPct: 45,
    tokensPm: 500,
    costUsd: null,
    currentPhaseId: null,
    contextInfoBadge: false,
    alertLevel: 'normal',
    weeklyAlertLevel: 'normal',
    muted: false,
  },
}));

import SessionBar from '../panels/SessionBar.svelte';
import PhaseLabel from '../panels/PhaseLabel.svelte';

describe('SessionBar', () => {
  it('shows usage percentage (HUD-04)', async () => {
    const { getByText } = render(SessionBar, { props: { pct: 75 } });
    expect(getByText('75%')).toBeTruthy();
  });

  it('shows dash when pct is null (HUD-04)', async () => {
    const { getByText } = render(SessionBar, { props: { pct: null } });
    expect(getByText('–')).toBeTruthy();
  });
});

describe('PhaseLabel', () => {
  it('shows "No active phase" when phaseName is null (HUD-04)', () => {
    const { getByText } = render(PhaseLabel, { props: { phaseId: null, phaseName: null } });
    expect(getByText('No active phase')).toBeTruthy();
  });

  it('shows phase name when set (HUD-04)', () => {
    const { getByText } = render(PhaseLabel, {
      props: { phaseId: 'auth-jwt', phaseName: 'Add JWT validation' }
    });
    expect(getByText('Add JWT validation')).toBeTruthy();
  });
});

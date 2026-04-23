import type { SessionSnapshot } from './types';
import { LazyStore } from '@tauri-apps/plugin-store';

// Global reactive snapshot — updated by Channel API (Plan 02)
export let snapshot = $state<SessionSnapshot | null>(null);

export const sessionPct = $derived(snapshot?.metrics.session_usage_pct ?? 0);
export const weeklyPct = $derived(snapshot?.metrics.weekly_rate_limit_pct ?? 0);
export const contextPct = $derived(snapshot?.metrics.context_window_pct ?? 0);
export const tokensPm = $derived(snapshot?.metrics.tokens_per_min ?? 0);
export const costUsd = $derived(snapshot?.metrics.cost_usd ?? null);
export const currentPhaseId = $derived(snapshot?.metrics.current_phase_id ?? null);

export const alertLevel = $derived(
  sessionPct >= 90 ? 'critical' :
  sessionPct >= 80 ? 'warning' : 'normal'
);

export const weeklyAlertLevel = $derived(
  weeklyPct >= 90 ? 'critical' :
  weeklyPct >= 80 ? 'warning' : 'normal'
);

export const contextInfoBadge = $derived(contextPct >= 50);

// ALRT-05: Mute state — persisted to store
export let muted = $state(false);

const _store = new LazyStore('settings.json');
_store.get<boolean>('muted').then((v) => { if (v !== null) muted = v; });

export async function setMuted(value: boolean): Promise<void> {
  muted = value;
  await _store.set('muted', value);
  await _store.save();
}

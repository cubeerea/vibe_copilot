import type { SessionSnapshot } from './types';
import { LazyStore } from '@tauri-apps/plugin-store';

class AppStore {
  snapshot = $state<SessionSnapshot | null>(null);
  muted = $state(false);

  sessionPct = $derived.by(() => this.snapshot?.metrics.session_usage_pct ?? 0);
  weeklyPct = $derived.by(() => this.snapshot?.metrics.weekly_rate_limit_pct ?? 0);
  contextPct = $derived.by(() => this.snapshot?.metrics.context_window_pct ?? 0);
  tokensPm = $derived.by(() => this.snapshot?.metrics.tokens_per_min ?? 0);
  costUsd = $derived.by(() => this.snapshot?.metrics.cost_usd ?? null);
  currentPhaseId = $derived.by(() => this.snapshot?.metrics.current_phase_id ?? null);

  alertLevel = $derived.by(() =>
    this.sessionPct >= 90 ? 'critical' :
    this.sessionPct >= 80 ? 'warning' : 'normal'
  );

  weeklyAlertLevel = $derived.by(() =>
    this.weeklyPct >= 90 ? 'critical' :
    this.weeklyPct >= 80 ? 'warning' : 'normal'
  );

  contextInfoBadge = $derived.by(() => this.contextPct >= 50);

  async setMuted(value: boolean): Promise<void> {
    this.muted = value;
    const lazyStore = new LazyStore('settings.json');
    await lazyStore.set('muted', value);
    await lazyStore.save();
  }
}

export const appStore = new AppStore();

// Restore persisted mute state on startup
const _persistStore = new LazyStore('settings.json');
_persistStore.get<boolean>('muted').then((v) => { if (v != null) appStore.muted = v; });

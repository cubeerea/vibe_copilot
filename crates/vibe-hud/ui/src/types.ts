// Mirror of vibe-core SessionSnapshot for frontend use
export interface Metrics {
  session_usage_pct: number | null;
  weekly_rate_limit_pct: number | null;
  context_window_pct: number;
  context_window_size: number;
  tokens_per_min: number;
  active_tool: ActiveTool | null;
  active_agent: string | null;
  active_tool_calls: number;
  current_phase_id: string | null;
  current_phase_name: string | null;
  cost_usd: number | null;
}

export interface ActiveTool {
  name: string;
  tool_use_id: string;
  started_at_ms: number;
}

export interface SessionSnapshot {
  session_id: string;
  t_ms: number;
  model: string | null;
  transcript_path: string | null;
  metrics: Metrics;
  counters: { hooks_received: number; transcript_entries_parsed: number };
}

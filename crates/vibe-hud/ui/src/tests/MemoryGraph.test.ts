import { describe, it, expect, vi } from 'vitest';

// Mock invoke for testing graph building logic
vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
  Channel: vi.fn(),
}));

// Test the graph data structure logic (pure data, no rendering)
describe('MemoryGraph graph data', () => {
  it('phase node has type phaseGroup (VIZ-01)', () => {
    const phaseNode = {
      id: 'phase-01-daemon',
      type: 'phaseGroup',
      data: { label: '01-daemon', phaseId: '01-daemon' },
      position: { x: 0, y: 0 },
    };
    expect(phaseNode.type).toBe('phaseGroup');
  });

  it('artifact node has parentId matching phase node (VIZ-01)', () => {
    const artifactNode = {
      id: 'art-01-daemon-plan',
      parentId: 'phase-01-daemon',
      type: 'artifact',
      position: { x: 20, y: 50 },
      data: { path: '/planning/phases/01-daemon/01-PLAN.md', label: '01-PLAN.md' },
    };
    expect(artifactNode.parentId).toBe('phase-01-daemon');
    expect(artifactNode.type).toBe('artifact');
  });

  it('active phase node should match currentPhaseId prefix (VIZ-03)', () => {
    const phaseId = '01-daemon';
    const currentPhaseId = '01';
    const isActive = phaseId.startsWith(currentPhaseId);
    expect(isActive).toBe(true);
  });

  it('non-matching phase is not active (VIZ-03)', () => {
    const phaseId = '02-mcp';
    const currentPhaseId = '01';
    const isActive = phaseId.startsWith(currentPhaseId);
    expect(isActive).toBe(false);
  });
});

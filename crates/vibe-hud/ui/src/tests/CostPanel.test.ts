import { describe, it, expect, vi } from 'vitest';
import { render } from '@testing-library/svelte';
import CostPanel from '../panels/CostPanel.svelte';

describe('CostPanel', () => {
  it('is not rendered when visible is false (HUD-05)', () => {
    const { container } = render(CostPanel, { props: { costUsd: 1.23, visible: false } });
    expect(container.querySelector('.cost-panel')).toBeNull();
  });

  it('shows formatted cost when visible (HUD-05)', () => {
    const { getByText } = render(CostPanel, { props: { costUsd: 1.23, visible: true } });
    expect(getByText('$1.23')).toBeTruthy();
  });

  it('shows $0.00 when cost_usd is null (HUD-05)', () => {
    const { getByText } = render(CostPanel, { props: { costUsd: null, visible: true } });
    expect(getByText('$0.00')).toBeTruthy();
  });
});

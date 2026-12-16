import { render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { DraftProvider, useDraftGuard } from './draftContext';

// Module level, so React sees the same component types on every render of the test.
let renders = 0;
function Consumer() {
  useDraftGuard();
  renders += 1;
  return null;
}
// One element instance: a re-render of Host hands the provider the very same child.
const content = <Consumer />;
function Host() {
  return <DraftProvider>{content}</DraftProvider>;
}

describe('the draft registry', () => {
  // A parent re-render with nothing new in the drafts must not re-render every field that reads them.
  it('keeps its consumers still when the provider re-renders without a change', () => {
    const { rerender } = render(<Host />);
    const before = renders;
    rerender(<Host />);
    expect(renders).toBe(before);
  });
});

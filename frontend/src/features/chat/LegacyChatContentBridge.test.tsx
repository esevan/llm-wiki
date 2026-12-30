import { act, render, screen } from '@testing-library/react';
import { expect, it } from 'vitest';
import { LegacyChatContentBridge } from './LegacyChatContentBridge';

it('renders completed legacy answers through the shared renderer and retires them on target navigation', async () => {
  render(<div id="chat-log"><LegacyChatContentBridge /></div>);
  const log = document.getElementById('chat-log')!;
  const host = document.createElement('div');
  log.append(host);
  await act(async () => {
    window.dispatchEvent(new CustomEvent('llm-wiki:chat-answer-render', { detail: { host, markdown: '# Legacy **answer**\n\n```svg\n<svg viewBox="0 0 1 1"><rect width="1" height="1"/></svg>\n```' } }));
  });
  expect(screen.getByRole('heading', { name: 'Legacy answer' })).toBeVisible();
  expect(screen.getByRole('img', { name: 'SVG diagram' })).toBeVisible();
  await act(async () => { host.remove(); });
  expect(screen.queryByRole('heading', { name: 'Legacy answer' })).toBeNull();
});

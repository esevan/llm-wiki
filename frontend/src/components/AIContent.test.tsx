import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, expect, it, vi } from 'vitest';
import mermaid from 'mermaid';
import { AIContent } from './AIContent';
import aiContentCss from './AIContent.css?raw';
import { diagramPreviewWidth, diagramDimensions } from '../features/search/diagramSource';
import { SessionAnswer } from '../features/workbench/SessionAnswer';

vi.mock('mermaid', () => ({ default: {
  initialize: vi.fn(),
  render: vi.fn().mockResolvedValue({ svg: '<svg xmlns="http://www.w3.org/2000/svg"><text>Start to finish</text><path d="M0 0L1 1"/></svg>' }),
} }));

const mermaidFence = '```mermaid\nflowchart LR\nA-->B\n```';
const svgSource = '<svg viewBox="0 0 50 50" width="50" height="50"><rect width="50" height="50" fill="red" onclick="alert(1)"/><script>alert(1)</script></svg>';
beforeEach(() => {
  vi.mocked(mermaid.render).mockClear();
  document.documentElement.lang = 'en';
});

it('renders the same safe Markdown, table, ordinary code, Mermaid and SVG in a shared AI answer', async () => {
  render(<AIContent>{'# Design\n\n**Goal** with `inline`.\n\n| A | B |\n|---|---|\n| one | two |\n\n```text\nplain code\n```\n\n' + mermaidFence + '\n\n```svg\n' + svgSource + '\n```\n\n<script>evil()</script>\n\n![Remote](https://evil.test/image.png)'}</AIContent>);
  expect(screen.getByRole('heading', { name: 'Design' })).toBeVisible();
  expect(screen.getByText('Goal').tagName).toBe('STRONG');
  expect(screen.getByRole('table')).toBeVisible();
  expect(screen.getByText('plain code').tagName).toBe('CODE');
  await screen.findByText('Start to finish');
  const image = screen.getByRole('img', { name: 'SVG diagram' });
  const svg = decodeURIComponent(image.getAttribute('src')!.split(',')[1]);
  expect(svg).toContain('<rect');
  expect(svg).not.toMatch(/onclick|script/);
  expect(document.querySelector('script,img[src^="https:"]')).toBeNull();
  expect(screen.getAllByRole('button', { name: /Enlarge diagram/ })).toHaveLength(2);
});

it('renders a complete raw SVG block, ignores unrelated HTML and exposes invalid SVG as escaped source', () => {
  render(<AIContent>{svgSource + '\n\n<iframe src="https://evil.test"></iframe>\n\n```svg\n<svg><invalid></svg>\n```'}</AIContent>);
  expect(screen.getByRole('img', { name: 'SVG diagram' })).toBeVisible();
  expect(document.querySelector('iframe,script')).toBeNull();
  expect(screen.getByText('Could not render diagram')).toBeVisible();
  expect(screen.getByText('<svg><invalid></svg>')).toBeInTheDocument();
});

it('enlarges and dismisses an SVG or Mermaid preview without changing the answer; restores focus', async () => {
  render(<AIContent>{mermaidFence + '\n\n```svg\n' + svgSource + '\n```'}</AIContent>);
  await screen.findByText('Start to finish');
  for (const opener of screen.getAllByRole('button', { name: /Enlarge diagram/ })) {
    opener.focus();
    fireEvent.click(opener);
    const dialog = screen.getByRole('dialog');
    expect(dialog).toBeVisible();
    expect(screen.getByRole('button', { name: /Close diagram/ })).toHaveFocus();
    fireEvent.keyDown(dialog, { key: 'Escape' });
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(opener).toHaveFocus();
  }
  const opener = screen.getAllByRole('button', { name: /Enlarge diagram/ })[1];
  fireEvent.click(opener);
  const dialog = screen.getByRole('dialog');
  fireEvent.click(dialog.querySelector('img')!);
  expect(screen.queryByRole('dialog')).toBeNull();
});

it('retains the Mermaid DOM across irrelevant rerenders and translates controls without reparsing', async () => {
  const result = render(<AIContent>{mermaidFence}</AIContent>);
  await screen.findByText('Start to finish');
  const svg = document.querySelector('.vault-diagram-scroll svg');
  result.rerender(<AIContent>{mermaidFence}</AIContent>);
  await act(async () => { document.documentElement.lang = 'ko'; });
  await screen.findByRole('button', { name: /다이어그램 확대/ });
  expect(document.querySelector('.vault-diagram-scroll svg')).toBe(svg);
  expect(mermaid.render).toHaveBeenCalledTimes(1);
});

it('keeps streaming session text inert and renders diagrams only after the final answer arrives', async () => {
  const result = render(<SessionAnswer text={mermaidFence} streaming successful={false}/>);
  expect(mermaid.render).not.toHaveBeenCalled();
  expect(document.querySelector('.task-session-stream-text')).toHaveTextContent('flowchart LR');
  result.rerender(<SessionAnswer text={mermaidFence} streaming={false} successful/>);
  await screen.findByText('Start to finish');
  expect(document.querySelector('.task-session-markdown')).toBeVisible();
  expect(mermaid.render).toHaveBeenCalledTimes(1);
});

it('bounds wide and tall diagram previews without upscaling small diagrams',()=>{
 expect(diagramPreviewWidth('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 2400 600"/>')).toBe(584);
 expect(diagramPreviewWidth('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 2000"/>')).toBe(74);
 expect(diagramPreviewWidth('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 80"/>')).toBe(224);
});

it('uses normal-weight prose rather than inheriting a heavy parent and preserves emphasis', () => {
  const style = document.createElement('style');
  style.textContent = aiContentCss;
  document.head.append(style);
  try {
    const { container } = render(<div style={{fontWeight: 650}}><AIContent>{'# Heading\n\nOrdinary prose **bold emphasis**.\n\n- List item'}</AIContent></div>);
    expect(getComputedStyle(container.querySelector('.ai-content')!).fontWeight).toBe('400');
    expect(getComputedStyle(screen.getByRole('heading', {name:'Heading'})).fontWeight).toBe('700');
    expect(getComputedStyle(screen.getByText('bold emphasis')).fontWeight).toBe('700');
  } finally { style.remove(); }
});


it('sizes the enlarged Mermaid and SVG by viewBox rather than responsive image intrinsic width', async () => {
  const responsiveSvg = '<svg xmlns="http://www.w3.org/2000/svg" width="100%" viewBox="-50 -10 850 495"><text>Sequence evidence</text></svg>';
  vi.mocked(mermaid.render).mockResolvedValueOnce({ svg: responsiveSvg, diagramType: 'sequence' });
  render(<AIContent>{'```mermaid\nsequenceDiagram\nA->>B: Hello\n```\n\n```svg\n<svg viewBox="0 0 100 800"><rect width="100" height="800"/></svg>\n```'}</AIContent>);
  await screen.findByText('Sequence evidence');
  const openers = screen.getAllByRole('button', { name: /Enlarge diagram/ });
  for (const [index, ratio] of [850 / 495, 100 / 800].entries()) {
    fireEvent.click(openers[index]);
    const dialog = screen.getByRole('dialog');
    const img = dialog.querySelector('img')!;
    expect(Number(img.style.getPropertyValue('--diagram-ratio'))).toBeCloseTo(ratio);
    expect(img).toHaveAttribute('data-diagram-sized', 'true');
    fireEvent.click(img);
  }
  expect(aiContentCss).toContain('calc((100dvh - 112px) * var(--diagram-ratio))');
  expect(diagramDimensions(responsiveSvg)).toEqual({width:850,height:495});
  expect(diagramDimensions('<svg xmlns="http://www.w3.org/2000/svg" width="340px" height="180px"/>')).toEqual({width:340,height:180});
  expect(diagramDimensions('<svg xmlns="http://www.w3.org/2000/svg" width="100%" height="100%"/>')).toBeNull();
});

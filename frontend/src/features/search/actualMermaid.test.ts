import { expect, it } from 'vitest';
import mermaid from 'mermaid';
import { sanitizeDiagram } from './diagramSecurity';

it('renders a real Mermaid flowchart and retains its labels and geometry at the SVG boundary', async () => {
  // jsdom has no SVG layout engine; supply deterministic geometry only.
  Object.defineProperties(SVGElement.prototype, {
    getBBox: { configurable: true, value: () => ({ x: 0, y: 0, width: 80, height: 30 }) },
    getComputedTextLength: { configurable: true, value: () => 80 },
    getTotalLength: { configurable: true, value: () => 50 },
  });
  mermaid.initialize({ startOnLoad: false, securityLevel: 'strict', htmlLabels: false, flowchart: { htmlLabels: false } });
  const result = await mermaid.render('vault-diagram-native', 'flowchart LR\nA[Input data] --> B[결과 보고서]');
  const safe = sanitizeDiagram(result.svg);
  const svgDocument = new DOMParser().parseFromString(safe, 'image/svg+xml');
  const labels = [...svgDocument.querySelectorAll('text')].map(node => node.textContent);
  expect(labels).toContain('Input data');
  expect(labels).toContain('결과 보고서');
  expect(safe).toContain('<path');
  expect(safe).toContain('<style');
  expect(safe).not.toMatch(/<foreignObject|<script|<image|onclick|javascript:/);
});

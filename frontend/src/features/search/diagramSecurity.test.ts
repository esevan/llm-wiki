import { expect, it } from 'vitest';
import { safeDiagramSource, sanitizeDiagram, sanitizeStandaloneSvg } from './diagramSecurity';
it('rejects note-controlled configuration, remote resources and oversized diagrams',()=>{
  expect(safeDiagramSource('flowchart LR\n A-->B')).toBe(true);
  for(const source of ['%%{init: {securityLevel: "loose"}}%%\nflowchart LR\nA-->B','---\nconfig: {}\n---\nflowchart LR\nA-->B','flowchart LR\nA["url(https://example.com)"]','x'.repeat(50001)])expect(safeDiagramSource(source)).toBe(false);
});
it('retains SVG geometry but strips active elements, handlers and linked resources',()=>{
  const safe=sanitizeDiagram('<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script><foreignObject><div>HTML</div></foreignObject><image href="https://evil.test/a.png"/><a href="javascript:alert(1)"><text>click</text></a><rect x="1" width="10" onload="alert(1)"/><animate attributeName="href"/></svg>');
  expect(safe).toContain('<rect');
  expect(safe).not.toMatch(/script|foreignObject|image|javascript:|onload|animate|https:\/\/evil/);
});


it('rejects malformed, oversized, entity-bearing and overdeep SVG before rendering', () => {
  const wrap = (body: string) => '<svg xmlns="http://www.w3.org/2000/svg">' + body + '</svg>';
  for (const source of [
    '<svg><rect></svg>', '<svg xmlns="http://evil.test"><rect/></svg>',
    '<!DOCTYPE svg [<!ENTITY x SYSTEM "file:///private">]>' + wrap('<text>&x;</text>'),
    wrap('x'.repeat(250001)), wrap('<g>'.repeat(65) + '</g>'.repeat(65)),
    wrap('<circle/>'.repeat(6001)),
  ]) expect(sanitizeStandaloneSvg(source)).toBe('');
});

it('allows static geometry, gradients and labels but removes executable elements and unsafe resource attributes', () => {
  const source = '<svg viewBox="0 0 300 100" width="300" height="100"><defs><linearGradient id="gradient"><stop offset="0" stop-color="#fff"/></linearGradient></defs><rect width="200" fill="url(#gradient)" onload="alert(1)" style="stroke:#333;position:fixed;fill:url(https://evil.test/a);opacity:.8"/><text>Architecture</text><style>@import url(https://evil.test/css);</style><script>alert(1)</script><foreignObject><p>HTML</p></foreignObject><image href="https://evil.test/a.png"/><a href="javascript:alert(1)"><text>Unsafe link</text></a><animate attributeName="href"/><use href="#gradient"/><circle fill="url(//evil.test/a)" stroke="url(\\65vil.test/a)" cx="10" r="1"/></svg>';
  const svg = sanitizeStandaloneSvg(source);
  expect(svg).toContain('Architecture');
  expect(svg).toContain('linearGradient');
  expect(svg).toContain('viewBox="0 0 300 100"');
  expect(svg).toContain('fill="url(#gradient)"');
  expect(svg).toContain('stroke:#333');
  expect(svg).not.toMatch(/<style|<script|foreignObject|<image|<a\b|onload|<animate|<use|evil\.test|position:fixed|javascript|\\65/i);
});

it('does not let Mermaid stylesheet selectors or declarations escape the diagram', () => {
  const source = '<svg xmlns="http://www.w3.org/2000/svg" id="vault-diagram-r1"><style>#vault-diagram-r1 .node{fill:blue;stroke:#333}body{display:none}#vault-diagram-r1 + div{display:none}#vault-diagram-r1x {display:none}#vault-diagram-r1 .edge{fill:url(//evil.test);stroke-width:2px} @keyframes x{to{fill:red}} #vault-diagram-r1 .node-label{font-weight:bold;position:fixed}</style><rect style="fill:green;position:fixed;stroke:url(https://evil.test)" /></svg>';
  const svg = sanitizeDiagram(source);
  expect(svg).toContain('fill:green');
  expect(svg).not.toMatch(/body\{|\+ div|r1x|@keyframes|evil\.test|position:fixed/);
  // DOMPurify versions may remove the style block before the stricter scope
  // filter; existing presentation attributes still survive either way.
  if (svg.includes('<style')) {
    expect(svg).toContain('fill:blue');
    expect(svg).toContain('stroke-width:2px');
    expect(svg).toContain('font-weight:bold');
  }
});

it('retains safe static class styles for common generated charts', () => {
  const safe = sanitizeStandaloneSvg('<svg viewBox="0 0 10 10"><style>.node{fill:#eee;stroke:#123;position:fixed}.label{font-size:12px}</style><rect class="node" width="10" height="10"/><text class="label">Chart</text></svg>');
  expect(safe).toContain('.node{fill:#eee;stroke:#123}');
  expect(safe).toContain('.label{font-size:12px}');
  expect(safe).not.toContain('position:fixed');
});

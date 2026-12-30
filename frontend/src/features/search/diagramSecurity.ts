import DOMPurify from 'dompurify';

const SVG_NS = 'http://www.w3.org/2000/svg';
const MAX_SVG_SIZE = 250_000;
const MAX_RENDERED_SVG_SIZE = 2_000_000;
const MAX_NODES = 6_000;
const MAX_DEPTH = 64;
const localFragment = /^#[a-zA-Z0-9_.:-]+$/;
const localUrl = /url\(\s*(["']?)#[a-zA-Z0-9_.:-]+\1\s*\)/gi;
const unsafeCss = /[\\@]|\/\*|(?:https?|javascript|data|file|blob|ftp):|\/\/|url\s*\(|image-set\s*\(|expression\s*\(/i;
const rawStyleProperties = new Set([
  'color', 'fill', 'fill-opacity', 'fill-rule', 'stroke', 'stroke-width', 'stroke-opacity',
  'stroke-linecap', 'stroke-linejoin', 'stroke-dasharray', 'stroke-dashoffset', 'stroke-miterlimit',
  'opacity', 'font-family', 'font-size', 'font-weight', 'font-style', 'text-anchor',
  'dominant-baseline', 'alignment-baseline', 'letter-spacing', 'stop-color', 'stop-opacity',
  'marker-start', 'marker-mid', 'marker-end', 'clip-path', 'mask', 'display', 'visibility',
  'line-height', 'font-variant', 'font-stretch', 'paint-order', 'vector-effect', 'white-space',
  'text-decoration', 'text-transform', 'text-align', 'background-color', 'border-color',
]);
const svgTags = [
  'svg', 'g', 'defs', 'title', 'desc', 'style', 'symbol', 'use', 'path', 'rect', 'circle', 'ellipse',
  'line', 'polyline', 'polygon', 'text', 'tspan', 'textPath', 'marker', 'linearGradient',
  'radialGradient', 'stop', 'clipPath', 'mask', 'pattern',
];
const svgAttrs = [
  'xmlns', 'xmlns:xlink', 'id', 'class', 'viewBox', 'preserveAspectRatio', 'width', 'height',
  'x', 'y', 'x1', 'x2', 'y1', 'y2', 'dx', 'dy', 'cx', 'cy', 'r', 'rx', 'ry', 'd', 'points',
  'transform', 'fill', 'fill-opacity', 'fill-rule', 'stroke', 'stroke-width', 'stroke-opacity',
  'stroke-linecap', 'stroke-linejoin', 'stroke-dasharray', 'stroke-dashoffset', 'stroke-miterlimit',
  'opacity', 'color', 'font-family', 'font-size', 'font-weight', 'font-style', 'text-anchor',
  'dominant-baseline', 'alignment-baseline', 'letter-spacing', 'textLength', 'lengthAdjust',
  'marker-start', 'marker-mid', 'marker-end', 'markerWidth', 'markerHeight', 'refX', 'refY',
  'markerUnits', 'orient', 'gradientUnits', 'gradientTransform', 'offset', 'stop-color',
  'stop-opacity', 'fx', 'fy', 'fr', 'spreadMethod', 'clip-path', 'clip-rule', 'clipPathUnits',
  'mask', 'maskUnits', 'maskContentUnits', 'patternUnits', 'patternContentUnits', 'patternTransform',
  'href', 'xlink:href', 'style', 'display', 'visibility', 'role', 'aria-label', 'aria-hidden',
];

function safeCssValue(value: string) {
  return !unsafeCss.test(value.replace(localUrl, ''));
}

function svgWithNamespace(source: string) {
  // Some fenced SVG snippets omit the namespace, as HTML inline SVG does.
  // Supply only the fixed SVG namespace; an explicit wrong namespace is invalid.
  return source.trim().replace(/^<svg\b([^>]*)>/i, (tag, attrs: string) =>
    /\sxmlns\s*=/i.test(attrs) ? tag : tag.replace(/^<svg/i, '<svg xmlns="' + SVG_NS + '"'));
}

function safeDeclarations(css: string) {
  return css.split(';').flatMap(declaration => {
    const colon = declaration.indexOf(':');
    if (colon < 1) return [];
    const property = declaration.slice(0, colon).trim().toLowerCase();
    const value = declaration.slice(colon + 1).trim();
    return (rawStyleProperties.has(property) || /^--mermaid-[a-z-]+$/.test(property))
      && safeCssValue(value) && !/[{}<>]/.test(value)
      ? [property + ':' + value] : [];
  }).join(';');
}

/** Only simple scoped selectors from Mermaid's generated stylesheet. Drop
 * nested rules/at-rules and unsafe declarations without losing other styles. */
function safeStyleSheet(css: string, rootId?: string) {
  if (rootId !== undefined && !/^[a-zA-Z0-9_-]+$/.test(rootId)) return '';
  const clean = css.replace(/\/\*[\s\S]*?\*\//g, '');
  let depth = 0, start = 0, bodyStart = 0, nested = false;
  const rules: string[] = [];
  for (let i = 0; i < clean.length; ++i) {
    if (clean[i] === '{') {
      if (depth++ === 0) { bodyStart = i; nested = false; }
      else nested = true;
    } else if (clean[i] === '}' && depth > 0 && --depth === 0) {
      const selectors = clean.slice(start, bodyStart).trim();
      const body = clean.slice(bodyStart + 1, i);
      start = i + 1;
      if (nested || !selectors || /[\\@+~()]/.test(selectors)) continue;
      const scoped = selectors.split(',').every(selector => {
        const value = selector.trim();
        if (rootId === undefined) return /^[a-zA-Z0-9_.#*\s>:[\]=\x22'-]+$/.test(value);
        if (!value.startsWith('#' + rootId)) return false;
        return value.length === rootId.length + 1 || /^[\s.:[#>]/.test(value[rootId.length + 1] || '');
      });
      const declarations = safeDeclarations(body);
      if (scoped && declarations) rules.push(selectors + '{' + declarations + '}');
    }
  }
  return rules.join('');
}

function safeRoot(svg: string, maxSize: number): SVGSVGElement | null {
  if (!svg.trim() || svg.length > maxSize || /<!DOCTYPE|<!ENTITY|<\?/i.test(svg)) return null;
  const doc = new DOMParser().parseFromString(svgWithNamespace(svg), 'image/svg+xml');
  const root = doc.documentElement;
  if (root.localName !== 'svg' || root.namespaceURI !== SVG_NS || doc.querySelector('parsererror')) return null;
  const nodes = root.querySelectorAll('*');
  if (nodes.length > MAX_NODES) return null;
  for (const node of nodes) {
    let depth = 0;
    for (let parent = node.parentElement; parent; parent = parent.parentElement) {
      if (++depth > MAX_DEPTH) return null;
    }
  }
  return root as unknown as SVGSVGElement;
}

function sanitizeAttributes(root: SVGSVGElement, mode: 'standalone' | 'mermaid') {
  const ids = new Set([root, ...root.querySelectorAll('[id]')].map(node => node.id).filter(Boolean));
  for (const node of [root, ...root.querySelectorAll('*')]) {
    for (const attr of [...node.attributes]) {
      const name = attr.name.toLowerCase();
      if (name === 'xmlns' || name === 'xmlns:xlink') continue;
      if (name === 'style') {
        const safe = safeDeclarations(attr.value);
        if (safe) node.setAttribute(attr.name, safe);
        else node.removeAttribute(attr.name);
      } else if (name === 'href' || name === 'xlink:href') {
        if (mode !== 'standalone' || !localFragment.test(attr.value) || !ids.has(attr.value.slice(1))) node.removeAttribute(attr.name);
      } else if (/^on/.test(name) || name === 'src' || name === 'xml:base'
        || /(?:url\s*\(|[\\])/i.test(attr.value) && !safeCssValue(attr.value)) {
        node.removeAttribute(attr.name);
      }
    }
  }
}

export function safeDiagramSource(source: string) {
  return source.length <= 50000 && !/%%\s*\{|^\s*---|(?:https?:|javascript:|data:|url\s*\(|@import|<\/?(?:script|iframe|img|image|foreignObject)\b)/im.test(source);
}

/** Mermaid's strict renderer generates the SVG. Keep its scoped presentation
 * stylesheet and geometry, but never allow active elements or external CSS. */
export function sanitizeDiagram(svg: string) {
  if (!safeRoot(svg, MAX_RENDERED_SVG_SIZE)) return '';
  const safe = DOMPurify.sanitize(svgWithNamespace(svg), {
    USE_PROFILES: { svg: true, svgFilters: true },
    FORBID_TAGS: ['a', 'image', 'foreignObject', 'script', 'animate', 'animateMotion', 'animateTransform', 'set', 'use', 'feImage'],
    FORBID_ATTR: ['href', 'xlink:href', 'src', 'xml:base', 'onload', 'onclick'],
  });
  const root = safeRoot(safe, MAX_RENDERED_SVG_SIZE);
  if (!root) return '';
  sanitizeAttributes(root, 'mermaid');
  // Generated Mermaid rules start with the diagram's unique root id.
  // Drop unexpected style blocks rather than allowing a rule to style the app.
  for (const style of root.querySelectorAll('style')) {
    const css = safeStyleSheet(style.textContent || '', root.id);
    if (css) style.textContent = css;
    else style.remove();
  }
  return new XMLSerializer().serializeToString(root);
}

/** SVG source is untrusted. Render sanitized static geometry as an isolated
 * image, not interactive DOM. Local gradients/markers may refer to local IDs. */
export function sanitizeStandaloneSvg(source: string): string {
  if (!safeRoot(source, MAX_SVG_SIZE)) return '';
  const safe = DOMPurify.sanitize(svgWithNamespace(source), {
    ALLOWED_TAGS: svgTags,
    ALLOWED_ATTR: svgAttrs,
    ALLOW_DATA_ATTR: false,
    FORBID_TAGS: ['script', 'foreignObject', 'image', 'a', 'animate', 'animateMotion', 'animateTransform', 'set'],
  });
  const root = safeRoot(safe, MAX_SVG_SIZE);
  if (!root) return '';
  sanitizeAttributes(root, 'standalone');
  for (const style of root.querySelectorAll('style')) {
    const css = safeStyleSheet(style.textContent || '');
    if (css) style.textContent = css;
    else style.remove();
  }
  // Avoid enormous natural-size images; normal viewBox scaling remains intact.
  for (const element of [root, ...root.querySelectorAll('svg')]) {
    for (const dimension of ['width', 'height']) {
      const raw = element.getAttribute(dimension);
      if (raw && (!/^(?:\d+(?:\.\d+)?|\.\d+)(?:px|%)?$/.test(raw) || parseFloat(raw) > 4096)) element.removeAttribute(dimension);
    }
  }
  // A malicious recursive use tree can cause exponential rendering work.
  for (const use of root.querySelectorAll('use')) use.remove();
  return new XMLSerializer().serializeToString(root);
}

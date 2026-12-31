export function isDiagramLanguage(className?: string) {
  return className === 'language-mermaid' || className === 'language-svg';
}

// Treat a complete standalone SVG block like fenced SVG, without enabling raw
// HTML elsewhere in Markdown. The shared sanitized viewer handles its contents.
interface SvgMarkdownNode {
  type: string;
  value?: string;
  lang?: string;
  children?: SvgMarkdownNode[];
  position?: { start: { offset?: number }; end: { offset?: number } };
}
export function remarkStandaloneSvg() {
  return (tree: SvgMarkdownNode, file: { value: unknown }) => {
    const source = String(file.value);
    const parts = tree.children;
    if (!parts) return;
    // CommonMark may split raw SVG into inline HTML nodes or several block
    // nodes. Use their exact source ranges; never scan inside a code fence.
    for (let i = 0; i < parts.length; i++) {
      const node = parts[i];
      const begin = node.position?.start.offset;
      if (begin === undefined || !['paragraph', 'html'].includes(node.type)
        || !/^<svg\b/i.test(source.slice(begin, begin + 8))) continue;
      for (let j = i; j < parts.length; j++) {
        const end = parts[j].position?.end.offset;
        if (end === undefined || end - begin > 250000 || parts[j].type === 'code') break;
        const raw = source.slice(begin, end);
        if (!/<\/svg>/i.test(raw)) continue;
        if (/^<svg\b[\s\S]*<\/svg>\s*$/i.test(raw)) {
          parts.splice(i, j - i + 1, { type: 'code', lang: 'svg', value: raw });
        }
        break;
      }
    }
  };
}

// Mermaid may use a responsive width="100%" and omit its height. The
// viewBox is the authoritative geometry, not the browser's image default.
export function diagramDimensions(svg: string): { width: number; height: number } | null {
  const root = new DOMParser().parseFromString(svg, 'image/svg+xml').documentElement;
  const box = root.getAttribute('viewBox')?.trim().split(/[\s,]+/).map(Number);
  const absolute = (value: string | null) => /^(?:\d+(?:\.\d+)?|\.\d+)(?:px)?$/i.test(value?.trim() ?? '')
    ? Number.parseFloat(value!) : NaN;
  const valid = (width: number, height: number) => Number.isFinite(width) && Number.isFinite(height)
    && width > 0 && height > 0 && Number.isFinite(width / height) && width / height > 0;
  if (box?.length === 4 && box.every(Number.isFinite) && valid(box[2], box[3])) {
    return { width: box[2], height: box[3] };
  }
  const width = absolute(root.getAttribute('width'));
  const height = absolute(root.getAttribute('height'));
  return valid(width, height) ? { width, height } : null;
}

// Bound the inline preview by its intrinsic aspect ratio. Do not scale up
// a small graph to fill the whole chat column; use the viewport in zoom.
export function diagramPreviewWidth(svg: string): number {
  const dimensions = diagramDimensions(svg);
  return dimensions
    ? Math.max(48, Math.min(dimensions.width, 560, 250 * dimensions.width / dimensions.height)) + 24
    : 584;
}

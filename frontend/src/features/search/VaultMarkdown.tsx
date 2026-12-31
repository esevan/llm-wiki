import { createContext, memo, useContext, useEffect, useId, useMemo, useRef, useState, type ComponentProps, type CSSProperties } from 'react';
import Markdown, { defaultUrlTransform, type Components } from 'react-markdown';
import remarkGfm from 'remark-gfm';
import remarkFrontmatter from 'remark-frontmatter';
import { safeDiagramSource, sanitizeDiagram, sanitizeStandaloneSvg } from './diagramSecurity';
import mermaid from 'mermaid';
import { createPortal } from 'react-dom';
import { useModalInteraction } from '../workbench/useModalInteraction';
import { remarkVaultLinks, remarkMocRows, resolveNoteLink, vaultClient, type VaultNote } from './vaultClient';
import { SystemBrowserLink } from '../../components/SystemBrowserLink';
import type { VaultText } from './vaultText';
import { isDiagramLanguage, remarkStandaloneSvg, diagramPreviewWidth, diagramDimensions } from './diagramSource';
import '../../components/AIContent.css';

mermaid.initialize({ startOnLoad: false, securityLevel: 'strict', suppressErrorRendering: true, maxTextSize: 50000, maxEdges: 500,
  theme: 'base', htmlLabels: false, flowchart: { htmlLabels: false, useMaxWidth: false, nodeSpacing: 36, rankSpacing: 44 },
  themeVariables: { fontFamily: 'Nunito, Noto Sans KR Variable, sans-serif', fontSize: '15px', primaryColor: '#ffffff', primaryTextColor: '#27242a', primaryBorderColor: '#ded6da', lineColor: '#675e63', secondaryColor: '#fff0f6', tertiaryColor: '#e9f9f1' },
  secure: ['securityLevel', 'startOnLoad', 'maxTextSize', 'maxEdges', 'suppressErrorRendering', 'htmlLabels', 'themeCSS', 'themeVariables'],
});
// Mermaid has global configuration and a shared render queue; never bind generated callbacks.
type DiagramKind = 'mermaid' | 'svg';

function FullDiagram({ svg, label, close }: { svg: string; label: string; close: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const closeButton = useRef<HTMLButtonElement>(null);
  const ko = document.documentElement.lang.startsWith('ko');
  const dimensions = useMemo(() => diagramDimensions(svg), [svg]);
  const ratio = dimensions ? dimensions.width / dimensions.height : undefined;
  const style = ratio ? { '--diagram-ratio': ratio } as CSSProperties : undefined;
  useEffect(() => {
    const opener = document.activeElement as HTMLElement | null;
    const panel = dialog.current!;
    if (typeof panel.showModal === 'function') panel.showModal();
    else panel.open = true;
    closeButton.current?.focus();
    return () => {
      if (typeof panel.close === 'function') panel.close();
      else panel.open = false;
      if (opener?.isConnected) opener.focus({ preventScroll: true });
    };
  }, []);
  return createPortal(<dialog ref={dialog} className="ai-diagram-dialog" aria-modal="true" aria-label={label}
    onCancel={event => { event.preventDefault(); close(); }}
    onClick={event => { if (event.target === dialog.current) close(); }}
    onKeyDown={event => { if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); close(); } }}>
    <button ref={closeButton} data-control="vault-diagram-close" type="button" onClick={close}>{ko ? '다이어그램 닫기' : 'Close diagram'} ✕</button>
    <img src={svgDataUrl(svg)} alt={label} style={style} data-diagram-sized={ratio ? true : undefined} onClick={close} />
  </dialog>, document.body);
}

const svgDataUrl = (svg: string) => 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg);

export function VaultDiagram({ source, text, kind = 'mermaid' }: { source: string; text: VaultText; kind?: DiagramKind }) {
  const id = useId().replace(/[^a-z\d]/gi, '');
  const [result, setResult] = useState<{ source: string; svg: string }>();
  const [open, setOpen] = useState(false);
  const standalone = useMemo(() => kind === 'svg' ? sanitizeStandaloneSvg(source) : '', [kind, source]);
  const svg = kind === 'svg' ? standalone : result?.source === source ? result.svg : '';
  const markup = useMemo(() => ({ __html: svg }), [svg]);
  const previewWidth = useMemo(() => svg ? diagramPreviewWidth(svg) : 584, [svg]);
  const allowed = kind === 'svg' ? Boolean(standalone) : safeDiagramSource(source);
  const error = !allowed || (kind === 'mermaid' && result?.source === source && !svg);
  const ko = text.diagram === 'Mermaid 다이어그램';
  const label = kind === 'svg' ? (ko ? 'SVG 다이어그램' : 'SVG diagram') : text.diagram;
  const hint = kind === 'svg'
    ? (ko ? 'SVG 원본을 확인하세요. 안전한 정적 SVG만 그릴 수 있습니다.' : 'Check the SVG source. Only safe static SVG is supported.')
    : text.diagramHint;
  const expandLabel = ko ? '다이어그램 확대' : 'Enlarge diagram';
  useEffect(() => {
    let cancelled = false;
    if (kind !== 'mermaid' || !allowed) return;
    void mermaid.render('vault-diagram-' + id, source).then(result => {
      if (!cancelled) setResult({ source, svg: sanitizeDiagram(result.svg) });
    }).catch(() => { if (!cancelled) setResult({ source, svg: '' }); });
    return () => { cancelled = true; };
  }, [id, source, kind, allowed]);
  return <figure className="vault-diagram" data-diagram-kind={kind}>
    {error ? <div className="vault-inline-error" role="status"><strong>{text.diagramError}</strong><p>{hint}</p></div>
      : svg ? kind === 'svg'
        ? <div className="vault-diagram-scroll" style={{width:previewWidth}} onClick={() => setOpen(true)}><img src={svgDataUrl(svg)} alt={label} /></div>
        : <div className="vault-diagram-scroll" style={{width:previewWidth}} tabIndex={0} role="img" aria-label={label + ': ' + source.slice(0, 120)} title={text.diagramScroll} onClick={() => { if (window.getSelection()?.isCollapsed !== false) setOpen(true); }} dangerouslySetInnerHTML={markup} />
        : <p role="status">{text.diagramLoading}</p>}
    <figcaption className="vault-diagram-actions">
      <span title={text.diagramScroll}>{label}</span>
      {svg && !error && <button type="button" data-control="vault-diagram-open" onClick={() => setOpen(true)}>{expandLabel} ↗</button>}
    </figcaption>
    <details data-control="vault-diagram-details"><summary data-control="vault-diagram-source">{text.showSource}</summary><pre><code>{source}</code></pre></details>
    {open && svg && !error && <FullDiagram svg={svg} label={label} close={() => setOpen(false)} />}
  </figure>;
}
function FullImage({ src, alt, close, text }: { src: string; alt: string; close: () => void; text: VaultText }) {
  const panel=useRef<HTMLDivElement>(null); const closeButton=useRef<HTMLButtonElement>(null);
  useModalInteraction(panel,40,close);
  useEffect(() => { const previous=document.activeElement as HTMLElement; closeButton.current?.focus(); return () => previous?.focus(); },[]);
  return createPortal(<div className="vault-image-overlay" role="presentation" onClick={close}><div ref={panel} role="dialog" aria-modal="true" aria-label={alt || text.imageOpen} onClick={event=>event.stopPropagation()}><button data-control="vault-image-close" ref={closeButton} onClick={close}>{text.close} ✕</button><img src={src} alt={alt}/></div></div>,document.body);
}
export function VaultImage({ path, source, alt, text }: { path: string; source: string; alt: string; text: VaultText }) {
  const [data, setData]=useState(''); const [error,setError]=useState(false); const [retry,setRetry]=useState(0); const [open,setOpen]=useState(false);
  useEffect(()=>{let cancelled=false; void vaultClient.image(path,source).then(result=>{if(!cancelled)setData(result.dataUrl);}).catch(()=>{if(!cancelled)setError(true);});return()=>{cancelled=true;};},[path,source,retry]);
  if (error) return <span className="vault-inline-error" role="status"><strong>{text.imageError}</strong><span>{alt || source}</span><span>{text.imageHint}</span><button data-control="vault-image-retry" onClick={()=>{setError(false);setRetry(value=>value+1);}}>{text.retry}</button></span>;
  if (!data) return <span role="status">{text.imageLoading}</span>;
  return <><button data-control="vault-image-open" className="vault-image-button" aria-label={text.imageOpen + ': ' + alt} onClick={()=>setOpen(true)}><img src={data} alt={alt} onError={()=>setError(true)}/></button>{open&&<FullImage src={data} alt={alt} text={text} close={()=>setOpen(false)}/>}</>;
}
type VaultRenderContext = {
  path: string;
  notes: VaultNote[];
  onNavigate: (path: string, heading?: string) => void;
  text: VaultText;
};
const RenderContext = createContext<VaultRenderContext | null>(null);
function useRenderContext() {
  const value = useContext(RenderContext);
  if (!value) throw new Error("Vault Markdown renderer requires its context");
  return value;
}
function VaultPre({ children }: ComponentProps<'pre'>) { return <>{children}</>; }
function VaultCode({ className, children }: ComponentProps<'code'>) {
  const { text } = useRenderContext();
  const source = String(children).trim();
  return isDiagramLanguage(className) ? <VaultDiagram key={source} source={source} text={text} kind={className === 'language-svg' ? 'svg' : 'mermaid'} />
    : className ? <pre><code className={className}>{children}</code></pre> : <code>{children}</code>;
}
function VaultImageRenderer({ src, alt }: ComponentProps<'img'>) {
  const { path, text } = useRenderContext();
  return <VaultImage key={JSON.stringify([path, src])} path={path} source={String(src || '')} alt={alt || ''} text={text} />;
}
function VaultLink({ href, children }: ComponentProps<'a'>) {
  const { path, notes, onNavigate, text } = useRenderContext();
  if (href && /^https?:\/\//i.test(href)) return <SystemBrowserLink href={href}>{children}</SystemBrowserLink>;
  const target = href ? resolveNoteLink(path, href, notes) : null;
  return target ? <a data-control="vault-note-link" href={'#' + encodeURIComponent(target.heading)} onClick={event => { event.preventDefault(); onNavigate(target.path, target.heading); }}>{children}</a>
    : <span className="vault-unresolved" title={text.unresolved}>{children} ↗</span>;
}
const components: Components = { pre: VaultPre, code: VaultCode, img: VaultImageRenderer, a: VaultLink };
const plugins = [remarkGfm, remarkFrontmatter, remarkVaultLinks, remarkStandaloneSvg];
const mocPlugins = [...plugins, remarkMocRows];
const transformUrl = (url: string, key: string) => key === 'src' && /^llm-wiki-image:[a-f0-9]{64}$/.test(url) ? url : defaultUrlTransform(url);
const VaultMarkdownBody = memo(function VaultMarkdownBody({ markdown, isMoc }: { markdown: string; isMoc: boolean }) {
  return <Markdown remarkPlugins={isMoc ? mocPlugins : plugins} skipHtml urlTransform={transformUrl} components={components}>{markdown}</Markdown>;
});
export function VaultMarkdown({ markdown, path, notes, onNavigate, text, isMoc=false }: { isMoc?: boolean; markdown: string; path: string; notes: VaultNote[]; onNavigate: (path: string, heading?: string) => void; text: VaultText }) {
  return <RenderContext.Provider value={{ path, notes, onNavigate, text }}>
    <div className="vault-markdown" data-user-content><VaultMarkdownBody markdown={markdown} isMoc={isMoc} /></div>
  </RenderContext.Provider>;
}

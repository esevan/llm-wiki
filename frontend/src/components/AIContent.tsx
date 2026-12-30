import { memo, useMemo, type ComponentProps } from "react";
import Markdown, { defaultUrlTransform, type Components } from "react-markdown";
import remarkGfm from "remark-gfm";
import remarkFrontmatter from "remark-frontmatter";
import { SystemBrowserLink } from "./SystemBrowserLink";
import { VaultImage, VaultDiagram } from "../features/search/VaultMarkdown";
import { isDiagramLanguage, remarkStandaloneSvg } from "../features/search/diagramSource";
import { useVaultText } from "../features/search/vaultText";
import "./AIContent.css";

function ContentImage({ src, alt }: ComponentProps<"img">) {
  const text = useVaultText();
  return src?.startsWith("llm-wiki-image:")
    ? <VaultImage key={src} path="" source={src} alt={alt || text.imageOpen} text={text} />
    : <span role="status">{text.imageError}: {alt}</span>;
}

function ContentPre({ children }: ComponentProps<"pre">) {
  const text = useVaultText();
  const code = children as React.ReactElement<ComponentProps<"code">>;
  if (code?.props && isDiagramLanguage(code.props.className)) {
    const source = String(code.props.children).trim();
    return <VaultDiagram key={source} source={source} text={text} kind={code.props.className === "language-svg" ? "svg" : "mermaid"} />;
  }
  return <pre>{children}</pre>;
}

const components: Components = { img: ContentImage, a: SystemBrowserLink, pre: ContentPre };
const fragmentPlugins = [remarkGfm, remarkStandaloneSvg];
const documentPlugins = [remarkGfm, remarkFrontmatter, remarkStandaloneSvg];
const transformUrl = (url: string, key: string) => key === "src" && /^llm-wiki-image:[a-f0-9]{64}$/.test(url) ? url : defaultUrlTransform(url);

type CitationNode = { type: string; value?: string; url?: string; children?: CitationNode[] };
function citationPlugin(ids: string[]) {
  return () => (tree: CitationNode) => {
    const valid = new Set(ids);
    const visit = (node: CitationNode) => {
      if (!node.children || ['code','inlineCode','link','html'].includes(node.type)) return;
      node.children = node.children.flatMap(child => {
        if (child.type !== 'text' || !child.value) { visit(child); return [child]; }
        const pieces: CitationNode[] = []; let cursor = 0;
        for (const match of child.value.matchAll(/\[(S\d+)\]/g)) {
          if (!valid.has(match[1])) continue;
          const index=match.index!;
          if(index>cursor) pieces.push({type:'text',value:child.value.slice(cursor,index)});
          pieces.push({type:'link',url:'#wiki-citation-'+match[1],children:[{type:'text',value:match[0]}]});
          cursor=index+match[0].length;
        }
        if(cursor<child.value.length)pieces.push({type:'text',value:child.value.slice(cursor)});
        return pieces;
      });
    };
    visit(tree);
  };
}
/** Safe and shared AI answer body: Markdown fragments by default. Do not use
 * for live token streams, code/command logs, or editable source text. */
export const AIContent = memo(function AIContent({
  children, className = "", fragment = true, citationIds, onCitation,
}: { children: string; className?: string; fragment?: boolean; citationIds?: string[]; onCitation?: (id:string)=>void }) {
  const plugins=useMemo(()=>[...(fragment?fragmentPlugins:documentPlugins),...(citationIds?.length?[citationPlugin(citationIds)]:[])],[fragment,citationIds]);
  const renderers=useMemo<Components>(()=>onCitation?{...components,a:({href,children,title})=>{
    const id=href?.match(/^#wiki-citation-(S\d+)$/)?.[1];
    return id&&citationIds?.includes(id)?<button data-control="ai-inline-citation" className="ai-inline-citation" type="button" onClick={()=>onCitation(id)}>{children}</button>:<SystemBrowserLink href={href} title={title}>{children}</SystemBrowserLink>;
  }}:components,[onCitation,citationIds]);
  return <div className={`ai-content ${className}`.trim()} data-user-content>
    <Markdown remarkPlugins={plugins} skipHtml urlTransform={transformUrl} components={renderers}>{children}</Markdown>
  </div>;
});

import { memo, type ComponentProps } from "react";
import Markdown, { defaultUrlTransform, type Components } from "react-markdown";
import remarkGfm from "remark-gfm";
import remarkFrontmatter from "remark-frontmatter";

import { SystemBrowserLink } from "./SystemBrowserLink";
import { VaultImage } from "../features/search/VaultMarkdown";
import { useVaultText } from "../features/search/vaultText";

function KnowledgeImage({ src, alt }: ComponentProps<"img">) {
  const text = useVaultText();
  return src?.startsWith("llm-wiki-image:")
    ? <VaultImage key={src} path="" source={src} alt={alt || text.imageOpen} text={text} />
    : <span role="status">{text.imageError}: {alt}</span>;
}

const components: Components = { img: KnowledgeImage, a: SystemBrowserLink };
const plugins = [remarkGfm, remarkFrontmatter];
const fragmentPlugins = [remarkGfm];
const transformUrl = (url: string, key: string) => key === "src" && /^llm-wiki-image:[a-f0-9]{64}$/.test(url) ? url : defaultUrlTransform(url);

/** Document metadata stays outside the reading surface. Inline task fields
 * are Markdown fragments, so their separator lines are not frontmatter. */
export const KnowledgeMarkdown = memo(function KnowledgeMarkdown({ children, fragment = false }: { children: string; fragment?: boolean }) {
  return <div className="knowledge-markdown" data-user-content>
    <Markdown remarkPlugins={fragment ? fragmentPlugins : plugins} skipHtml urlTransform={transformUrl} components={components}>{children}</Markdown>
  </div>;
});

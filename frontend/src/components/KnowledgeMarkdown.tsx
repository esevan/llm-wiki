import { memo } from "react";
import { AIContent } from "./AIContent";

/** Document metadata stays outside the reading surface. Inline task fields
 * are Markdown fragments, so their separator lines are not frontmatter. */
export const KnowledgeMarkdown = memo(function KnowledgeMarkdown({ children, fragment = false }: { children: string; fragment?: boolean }) {
  return <AIContent className="knowledge-markdown" fragment={fragment}>{children}</AIContent>;
});

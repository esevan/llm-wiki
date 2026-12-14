import { invoke } from "@tauri-apps/api/core";
import { useState, type ComponentProps, type MouseEvent } from "react";
import { useVaultText } from "../features/search/vaultText";

type LinkProps = Pick<ComponentProps<"a">, "href" | "children" | "title">;

function webUrl(href: string | undefined): string | undefined {
  if (!href || !/^https?:\/\//i.test(href)) return;
  try {
    const url = new URL(href);
    if (url.hostname && !url.username && !url.password) return url.href;
  } catch {
    // Leave malformed and unsupported destinations non-interactive.
  }
}

function BrowserOpenError() {
  const text = useVaultText();
  return <span role="status"> {text.externalOpenError}</span>;
}

export function SystemBrowserLink({ href, children, title }: LinkProps) {
  const url = webUrl(href);
  const [failedUrl, setFailedUrl] = useState<string>();
  if (!url) {
    return href?.startsWith("#")
      ? <a href={href} title={title} data-control="markdown-heading-link">{children}</a>
      : <span>{children}</span>;
  }

  function open(event: MouseEvent<HTMLAnchorElement>) {
    if (!window.__TAURI_INTERNALS__) return;
    event.preventDefault();
    setFailedUrl(undefined);
    void invoke("open_in_system_browser", { url }).catch(() => setFailedUrl(url));
  }

  return <>
    <a href={url} title={title || url} target="_blank" rel="noopener noreferrer"
      data-control="system-browser-link" onClick={open}
      onAuxClick={event => { if (event.button === 1) open(event); }}>
      {children}
    </a>
    {failedUrl === url && <BrowserOpenError />}
  </>;
}

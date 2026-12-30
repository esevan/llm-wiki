import { useEffect, useState } from 'react';
import { createPortal } from 'react-dom';
import { AIContent } from '../../components/AIContent';

type RenderedAnswer = { host: HTMLElement; markdown: string; key: number };

/** The legacy Explore runtime owns its stream and answer-card DOM. Mount the
 * same React Markdown reader after the stream is complete, and retire portals
 * when Explore changes its target or clears its log. */
export function LegacyChatContentBridge() {
  const [answers, setAnswers] = useState<RenderedAnswer[]>([]);
  useEffect(() => {
    const log = document.getElementById('chat-log');
    if (!log) return;
    let key = 0;
    const receive = (event: Event) => {
      const { host, markdown } = (event as CustomEvent<Partial<RenderedAnswer>>).detail || {};
      if (!(host instanceof HTMLElement) || !host.isConnected || !log.contains(host) || typeof markdown !== 'string') return;
      host.replaceChildren();
      setAnswers(current => [...current.filter(answer => answer.host !== host), { host, markdown, key: key++ }]);
    };
    const observer = new MutationObserver(() => setAnswers(current => {
      const live = current.filter(answer => answer.host.isConnected && log.contains(answer.host));
      return live.length === current.length ? current : live;
    }));
    observer.observe(log, { subtree: true, childList: true });
    window.addEventListener('llm-wiki:chat-answer-render', receive);
    return () => {
      observer.disconnect();
      window.removeEventListener('llm-wiki:chat-answer-render', receive);
    };
  }, []);
  return <>{answers.map(({ host, markdown, key }) => createPortal(<AIContent>{markdown}</AIContent>, host, key))}</>;
}

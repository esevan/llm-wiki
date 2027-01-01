// Fail fast when canonical SDK version, examples, and public guide diverge.
import { readFileSync } from 'node:fs';
import { resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
const sdk = dirname(fileURLToPath(import.meta.url));
const read = path => readFileSync(resolve(sdk, path), 'utf8');
const version = /^version\s*=\s*"(\d+\.\d+\.\d+)"$/m.exec(read('rust/Cargo.toml'))?.[1];
if (!version) throw new Error('SDK Cargo.toml has no stable-form SemVer');
for (const f of ['README.md', 'README.ko.md']) {
  if (!read(f).startsWith(`# LLM Wiki Plugin SDK — ${version}\n`)) throw new Error(`SDK guide version mismatch: ${f}`);
}
if (!read('CHANGELOG.md').includes(`## ${version} — `)) throw new Error('SDK changelog lacks current version');
for (const f of ['../filesystem/guest/Cargo.lock','../examples/static-note/guest/Cargo.lock','../integration-sdk/examples/jira/guest/Cargo.lock','../integration-sdk/examples/slack/guest/Cargo.lock']) {
  const locked = /name = "llm-wiki-plugin-sdk"\nversion = "([^"]+)"/.exec(read(f))?.[1];
  if (locked !== version) throw new Error(`SDK version mismatch in ${f}: ${locked}`);
}
console.log(`SDK ${version}: guide, changelog and example locks agree`);

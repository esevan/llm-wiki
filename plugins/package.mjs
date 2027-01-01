// Developer-side tool. End users import the output and need no Node runtime.
import { readFileSync, writeFileSync } from 'node:fs';
const [manifestPath, modulePath, output] = process.argv.slice(2);
if (!manifestPath || !modulePath || !output) throw new Error('Usage: node plugins/package.mjs manifest.json plugin.wasm output.llmplugin');
const manifestBytes = readFileSync(manifestPath);
const module = readFileSync(modulePath);
if (manifestBytes.length > 65536 || module.length > 1024*1024 || !module.subarray(0,8).equals(Buffer.from([0,97,115,109,1,0,0,0]))) throw new Error('Invalid package size or WASM magic');
const manifest = JSON.parse(manifestBytes.toString('utf8'));
if (manifest.version !== 1 || !/^[a-z0-9_-]{1,64}$/.test(manifest.id) || manifest.command || manifest.args) throw new Error('Invalid version/ID or native executable field');
const binary = new WebAssembly.Module(module);
for (const i of WebAssembly.Module.imports(binary)) if (i.module !== 'llm_wiki' || i.name !== 'host_call') throw new Error('Unsupported host import');
for (const name of ['memory','alloc','handle']) if (!WebAssembly.Module.exports(binary).some(e => e.name===name)) throw new Error('Missing export: '+name);
writeFileSync(output, JSON.stringify({manifest,module:module.toString('base64')})+'\n');

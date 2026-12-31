// Files of the latest release, asked while building. If GitHub does not answer, the last known ones are used.
// The open page asks again, so that a visitor never gets an old version.
import { API, ENDS, complete, pick, version, type Latest } from './files';
export const REPO = 'https://github.com/koge97/Xiaomi-G-Pro-27i-Controller';
const known: [string, number][] = [
  ['control-xiaomi-0.8.0-setup.exe', 6560215],
  ['control-xiaomi-0.8.0-portable.zip', 5862503],
  ['control-xiaomi-0.8.0-mac.zip', 616834],
  ['control-xiaomi_0.8.0_amd64.deb', 937816],
  ['control-xiaomi-0.8.0-linux-x86_64.tar.gz', 329863],
  ['SHA256SUMS.txt', 496],
];
let latest: Latest = { tag_name: 'v0.8.0', assets: known.map(([name, size]) => ({ name, size, browser_download_url: `${REPO}/releases/download/v0.8.0/${name}` })) };
try {
  const headers: Record<string, string> = { Accept: 'application/vnd.github+json' };
  if (process.env.GITHUB_TOKEN) headers.Authorization = `Bearer ${process.env.GITHUB_TOKEN}`;
  const r = await fetch(API, { headers, signal: AbortSignal.timeout(8000) });
  const j = r.ok && (await r.json());
  if (j && complete(j)) latest = j;
} catch { /* offline: keep the known files */ }
const find = (k: keyof typeof ENDS) => pick(latest, ENDS[k]);
export const release = {
  version: version(latest),
  setup: find('setup'), portable: find('portable'), mac: find('mac'), deb: find('deb'), cli: find('cli'), sums: find('sums'),
};

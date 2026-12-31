// Files of the latest release, asked once while building. If GitHub does not answer, the last known ones are used.
export const REPO = 'https://github.com/koge97/Xiaomi-G-Pro-27i-Controller';
type Asset = { name: string; size: number; browser_download_url: string };
const known: [string, number][] = [
  ['control-xiaomi-0.8.0-setup.exe', 6560215],
  ['control-xiaomi-0.8.0-portable.zip', 5862503],
  ['control-xiaomi-0.8.0-mac.zip', 616834],
  ['control-xiaomi_0.8.0_amd64.deb', 937816],
  ['control-xiaomi-0.8.0-linux-x86_64.tar.gz', 329863],
  ['SHA256SUMS.txt', 496],
];
let version = '0.8.0';
let assets: Asset[] = known.map(([name, size]) => ({ name, size, browser_download_url: `${REPO}/releases/download/v0.8.0/${name}` }));
try {
  const headers: Record<string, string> = { Accept: 'application/vnd.github+json' };
  if (process.env.GITHUB_TOKEN) headers.Authorization = `Bearer ${process.env.GITHUB_TOKEN}`;
  const r = await fetch('https://api.github.com/repos/koge97/Xiaomi-G-Pro-27i-Controller/releases/latest', { headers, signal: AbortSignal.timeout(8000) });
  if (r.ok) {
    const j = await r.json();
    if (known.every(([n]) => j.assets.some((a: Asset) => a.name.endsWith(n.split('0.8.0').pop()!)))) {
      version = j.tag_name.replace(/^v/, '');
      assets = j.assets;
    }
  }
} catch { /* offline: keep the known files */ }
const find = (end: string) => {
  const a = assets.find((x) => x.name.endsWith(end))!;
  const mb = a.size / 1e6;
  return { url: a.browser_download_url, name: a.name, size: mb < 1 ? `${Math.round(a.size / 1e3)} KB` : `${mb.toFixed(1)} MB` };
};
export const release = {
  version,
  setup: find('setup.exe'), portable: find('portable.zip'), mac: find('mac.zip'),
  deb: find('.deb'), cli: find('x86_64.tar.gz'), sums: find('SHA256SUMS.txt'),
};

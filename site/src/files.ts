// What the build and the open page share: how to read GitHub's answer about the latest release.
export const API = 'https://api.github.com/repos/koge97/Xiaomi-G-Pro-27i-Controller/releases/latest';
/** How each file name ends, whatever its version. */
export const ENDS = { setup: 'setup.exe', portable: 'portable.zip', mac: 'mac.zip', deb: '.deb', cli: 'x86_64.tar.gz', sums: 'SHA256SUMS.txt' };
export type Asset = { name: string; size: number; browser_download_url: string };
export type Latest = { tag_name: string; assets: Asset[] };
/** Whether it has every file: a release that is still being uploaded does not. */
export const complete = (j: Latest) => Object.values(ENDS).every((e) => j.assets.some((a) => a.name.endsWith(e)));
export const version = (j: Latest) => j.tag_name.replace(/^v/, '');
export const pick = (j: Latest, end: string) => {
  const a = j.assets.find((x) => x.name.endsWith(end))!, mb = a.size / 1e6;
  return { url: a.browser_download_url, size: mb < 1 ? `${Math.round(a.size / 1e3)} KB` : `${mb.toFixed(1)} MB` };
};

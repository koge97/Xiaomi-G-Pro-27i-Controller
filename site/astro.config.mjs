import { defineConfig } from 'astro/config';
export default defineConfig({
  site: 'https://koge97.github.io',
  base: '/Xiaomi-G-Pro-27i-Controller',
  // the minifier folds animation-timeline into the animation shorthand, which browsers reject
  vite: { build: { cssMinify: false } },
  devToolbar: { enabled: false },
  trailingSlash: 'always',
  i18n: { locales: ['en', 'es'], defaultLocale: 'en' },
});

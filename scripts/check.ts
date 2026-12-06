import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { load } from 'cheerio';

const $ = load(await readFile('public/index.html', 'utf8'));
assert.deepEqual($('#locale option').map((_, option) => $(option).val()).get(), ['en', 'zh-CN', 'zh-TW']);
assert.equal($('script[src="/assets/i18n.js"]').length, 1);
assert.equal($('script[src="/assets/ai-index.js"]').length, 1);
assert.deepEqual($('.view').map((_, view) => view.attribs.id).get(), ['home', 'map', 'org', 'brand', 'agent', 'index', 'onto']);
assert.equal($('.shell .view').length, $('.view').length);
const index: { url: string; title: string }[] = JSON.parse(await readFile('sources/index.json', 'utf8'));
const urls = new Set<string>();
$('a[href^="http://"], a[href^="https://"]').each((_, anchor) => {
  const url = new URL(anchor.attribs.href);
  url.hash = '';
  urls.add(url.href);
});
assert.deepEqual(new Set(index.map(({ url }) => url)), urls);
assert.equal(index.length, urls.size);
assert(index.every((entry) => Object.keys(entry).sort().join(',') === 'title,url'));
assert(index.every(({ url }) => new URL(url).hostname !== 'claude.ai'));
console.log('Verified locale markup, view IDs, and public source links.');

// node website/test.mjs: the byte ranges that Safari asks for
import assert from 'node:assert';
import worker from './worker.js';

const env = { ASSETS: { fetch: async () => new Response('0123456789') } };
const get = async (range) => {
  const r = await worker.fetch(new Request('https://x/video/a.mp4', { headers: range ? { Range: range } : {} }), env);
  return [r.status, r.headers.get('Content-Range'), await r.text()];
};
assert.deepEqual(await get(), [200, null, '0123456789']);
assert.deepEqual(await get('bytes=0-1'), [206, 'bytes 0-1/10', '01']);
assert.deepEqual(await get('bytes=8-'), [206, 'bytes 8-9/10', '89']);
assert.deepEqual(await get('bytes=-3'), [206, 'bytes 7-9/10', '789']);
assert.deepEqual(await get('bytes=5-99'), [206, 'bytes 5-9/10', '56789']);
assert.deepEqual(await get('bytes=10-'), [416, 'bytes */10', '']);
console.log('ok');

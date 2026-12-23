// Static assets answer a Range request with the whole file, and Safari does not play video
// without ranges. wrangler.jsonc sends only /video/*.mp4 through here.
export default {
  async fetch(request, env) {
    const range = /^bytes=(\d*)-(\d*)$/.exec(request.headers.get('Range') ?? '');
    const full = await env.ASSETS.fetch(new Request(request.url, { method: request.method }));
    const headers = new Headers(full.headers);
    headers.set('Accept-Ranges', 'bytes');
    if (request.method !== 'GET' || full.status !== 200 || !range || range[1] + range[2] === '') {
      return new Response(full.body, { status: full.status, headers });
    }
    const body = await full.arrayBuffer();
    const size = body.byteLength;
    const start = range[1] ? +range[1] : Math.max(0, size - range[2]);
    const end = range[1] && range[2] ? Math.min(+range[2], size - 1) : size - 1;
    if (start > end) return new Response(null, { status: 416, headers: { 'Content-Range': `bytes */${size}` } });
    headers.set('Content-Range', `bytes ${start}-${end}/${size}`);
    headers.set('Content-Length', String(end - start + 1));
    return new Response(body.slice(start, end + 1), { status: 206, headers });
  },
};

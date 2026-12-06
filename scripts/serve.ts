import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';

const routes = new Map([
  ['/', ['public/index.html', 'text/html']],
  ['/assets/i18n.js', ['public/assets/i18n.js', 'text/javascript']],
]);
const port = Number(process.env.PORT ?? 4173);
createServer(async (request, response) => {
  const route = routes.get(new URL(request.url ?? '/', 'http://localhost').pathname);
  if (!route) {
    response.writeHead(404).end();
    return;
  }
  const [file, mime] = route;
  try {
    const bytes = await readFile(file);
    response.writeHead(200, { 'Content-Type': mime + '; charset=utf-8' }).end(bytes);
  } catch {
    response.writeHead(500).end('Run npm run build before starting the server.');
  }
}).listen(port, '127.0.0.1', () => console.log('http://127.0.0.1:' + port));

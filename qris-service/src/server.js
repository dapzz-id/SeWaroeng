import http from 'node:http';
import QRCode from 'qrcode';
import { convertStaticToDynamic, parseQrisMetadata } from './qris.js';

const HOST = process.env.HOST || '127.0.0.1';
const PORT = Number.parseInt(process.env.PORT || '8091', 10);

function sendJson(res, statusCode, body) {
  const payload = JSON.stringify(body);
  res.writeHead(statusCode, {
    'Content-Type': 'application/json; charset=utf-8',
    'Content-Length': Buffer.byteLength(payload),
  });
  res.end(payload);
}

function readJsonBody(req) {
  return new Promise((resolve, reject) => {
    let data = '';
    req.on('data', (chunk) => {
      data += chunk;
      if (data.length > 1024 * 64) {
        reject(new Error('Payload too large'));
        req.destroy();
      }
    });
    req.on('end', () => {
      try {
        resolve(data ? JSON.parse(data) : {});
      } catch {
        reject(new Error('Invalid JSON body'));
      }
    });
    req.on('error', reject);
  });
}

const server = http.createServer(async (req, res) => {
  try {
    const url = new URL(req.url || '/', `http://${req.headers.host || '127.0.0.1'}`);

    if (req.method === 'GET' && url.pathname === '/health') {
      return sendJson(res, 200, {
        status: 'ok',
        service: 'sewaroeng-qris-service',
        node_version: process.version,
      });
    }

    if (req.method === 'POST' && url.pathname === '/api/qris/validate') {
      const body = await readJsonBody(req);
      const result = parseQrisMetadata(body.static_qris || body.qris || '');
      return sendJson(res, result.valid ? 200 : 422, result);
    }

    if (req.method === 'POST' && url.pathname === '/api/qris/convert') {
      const body = await readJsonBody(req);
      const staticQris = body.static_qris || body.qris || '';
      const amount = body.amount;
      const converted = convertStaticToDynamic(staticQris, amount, {
        fee_type: body.fee_type,
        fee_value: body.fee_value,
      });

      const qrDataUrl = await QRCode.toDataURL(converted.dynamic_qris, {
        width: 320,
        margin: 2,
        errorCorrectionLevel: 'M',
      });
      const qrPngBase64 = qrDataUrl.replace(/^data:image\/png;base64,/, '');

      return sendJson(res, 200, {
        ...converted,
        qr_png_base64: qrPngBase64,
      });
    }

    if (req.method === 'POST' && url.pathname === '/api/qr/render') {
      const body = await readJsonBody(req);
      const text = typeof body.text === 'string' ? body.text.trim() : '';
      if (!text) {
        return sendJson(res, 422, { error: 'text is required' });
      }
      const qrDataUrl = await QRCode.toDataURL(text, {
        width: 320,
        margin: 2,
        errorCorrectionLevel: 'M',
      });
      const qrPngBase64 = qrDataUrl.replace(/^data:image\/png;base64,/, '');
      return sendJson(res, 200, {
        ok: true,
        data: {
          text,
          qr_png_base64: qrPngBase64,
        },
      });
    }

    return sendJson(res, 404, { error: 'Not found' });
  } catch (err) {
    return sendJson(res, 400, { error: err.message || 'Bad request' });
  }
});

server.listen(PORT, HOST, () => {
  console.log(
    JSON.stringify({
      msg: 'sewaroeng-qris-service listening',
      host: HOST,
      port: PORT,
      node: process.version,
    })
  );
});

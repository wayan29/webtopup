import { STATUS_CODES } from 'node:http';
import type { FastifyInstance } from 'fastify';
import type { AuthRequest } from './authMiddleware';
import { RECOVERY_COOKIE, REFRESH_COOKIE } from '../utils/authCookies';

// Only machine-to-machine entry points; upstream provider/partner authentication still applies.
const EXTERNAL_MUTATIONS: Record<string, true> = {
    '/api/v2/webhook/digiflazz': true,
    '/api/v2/webhook/tokovoucher': true,
    '/api/v2/digiflazz-seller/prepaid': true,
    '/api/v2/irs-seller/prepaid': true,
    '/api/v2/digiflazz-seller/orders/process-callback-retries/scheduler': true,
    '/api/v2/api/transaction': true,
    '/api/v2/api/order': true,
};

const PUBLIC_READ_PATTERNS = [
    /^\/api\/v2\/(?:categories|operators|product-types|products)(?:\/[^/]+)?$/,
    /^\/api\/v2\/articles(?:\/[^/]+)?$/,
    /^\/api\/v2\/(?:payment-methods|payment-categories|settings\/public|sliders|flash-sales\/active|leaderboard|rewards)$/,
    /^\/api\/v2\/(?:flash-sales\/price|rewards)\/[^/]+$/,
    /^\/api\/v2\/api\/(?:categories|operators|product-types|products)$/,
];

export const registerSecurityBoundary = (app: FastifyInstance, configuredOrigins: ReadonlySet<string>) => {
    app.setErrorHandler((error, request, reply) => {
        const statusCode = error && typeof error === 'object' && 'statusCode' in error
            ? error.statusCode : undefined;
        if (typeof statusCode === 'number' && statusCode >= 400 && statusCode < 500) {
            // Parser and Fastify validation messages can contain submitted values and
            // framework internals. Intentional auth envelopes are sent directly by handlers.
            return reply.code(statusCode).send({ message: STATUS_CODES[statusCode] || 'Bad Request' });
        }
        request.log.error({ err: error }, 'Unhandled gateway request error');
        return reply.code(typeof statusCode === 'number' && statusCode >= 500 && statusCode <= 599 ? statusCode : 500)
            .send({ message: 'Internal Server Error' });
    });

    app.addHook('onRequest', async (request, reply) => {
        const path = request.url.split('?')[0];
        const apiPath = path === '/api' || path.startsWith('/api/') || path === '/v1' || path.startsWith('/v1/');
        if (!apiPath || request.method === 'GET' || request.method === 'HEAD' || request.method === 'OPTIONS') return;
        if (request.method === 'POST' && Object.prototype.hasOwnProperty.call(EXTERNAL_MUTATIONS, path)) return;
        const origin = request.headers.origin;
        // Trust neither Host nor Referer/forwarding headers. Missing, opaque, duplicate,
        // and non-serialized Origin values fail closed; auth CSRF checks remain independent.
        if (typeof origin !== 'string' || !configuredOrigins.has(origin)) {
            return reply.code(403).send({ message: 'Forbidden origin' });
        }
    });

    app.addHook('onSend', async (request: AuthRequest, reply, payload) => {
        const path = request.url.split('?')[0];
        if (!(path === '/api' || path.startsWith('/api/') || path === '/v1' || path.startsWith('/v1/'))) return payload;
        const publicRead = (request.method === 'GET' || request.method === 'HEAD')
            && PUBLIC_READ_PATTERNS.some((pattern) => pattern.test(path));
        const hasCredentials = Boolean(request.user || request.headers.authorization
            || request.cookies?.[REFRESH_COOKIE] || request.cookies?.[RECOVERY_COOKIE]
            || reply.getHeader('set-cookie'));
        if (!publicRead || hasCredentials || reply.statusCode >= 400) {
            // Apply after proxy rewriting so upstream cache directives cannot override privacy.
            reply.header('Cache-Control', 'no-store');
            reply.header('CDN-Cache-Control', 'no-store');
            reply.header('Surrogate-Control', 'no-store');
            reply.removeHeader('ETag');
            reply.removeHeader('Last-Modified');
            reply.removeHeader('Expires');
        }
        return payload;
    });
};

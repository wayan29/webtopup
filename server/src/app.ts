import Fastify, { FastifyInstance } from 'fastify';
import cors from '@fastify/cors';
import cookie from '@fastify/cookie';
import helmet from '@fastify/helmet';
import fastifyStatic from '@fastify/static';
import multipart from '@fastify/multipart';
import path from 'path';
import apiV2ProxyRoutes from './routes/apiV2ProxyRoutes';
import { createCorsDelegator, getConfiguredCorsOrigins } from './utils/cors';
import { recordAdminAuditLog } from './services/adminAuditService';
import { applyApiV1DeprecationHeaders, blockApiV1WhenDisabled, logApiV1Usage } from './middlewares/apiV1Deprecation';
import { gatewayFastifyServerOptions, registerGatewayCorrelationLifecycle } from './utils/correlation';
import { isTrustedProxyHop } from './utils/requestIp';
import { registerSecurityBoundary } from './middlewares/securityBoundary';

// Keep document routes in sync with client/src/App.tsx, including protected deep links.
const SPA_ROUTE_PATTERNS = [
    /^\/$/, /^\/products\/?$/, /^\/order(?:\/[^/]+){0,2}\/?$/, /^\/check-transaction\/?$/,
    /^\/leaderboard\/?$/, /^\/articles(?:\/[^/]+)?\/?$/,
    /^\/(?:login|staff\/login|register)\/?$/,
    /^\/(?:deposit|redeem-voucher|credits|transactions|mutations|reports|settings|account|security\/sessions)\/?$/,
    /^\/dashboard(?:\/(?:history|mutation|report|deposit|check-transaction))?\/?$/,
    /^\/admin(?:\/(?:dashboard|sales-report|promo-report|notifications|vendors|vendor-health|rewards|deposits|products|catalog-audit|product-categories|product-operators(?:\/(?:create|edit\/[^/]+))?|product-types(?:\/(?:create|edit\/[^/]+))?|payment-categories|payment-methods|sliders|addons(?:\/(?:digiflazz|digiflazz-seller-center|digiflazz-seller|irs-seller|tokovoucher))?|margins|site-config|transactions(?:\/(?:manual|guest))?|users|vouchers|teams|audit-logs|security(?:\/sessions)?|profile|validation|flash-sales))?\/?$/,
];

export async function buildApp(): Promise<FastifyInstance> {
    const apiV2Prefix = '/api/v2';
    const configuredCorsOrigins = getConfiguredCorsOrigins();
    const app = Fastify({
        ...gatewayFastifyServerOptions(),
        trustProxy: isTrustedProxyHop,
        logger: true
    });

    app.log.info({ corsOrigins: Array.from(configuredCorsOrigins) }, 'Resolved CORS origin allowlist');

    registerGatewayCorrelationLifecycle(app);


    await app.register(cors, {
        delegator: createCorsDelegator(configuredCorsOrigins),
        credentials: true,
        exposedHeaders: ['x-trace-id', 'ETag', 'etag']
    });

    await app.register(cookie);

    await app.register(multipart, {
        limits: {
            fileSize: 5 * 1024 * 1024
        }
    });

    await app.register(helmet, {
        contentSecurityPolicy: {
            useDefaults: false,
            directives: {
                defaultSrc: ["'self'"],
                styleSrc: ["'self'", "'unsafe-inline'"],
                scriptSrc: ["'self'", 'https://challenges.cloudflare.com', 'https://static.cloudflareinsights.com/beacon.min.js', 'https://static.cloudflareinsights.com/beacon.min.js/'],
                frameSrc: ["'self'", 'https://challenges.cloudflare.com'],
                connectSrc: ["'self'", 'https://challenges.cloudflare.com', 'https://cloudflareinsights.com'],
                imgSrc: ["'self'", 'data:'],
                fontSrc: ["'self'"],
                baseUri: ["'self'"],
                formAction: ["'self'"],
                frameAncestors: ["'self'"],
                objectSrc: ["'none'"],
            }
        },
        // Turnstile uses a cross-origin iframe; do not require cross-origin isolation.
        crossOriginEmbedderPolicy: false,
        crossOriginOpenerPolicy: { policy: 'same-origin' },
        crossOriginResourcePolicy: { policy: 'same-origin' },
        hsts: process.env.NODE_ENV === 'production'
            ? {
                maxAge: 31536000,
                // Preserve existing subdomain coverage; preload still requires inventory and approval.
                includeSubDomains: true,
                preload: false,
            }
            : false,
        originAgentCluster: false,
    });
    registerSecurityBoundary(app, configuredCorsOrigins);

    app.addHook('onSend', async (_request, reply, payload) => {
        reply.header('Permissions-Policy', 'camera=(), microphone=(), geolocation=(), payment=(self)');
        return payload;
    });

    app.addContentTypeParser('application/json', { parseAs: 'buffer' }, (request, body, done) => {
        (request as { rawBody?: Buffer }).rawBody = Buffer.isBuffer(body) ? body : Buffer.from(body);
        try {
            done(null, JSON.parse(body.toString('utf8')));
        } catch (error) {
            const parseError = error as Error & { statusCode?: number };
            parseError.statusCode = 400;
            done(parseError, undefined);
        }
    });

    app.addHook('onResponse', async (request, reply) => {
        await recordAdminAuditLog(request, reply.statusCode);
        await logApiV1Usage(request, reply);
    });

    app.addHook('onRequest', applyApiV1DeprecationHeaders);
    app.addHook('onRequest', blockApiV1WhenDisabled);

    await app.register(apiV2ProxyRoutes, { prefix: apiV2Prefix });

    const uploadsPath = process.env.UPLOAD_DIR || path.join(__dirname, '../uploads');
    await app.register(fastifyStatic, {
        root: uploadsPath,
        prefix: '/uploads/',
        decorateReply: false
    });

    const clientDistPath = path.join(__dirname, '../../client/dist');
    await app.register(fastifyStatic, {
        root: clientDistPath,
        prefix: '/',
        decorateReply: true
    });

    app.setNotFoundHandler((request, reply) => {
        const pathname = new URL(request.raw.url || '/', 'http://localhost').pathname;
        if (pathname === '/v1' || pathname.startsWith('/v1/') || pathname.startsWith('/api/')) {
            return reply.status(404).send({ message: 'API route not found' });
        }
        if (SPA_ROUTE_PATTERNS.some((pattern) => pattern.test(pathname))) {
            return reply.sendFile('index.html');
        }
        if (!pathname.includes('.')) {
            return reply.code(404).sendFile('index.html');
        }
        return reply.code(404).type('text/plain; charset=utf-8').send('Not found');
    });

    return app;
}
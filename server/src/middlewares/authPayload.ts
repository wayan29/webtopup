import type { FastifyReply, FastifyRequest } from 'fastify';

const STRING_LIMITS: Record<string, number> = {
    email: 254, password: 1024, name: 200, deviceName: 200, turnstileToken: 2048,
};

// Validate before the limiter or upstream: arrays/objects must never reach string consumers.
export const requireAuthPayload = async (request: FastifyRequest, reply: FastifyReply) => {
    const body = request.body;
    const invalid = () => reply.code(400).send({ code: 'VALIDATION_ERROR', message: 'Data autentikasi tidak valid.' });
    if (!body || typeof body !== 'object' || Array.isArray(body)) return invalid();
    const fields = body as Record<string, unknown>;
    for (const [key, value] of Object.entries(fields)) {
        if (value === null) continue; // Matches optional Rust fields.
        if (key === 'rememberMe') {
            if (typeof value !== 'boolean') return invalid();
        } else if (key in STRING_LIMITS) {
            if (typeof value !== 'string' || value.length > STRING_LIMITS[key]) return invalid();
        } else if (typeof value === 'object') {
            return invalid();
        }
    }
};

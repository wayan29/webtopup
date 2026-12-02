import { FastifyRequest } from 'fastify';
import net from 'net';

export const normalizeIpAddress = (value: unknown) => (
    typeof value === 'string'
        ? value.trim().toLowerCase().replace(/^::ffff:/, '')
        : ''
);

// The deployed gateway accepts forwarding only from the local nginx hop.
// Private networks and Cloudflare-looking headers are not proof of proxy identity.
export const isTrustedProxyHop = (value: string) => {
    const ip = normalizeIpAddress(value);
    return ip === '127.0.0.1' || ip === '::1';
};

export const getRequestClientIp = (request: FastifyRequest) => {
    const socketIp = normalizeIpAddress(request.raw.socket.remoteAddress);
    if (!net.isIP(socketIp) || !isTrustedProxyHop(socketIp)) {
        return net.isIP(socketIp) ? socketIp : '';
    }

    // nginx replaces X-Forwarded-For with its verified real client address.
    // Walk from the socket side so a forged leftmost value is never preferred.
    const forwarded = request.headers['x-forwarded-for'];
    if (typeof forwarded !== 'string') return socketIp;
    const hops = forwarded.split(',').map(normalizeIpAddress);
    if (hops.some((hop) => !net.isIP(hop))) return socketIp;

    let clientIp = socketIp;
    for (let index = hops.length - 1; index >= 0 && isTrustedProxyHop(clientIp); index -= 1) {
        clientIp = hops[index];
    }
    return clientIp;
};

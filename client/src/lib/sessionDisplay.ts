export type SessionDisplayEntry = {
    sessionId: string;
    deviceName: string;
    detail: string;
    lastSeenLabel: string;
    createdLabel: string;
    current: boolean;
};

const UNKNOWN_DEVICE = 'Perangkat tidak diketahui';
const UNKNOWN_CONTEXT = 'Informasi perangkat tidak tercatat';

const nonemptyString = (value: unknown): string => (
    typeof value === 'string' ? value.trim() : ''
);

const timestampMs = (value: unknown): number | null => {
    if (typeof value === 'number' && Number.isFinite(value)) return value;
    if (typeof value === 'string' && /^\d+$/.test(value.trim())) {
        const parsed = Number(value);
        return Number.isFinite(parsed) ? parsed : null;
    }
    if (typeof value === 'string') {
        const parsed = Date.parse(value.trim());
        return Number.isFinite(parsed) ? parsed : null;
    }
    return null;
};

export function formatSessionTimestamp(value: unknown): string {
    const ms = timestampMs(value);
    if (ms === null) return 'Tidak diketahui';
    return new Date(ms).toLocaleString('id-ID', {
        dateStyle: 'medium',
        timeStyle: 'short',
    });
}

export function browserDeviceLabel(userAgent: string | null | undefined): string {
    const ua = nonemptyString(userAgent);
    if (!ua) return 'Perangkat ini';

    const browser = /Edg(?:e|A|iOS)?/u.test(ua)
        ? 'Microsoft Edge'
        : /OPR|Opera/u.test(ua)
            ? 'Opera'
            : /SamsungBrowser/u.test(ua)
                ? 'Samsung Internet'
                : /Firefox|FxiOS/u.test(ua)
                    ? 'Firefox'
                    : /Chrome|CriOS/u.test(ua)
                        ? 'Chrome'
                        : /Safari/u.test(ua)
                            ? 'Safari'
                            : '';
    const os = /Windows/u.test(ua)
        ? 'Windows'
        : /Android/u.test(ua)
            ? 'Android'
            : /iPhone|iPad|iPod/u.test(ua)
                ? 'iOS'
                : /Mac OS X|Macintosh/u.test(ua)
                    ? 'macOS'
                    : /Linux/u.test(ua)
                        ? 'Linux'
                        : '';

    if (browser && os) return `${browser} di ${os}`;
    return browser || os || 'Perangkat ini';
}

export function normalizeSessionEntry(value: unknown): SessionDisplayEntry | null {
    if (!value || typeof value !== 'object') return null;
    const raw = value as Record<string, unknown>;
    const sessionId = nonemptyString(raw.sessionId);
    if (!sessionId) return null;

    const storedDevice = nonemptyString(raw.deviceName);
    const deviceName = !storedDevice || storedDevice === 'Unknown device'
        ? UNKNOWN_DEVICE
        : storedDevice;
    const userAgent = nonemptyString(raw.userAgent);
    const ipAddress = nonemptyString(raw.ipAddress);
    const detail = [userAgent, ipAddress].filter(Boolean).join(' · ') || UNKNOWN_CONTEXT;

    return {
        sessionId,
        deviceName,
        detail,
        lastSeenLabel: formatSessionTimestamp(raw.lastSeenAt),
        createdLabel: formatSessionTimestamp(raw.createdAt),
        current: raw.isCurrent === true,
    };
}

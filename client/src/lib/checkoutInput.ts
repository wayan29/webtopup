export const DESTINATION_MAX_LENGTH = 120;
export const WHATSAPP_MAX_LENGTH = 32;

export type DestinationValidationKind = 'none' | 'freefire' | 'mobilelegends' | 'operator' | undefined;
export type DestinationInputType = 'number' | 'text' | 'email' | undefined;

const FORMATTED_PHONE = /^(?:\+62[ -]?)?(?:[0-9]|\([0-9]+\))(?:[ -]?(?:[0-9]|\([0-9]+\)))*$/u;

function phoneDigits(value: string): string | null {
    const phone = value.trim();
    if (!phone || phone.length > WHATSAPP_MAX_LENGTH || !FORMATTED_PHONE.test(phone)) return null;
    return phone.replace(/[^0-9]/g, '');
}

function isIndonesianMobileNumber(digits: string): boolean {
    const normalized = digits.startsWith('62') ? `0${digits.slice(2)}` : digits.startsWith('8') ? `0${digits}` : digits;
    return normalized.startsWith('08') && normalized.length >= 10 && normalized.length <= 15;
}

export function destinationError(
    value: string,
    kind?: DestinationValidationKind,
    inputType?: DestinationInputType,
): string | null {
    const destination = value.trim();
    if (!destination) return 'Masukkan ID atau nomor tujuan.';
    if ([...destination].length > DESTINATION_MAX_LENGTH) return `Tujuan maksimal ${DESTINATION_MAX_LENGTH} karakter.`;
    if ([...destination].some((character) => /[\u0000-\u001f\u007f-\u009f]/u.test(character))) {
        return 'Tujuan tidak boleh berisi karakter kontrol.';
    }

    if (kind === 'operator') {
        const digits = phoneDigits(destination);
        if (!digits || !isIndonesianMobileNumber(digits)) {
            return 'Masukkan nomor operator Indonesia yang valid (10–15 digit).';
        }
    } else if (kind === 'freefire' || kind === 'mobilelegends') {
        if (!/^\d{5,20}$/u.test(destination)) {
            return 'ID harus terdiri dari 5–20 digit.';
        }
    } else if (inputType === 'number' && !/^\d+$/u.test(destination)) {
        return 'Masukkan ID berupa angka.';
    } else if (inputType === 'email' && !/^[^\s@]+@[^\s@]+\.[^\s@]+$/u.test(destination)) {
        return 'Masukkan alamat email yang valid.';
    }
    return null;
}

export function secondaryTargetError(value: string, game?: 'freefire' | 'mobilelegends' | ''): string | null {
    const target = value.trim();
    if (!target) return 'Masukkan ID server atau zona.';
    const issue = destinationError(target);
    if (issue) return issue;
    if (game === 'mobilelegends' && !/^\d{1,10}$/u.test(target)) {
        return 'Zone ID harus terdiri dari 1–10 digit.';
    }
    return null;
}

export function whatsappError(value: string): string | null {
    const digits = phoneDigits(value);
    if (!digits || !isIndonesianMobileNumber(digits)) {
        return 'Masukkan nomor WhatsApp Indonesia yang valid (10–15 digit).';
    }
    return null;
}

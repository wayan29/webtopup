import assert from 'node:assert/strict';
import test from 'node:test';
import { destinationError, normalizeMobile, secondaryTargetError, whatsappError } from './checkoutInput.ts';

test('generic destination accepts text IDs up to 120 characters', () => {
    assert.equal(destinationError(' player-123 '), null);
    assert.equal(destinationError('é'.repeat(120)), null);
    assert.equal(destinationError('é'.repeat(121)), 'Tujuan maksimal 120 karakter.');
    assert.equal(destinationError('  '), 'Masukkan ID atau nomor tujuan.');
    assert.equal(destinationError('player\n123'), 'Tujuan tidak boleh berisi karakter kontrol.');
});

test('operator destination follows Indonesian phone normalization and length rules', () => {
    for (const phone of ['081234567890', '+62 812-3456-7890', '6281234567890', '81234567890']) {
        assert.equal(destinationError(phone, 'operator'), null);
        assert.equal(normalizeMobile(phone), '081234567890');
    }
    for (const phone of ['1', '081234567', '0812345678901234', '02123456789', '08abc4567890', '0812.3456.7890']) {
        assert.equal(destinationError(phone, 'operator'), 'Masukkan nomor operator Indonesia yang valid (10–15 digit).');
    }
});

test('game destination requires 5–20 ASCII digits; generic text and email types are respected', () => {
    for (const kind of ['freefire', 'mobilelegends'] as const) {
        assert.equal(destinationError('12345', kind), null);
        assert.equal(destinationError('1'.repeat(20), kind), null);
        assert.equal(destinationError('1234', kind), 'ID harus terdiri dari 5–20 digit.');
        assert.equal(destinationError('1'.repeat(21), kind), 'ID harus terdiri dari 5–20 digit.');
        assert.equal(destinationError('１２３４５６', kind), 'ID harus terdiri dari 5–20 digit.');
    }
    assert.equal(destinationError('player-name', undefined, 'text'), null);
    assert.equal(destinationError('12345', undefined, 'number'), null);
    assert.equal(destinationError('player-name', undefined, 'number'), 'Masukkan ID berupa angka.');
    assert.equal(destinationError('member@example.test', undefined, 'email'), null);
    assert.equal(destinationError('not-an-email', undefined, 'email'), 'Masukkan alamat email yang valid.');
});

test('Mobile Legends zone IDs require 1–10 ASCII digits', () => {
    assert.equal(secondaryTargetError('1', 'mobilelegends'), null);
    assert.equal(secondaryTargetError('1234567890', 'mobilelegends'), null);
    assert.equal(secondaryTargetError('', 'mobilelegends'), 'Masukkan ID server atau zona.');
    assert.equal(secondaryTargetError('12345678901', 'mobilelegends'), 'Zone ID harus terdiri dari 1–10 digit.');
    assert.equal(secondaryTargetError('12a', 'mobilelegends'), 'Zone ID harus terdiri dari 1–10 digit.');
    assert.equal(secondaryTargetError('１２３', 'mobilelegends'), 'Zone ID harus terdiri dari 1–10 digit.');
});

test('WhatsApp follows Indonesian mobile normalization and only allows expected separators', () => {
    for (const phone of ['081234567890', '+62 (812) 3456-7890', '6281234567890', '81234567890']) {
        assert.equal(whatsappError(phone), null);
    }
    for (const phone of ['', 'abc', '12345678', '1234567', '1'.repeat(21), '02123456789', '0812345678901234', '0812ABC7890', '0812.3456.7890', '++62812345678', '0812/345678', '+62 (812 3456-7890', '(812) 3456-7890-', '+081234567890']) {
        assert.equal(whatsappError(phone), 'Masukkan nomor WhatsApp Indonesia yang valid (10–15 digit).');
    }
});

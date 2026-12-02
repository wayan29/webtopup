import createDOMPurify from 'dompurify';
import type { Config } from 'dompurify';

const purifier = createDOMPurify(window);

const richHtmlConfig: Config = {
    ALLOWED_TAGS: [
        'a', 'abbr', 'b', 'blockquote', 'br', 'caption', 'code', 'col', 'colgroup',
        'dd', 'del', 'details', 'div', 'dl', 'dt', 'em', 'figcaption', 'figure',
        'h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'hr', 'i', 'img', 'ins', 'kbd',
        'li', 'mark', 'ol', 'p', 'pre', 's', 'samp', 'small', 'span', 'strong',
        'sub', 'summary', 'sup', 'table', 'tbody', 'td', 'tfoot', 'th', 'thead',
        'time', 'tr', 'u', 'ul', 'var',
    ],
    ALLOWED_ATTR: [
        'alt', 'cite', 'colspan', 'datetime', 'dir', 'height', 'href', 'lang',
        'reversed', 'rowspan', 'scope', 'span', 'src', 'start', 'title', 'value', 'width',
    ],
    ALLOW_ARIA_ATTR: false,
    ALLOW_DATA_ATTR: false,
    RETURN_TRUSTED_TYPE: false,
};

// Rich content needs only web images and web/contact links, not embedded data.
purifier.addHook('uponSanitizeAttribute', (node, attribute) => {
    if (!['href', 'src', 'cite'].includes(attribute.attrName)) return;

    try {
        const url = new URL(attribute.attrValue, window.location.href);
        const isWebUrl = url.protocol === 'http:' || url.protocol === 'https:';
        const isContactLink = node.nodeName === 'A' && attribute.attrName === 'href'
            && (url.protocol === 'mailto:' || url.protocol === 'tel:');
        attribute.keepAttr = isWebUrl || isContactLink;
    } catch {
        attribute.keepAttr = false;
    }
});

purifier.addHook('afterSanitizeAttributes', (node) => {
    // Retain the Rust API's link protection without accepting arbitrary rel values.
    if (node.nodeName === 'A' && node.hasAttribute('href')) {
        node.setAttribute('rel', 'noopener noreferrer');
    }
});

export function sanitizeRichHtml(value: string, preserveNewlines = false): string {
    // Transform before sanitizing; never mutate the sanitized HTML afterwards.
    const html = preserveNewlines ? value.replace(/\r\n?|\n/g, '<br>') : value;
    return purifier.sanitize(html, richHtmlConfig);
}

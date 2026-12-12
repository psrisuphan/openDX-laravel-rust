import fs from 'node:fs';
import path from 'node:path';
import process from 'node:process';

const ROOT = process.cwd();
const SRC_DIR = path.join(ROOT, 'src');
const SERVER_MESSAGES_PATH = path.join(ROOT, 'resources/js/i18n/serverMessages.ts');

const REQUIRED_FRAMEWORK_MESSAGES = [
    'Too Many Attempts.',
    'Unauthenticated.',
    'Page Expired',
    'Not Found',
    'Forbidden',
    'Payload Too Large',
    'Server Error',
    'The icon field is required.',
    'The color field is required.',
];

function walkRustFiles(dir) {
    const files = [];
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
        const fullPath = path.join(dir, entry.name);
        if (entry.isDirectory()) {
            files.push(...walkRustFiles(fullPath));
        } else if (entry.isFile() && entry.name.endsWith('.rs')) {
            files.push(fullPath);
        }
    }
    return files;
}

/** Strips `#[cfg(test)]` modules and comments while keeping line indices stable for diagnostics. */
function stripTestsAndComments(source) {
    let cleaned = '';
    let i = 0;
    let inString = false;
    let inLineComment = false;
    let inBlockComment = 0;

    // First strip comments without removing newlines so line numbers stay accurate.
    while (i < source.length) {
        const ch = source[i];
        const next = source[i + 1];

        if (inLineComment) {
            if (ch === '\n') {
                inLineComment = false;
                cleaned += '\n';
            }
            i += 1;
            continue;
        }
        if (inBlockComment > 0) {
            if (ch === '/' && next === '*') {
                inBlockComment += 1;
                i += 2;
                continue;
            }
            if (ch === '*' && next === '/') {
                inBlockComment -= 1;
                i += 2;
                continue;
            }
            if (ch === '\n') {
                cleaned += '\n';
            }
            i += 1;
            continue;
        }
        if (inString) {
            cleaned += ch;
            if (ch === '\\' && i + 1 < source.length) {
                cleaned += source[i + 1];
                i += 2;
                continue;
            }
            if (ch === '"') {
                inString = false;
            }
            i += 1;
            continue;
        }

        if (ch === '/' && next === '/') {
            inLineComment = true;
            i += 2;
            continue;
        }
        if (ch === '/' && next === '*') {
            inBlockComment = 1;
            i += 2;
            continue;
        }
        if (ch === '"') {
            inString = true;
            cleaned += ch;
            i += 1;
            continue;
        }

        cleaned += ch;
        i += 1;
    }

    // Remove `#[cfg(test)] ... { ... }` blocks (typically at the bottom of a file).
    const testAttr = /#\[cfg\(test\)\]/g;
    let result = cleaned;
    let match;
    while ((match = testAttr.exec(result)) !== null) {
        const start = match.index;
        const braceStart = result.indexOf('{', start);
        if (braceStart === -1) {
            break;
        }
        let depth = 0;
        let end = braceStart;
        let str = false;
        while (end < result.length) {
            const c = result[end];
            if (str) {
                if (c === '\\') {
                    end += 2;
                    continue;
                }
                if (c === '"') {
                    str = false;
                }
                end += 1;
                continue;
            }
            if (c === '"') {
                str = true;
            } else if (c === '{') {
                depth += 1;
            } else if (c === '}') {
                depth -= 1;
                if (depth === 0) {
                    end += 1;
                    break;
                }
            }
            end += 1;
        }
        const newlines = result.slice(start, end).replace(/[^\n]/g, '');
        result = result.slice(0, start) + newlines + result.slice(end);
        testAttr.lastIndex = start + newlines.length;
    }

    return result;
}

function unescapeStringLiteral(raw) {
    return raw.replace(/\\(["'\\ntr])/g, (_, ch) => {
        if (ch === 'n') return '\n';
        if (ch === 't') return '\t';
        if (ch === 'r') return '\r';
        return ch;
    });
}

function lineNumberAt(text, index) {
    let line = 1;
    for (let i = 0; i < index; i += 1) {
        if (text[i] === '\n') {
            line += 1;
        }
    }
    return line;
}

function extractRustMessages(filePath) {
    const raw = fs.readFileSync(filePath, 'utf8');
    const code = stripTestsAndComments(raw);
    const rel = path.relative(ROOT, filePath);

    // Collect file-local `const NAME: &str = "...";` string constants.
    const constants = new Map();
    const constRegex = /const\s+([A-Z][A-Z0-9_]*)\s*:\s*&str\s*=\s*"((?:[^"\\]|\\.)*)"\s*;/g;
    for (const match of code.matchAll(constRegex)) {
        constants.set(match[1], unescapeStringLiteral(match[2]));
    }

    const found = [];
    const record = (message, index) => {
        found.push({ message, location: `${rel}:${lineNumberAt(code, index)}` });
    };

    const literalPatterns = [
        // invalid!(field => "...")
        /\binvalid!\(\s*[a-zA-Z0-9_]+\s*=>\s*"((?:[^"\\]|\\.)*)"\s*\)/g,
        // errors.add("field", "...")
        /\berrors\.add\(\s*"[^"]*"\s*,\s*"((?:[^"\\]|\\.)*)"\s*\)/g,
        // Err("...") or Ok(Err("..."))
        /\bErr\(\s*"((?:[^"\\]|\\.)*)"\s*\)/g,
        // SearchState::Invalid("..."), TagFilterState::Invalid("...")
        /\bInvalid\(\s*"((?:[^"\\]|\\.)*)"\s*\)/g,
        // Redirect::...with("status", "...")
        /\.with\(\s*"status"\s*,\s*"((?:[^"\\]|\\.)*)"\s*\)/g,
        // Outcome::Variant => "..." (matched into status flash)
        /\b\w*Outcome::\w+\s*=>\s*"((?:[^"\\]|\\.)*)"/g,
        // abort_with(status, "...")
        /\babort_with\(\s*\d+\s*,\s*"((?:[^"\\]|\\.)*)"\s*\)/g,
        // ResolvedPeriod error: Some("...".to_owned())
        /\bSome\(\s*"((?:[^"\\]|\\.)*)"\.to_owned\(\)\s*\)/g,
    ];

    for (const pattern of literalPatterns) {
        for (const match of code.matchAll(pattern)) {
            record(unescapeStringLiteral(match[1]), match.index);
        }
    }

    const constRefPatterns = [
        /\binvalid!\(\s*[a-zA-Z0-9_]+\s*=>\s*([A-Z][A-Z0-9_]*)\s*\)/g,
        /\bErr\(\s*([A-Z][A-Z0-9_]*)\s*\)/g,
        /\.ok_or\(\s*([A-Z][A-Z0-9_]*)\s*\)/g,
    ];

    for (const pattern of constRefPatterns) {
        for (const match of code.matchAll(pattern)) {
            const value = constants.get(match[1]);
            if (value !== undefined) {
                record(value, match.index);
            }
        }
    }

    return found;
}

function parseServerMessagesMap(tsSource) {
    const startMarker = 'export const SERVER_MESSAGES_TH: Record<string, string> = {';
    const startIdx = tsSource.indexOf(startMarker);
    if (startIdx === -1) {
        throw new Error(`Could not locate SERVER_MESSAGES_TH in ${SERVER_MESSAGES_PATH}`);
    }
    const endIdx = tsSource.indexOf('\n};', startIdx);
    if (endIdx === -1) {
        throw new Error(`Could not locate closing brace of SERVER_MESSAGES_TH in ${SERVER_MESSAGES_PATH}`);
    }

    const block = tsSource.slice(startIdx + startMarker.length, endIdx);
    const entries = new Map();
    const entryRegex =
        /(?:'((?:[^'\\]|\\.)*)'|"((?:[^"\\]|\\.)*)"|([A-Za-z_$][A-Za-z0-9_$]*))\s*:\s*(?:\n\s*)?(?:'((?:[^'\\]|\\.)*)'|"((?:[^"\\]|\\.)*)")\s*,/g;
    for (const match of block.matchAll(entryRegex)) {
        const key = unescapeStringLiteral(match[1] ?? match[2] ?? match[3]);
        const value = unescapeStringLiteral(match[4] ?? match[5]);
        entries.set(key, value);
    }
    return entries;
}

function main() {
    const tsSource = fs.readFileSync(SERVER_MESSAGES_PATH, 'utf8');
    const translations = parseServerMessagesMap(tsSource);

    const rustFiles = walkRustFiles(SRC_DIR);
    const extracted = new Map();
    for (const file of rustFiles) {
        for (const { message, location } of extractRustMessages(file)) {
            const locations = extracted.get(message) ?? [];
            locations.push(location);
            extracted.set(message, locations);
        }
    }

    const missing = [];
    for (const [message, locations] of extracted.entries()) {
        const translated = translations.get(message);
        if (!translated || translated.trim().length === 0) {
            missing.push(`  - ${JSON.stringify(message)} (from ${locations.join(', ')})`);
        }
    }

    for (const fwMessage of REQUIRED_FRAMEWORK_MESSAGES) {
        const translated = translations.get(fwMessage);
        if (!translated || translated.trim().length === 0) {
            missing.push(`  - ${JSON.stringify(fwMessage)} (required laravel-rust framework message)`);
        }
    }

    const expectedKeys = new Set([...extracted.keys(), ...REQUIRED_FRAMEWORK_MESSAGES]);
    const orphaned = [];
    for (const key of translations.keys()) {
        if (!expectedKeys.has(key)) {
            orphaned.push(`  - ${JSON.stringify(key)}`);
        }
    }

    if (missing.length > 0 || orphaned.length > 0) {
        if (missing.length > 0) {
            console.error(
                'Server-message i18n drift detected! Missing Thai translations in resources/js/i18n/serverMessages.ts:',
            );
            console.error(missing.join('\n'));
        }
        if (orphaned.length > 0) {
            console.error(
                'Orphaned keys in resources/js/i18n/serverMessages.ts (no matching Rust or framework message):',
            );
            console.error(orphaned.join('\n'));
        }
        process.exit(1);
    }

    console.log(
        `pass: All ${extracted.size} Rust messages and ${REQUIRED_FRAMEWORK_MESSAGES.length} framework messages have Thai translations in serverMessages.ts`,
    );
}

main();

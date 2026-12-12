import {
    createContext,
    createElement,
    useCallback,
    useContext,
    useEffect,
    useMemo,
    useState,
    type ReactNode,
} from 'react';
import { en, type Messages } from './en';
import { translateServerMessage as translateServerMessageForLocale } from './serverMessages';
import { th } from './th';

export type Locale = 'en' | 'th';

export const LOCALE_STORAGE_KEY = 'opendx.locale';
export const LOCALE_OPTIONS: readonly Locale[] = ['en', 'th'];

type LeafPaths<T, Prefix extends string = ''> = {
    [K in keyof T & string]: T[K] extends string ? `${Prefix}${K}` : LeafPaths<T[K], `${Prefix}${K}.`>;
}[keyof T & string];

export type MessageKey = LeafPaths<Messages>;
export type MessageParams = Record<string, string | number>;

const DICTIONARIES: Record<Locale, Messages> = { en, th };

export function parseLocale(raw: string | null | undefined): Locale | null {
    if (raw === 'en' || raw === 'th') {
        return raw;
    }
    return null;
}

/**
 * Detects the default UI locale from the browser's primary language (FR-ST-01).
 * Matches BCP 47 primary subtag `th` (e.g. `th`, `th-TH`), falling back to `en`.
 */
export function detectBrowserLocale(languages?: readonly string[], fallbackLanguage?: string): Locale {
    const resolvedLanguages =
        languages ??
        (typeof navigator !== 'undefined' && Array.isArray(navigator.languages) ? navigator.languages : []);
    const resolvedFallback = fallbackLanguage ?? (typeof navigator !== 'undefined' ? (navigator.language ?? '') : '');
    const primary =
        resolvedLanguages.find((lang) => typeof lang === 'string' && lang.trim().length > 0) ?? resolvedFallback;
    return /^th(?:-|$)/i.test(primary.trim()) ? 'th' : 'en';
}

export function readStoredLocale(): Locale {
    if (typeof window !== 'undefined') {
        try {
            const stored = parseLocale(window.localStorage.getItem(LOCALE_STORAGE_KEY));
            if (stored) {
                return stored;
            }
        } catch {
            // Fall through to browser detection when storage is restricted.
        }
    }
    return detectBrowserLocale();
}

export function writeStoredLocale(locale: Locale): void {
    if (typeof window === 'undefined') {
        return;
    }
    try {
        window.localStorage.setItem(LOCALE_STORAGE_KEY, locale);
    } catch {
        // Ignore storage write errors (e.g. Safari Private Mode).
    }
}

export function applyDocumentLang(locale: Locale): void {
    if (typeof document !== 'undefined') {
        document.documentElement.lang = locale;
    }
}

export function getMessages(locale: Locale): Messages {
    return DICTIONARIES[locale];
}

export function lookupMessage(messages: Messages, key: MessageKey): string {
    let current: unknown = messages;
    for (const segment of key.split('.')) {
        if (current && typeof current === 'object' && segment in current) {
            current = (current as Record<string, unknown>)[segment];
        } else {
            return key;
        }
    }
    return typeof current === 'string' ? current : key;
}

export function formatMessage(template: string, params?: MessageParams): string {
    if (!params) {
        return template;
    }
    return template.replace(/\{([a-zA-Z0-9_]+)\}/g, (match, name: string) =>
        Object.hasOwn(params, name) ? String(params[name]) : match,
    );
}

export function translate(locale: Locale, key: MessageKey, params?: MessageParams): string {
    return formatMessage(lookupMessage(DICTIONARIES[locale], key), params);
}

export interface I18nContextValue {
    locale: Locale;
    setLocale: (next: Locale) => void;
    t: (key: MessageKey, params?: MessageParams) => string;
    translateServerMessage: (message: string) => string;
}

const I18nContext = createContext<I18nContextValue>({
    locale: 'en',
    setLocale: () => {},
    t: (key, params) => translate('en', key, params),
    translateServerMessage: (message) => message,
});

export function I18nProvider({ children }: { children: ReactNode }) {
    const [locale, setLocaleState] = useState<Locale>(() => readStoredLocale());

    useEffect(() => {
        applyDocumentLang(locale);
    }, [locale]);

    useEffect(() => {
        if (typeof window === 'undefined') {
            return;
        }
        const handleStorage = (event: StorageEvent) => {
            if (event.key === LOCALE_STORAGE_KEY || event.key === null) {
                setLocaleState(readStoredLocale());
            }
        };
        window.addEventListener('storage', handleStorage);
        return () => window.removeEventListener('storage', handleStorage);
    }, []);

    const setLocale = useCallback((next: Locale) => {
        writeStoredLocale(next);
        applyDocumentLang(next);
        setLocaleState(next);
    }, []);

    const t = useCallback((key: MessageKey, params?: MessageParams) => translate(locale, key, params), [locale]);
    const translateServerMessage = useCallback(
        (message: string) => translateServerMessageForLocale(message, locale),
        [locale],
    );

    const value = useMemo<I18nContextValue>(
        () => ({ locale, setLocale, t, translateServerMessage }),
        [locale, setLocale, t, translateServerMessage],
    );

    return createElement(I18nContext.Provider, { value }, children);
}

export function useI18n(): I18nContextValue {
    return useContext(I18nContext);
}

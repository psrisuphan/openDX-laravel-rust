import { useEffect, useState } from 'react';

export type ThemePreference = 'system' | 'light' | 'dark';
export type ResolvedTheme = 'light' | 'dark';

export const THEME_STORAGE_KEY = 'opendx.theme';
export const THEME_COLOR_LIGHT = '#ffffff';
export const THEME_COLOR_DARK = '#020617';
export const THEME_OPTIONS: readonly ThemePreference[] = ['system', 'light', 'dark'];

type ThemeListener = () => void;
const listeners = new Set<ThemeListener>();
let activePreference: ThemePreference | null = null;

export function parseThemePreference(raw: string | null | undefined): ThemePreference {
    if (raw === 'light' || raw === 'dark' || raw === 'system') {
        return raw;
    }
    return 'system';
}

export function resolveTheme(preference: ThemePreference, systemPrefersDark: boolean): ResolvedTheme {
    if (preference === 'dark') {
        return 'dark';
    }
    if (preference === 'light') {
        return 'light';
    }
    return systemPrefersDark ? 'dark' : 'light';
}

export function systemPrefersDark(): boolean {
    if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') {
        return false;
    }
    return window.matchMedia('(prefers-color-scheme: dark)').matches;
}

export function readStoredTheme(): ThemePreference {
    if (typeof window === 'undefined') {
        return 'system';
    }
    try {
        return parseThemePreference(window.localStorage.getItem(THEME_STORAGE_KEY));
    } catch {
        return 'system';
    }
}

export function currentThemePreference(): ThemePreference {
    if (activePreference === null) {
        activePreference = readStoredTheme();
    }
    return activePreference;
}

export function writeStoredTheme(preference: ThemePreference): void {
    if (typeof window === 'undefined') {
        return;
    }
    try {
        window.localStorage.setItem(THEME_STORAGE_KEY, preference);
    } catch {
        // Ignore storage write errors (e.g. Safari Private Mode or disabled storage).
    }
}

export function applyTheme(preference: ThemePreference): ResolvedTheme {
    const resolved = resolveTheme(preference, systemPrefersDark());
    if (typeof document !== 'undefined') {
        document.documentElement.classList.toggle('dark', resolved === 'dark');
        const meta = document.querySelector('meta[name="theme-color"]');
        if (meta) {
            meta.setAttribute('content', resolved === 'dark' ? THEME_COLOR_DARK : THEME_COLOR_LIGHT);
        }
    }
    return resolved;
}

function notifyThemeListeners(): void {
    for (const listener of listeners) {
        listener();
    }
}

export function setThemePreference(preference: ThemePreference): ResolvedTheme {
    activePreference = preference;
    writeStoredTheme(preference);
    const resolved = applyTheme(preference);
    notifyThemeListeners();
    return resolved;
}

/**
 * Applies the stored theme and listens for OS color-scheme changes and cross-tab localStorage updates
 * so `'system'` preference updates live without reloading (FR-ST-02, FR-ST-03).
 */
export function initThemeSync(): () => void {
    if (typeof window === 'undefined') {
        return () => {};
    }

    activePreference = readStoredTheme();
    applyTheme(activePreference);

    const mediaQuery =
        typeof window.matchMedia === 'function' ? window.matchMedia('(prefers-color-scheme: dark)') : null;
    const handleMediaChange = () => {
        if (currentThemePreference() === 'system') {
            applyTheme('system');
            notifyThemeListeners();
        }
    };

    const handleStorage = (event: StorageEvent) => {
        if (event.key === THEME_STORAGE_KEY || event.key === null) {
            activePreference = readStoredTheme();
            applyTheme(activePreference);
            notifyThemeListeners();
        }
    };

    mediaQuery?.addEventListener('change', handleMediaChange);
    window.addEventListener('storage', handleStorage);

    return () => {
        mediaQuery?.removeEventListener('change', handleMediaChange);
        window.removeEventListener('storage', handleStorage);
    };
}

export function useTheme(): {
    preference: ThemePreference;
    resolvedTheme: ResolvedTheme;
    setPreference: (next: ThemePreference) => void;
} {
    const [preference, setPreferenceState] = useState<ThemePreference>(() => currentThemePreference());
    const [resolvedTheme, setResolvedTheme] = useState<ResolvedTheme>(() =>
        resolveTheme(currentThemePreference(), systemPrefersDark()),
    );

    useEffect(() => {
        const sync = () => {
            const current = currentThemePreference();
            setPreferenceState(current);
            setResolvedTheme(resolveTheme(current, systemPrefersDark()));
        };
        listeners.add(sync);
        sync();
        return () => {
            listeners.delete(sync);
        };
    }, []);

    function setPreference(next: ThemePreference) {
        setThemePreference(next);
    }

    return { preference, resolvedTheme, setPreference };
}

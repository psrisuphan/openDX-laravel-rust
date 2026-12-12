import { Link, useForm } from '@inertiajs/react';
import { type FormEvent, useEffect, useMemo, useState } from 'react';
import { FieldError } from '../components/FormControls';
import { Workspace } from '../components/Workspace';
import { detectDeviceTimezone, SETTINGS_HUB_LINKS, supportedTimezones } from '../settings';
import { THEME_OPTIONS, useTheme, type ThemePreference } from '../theme';

const THEME_LABELS: Record<ThemePreference, string> = {
    system: 'System',
    light: 'Light',
    dark: 'Dark',
};

interface Props {
    timezone: string;
}

export default function Settings({ timezone }: Props) {
    const { preference: themePreference, setPreference: setThemePreference } = useTheme();
    const [deviceTimezone] = useState<string | null>(() => detectDeviceTimezone());
    const timezoneOptions = useMemo(() => supportedTimezones(timezone), [timezone]);

    const form = useForm({
        timezone,
    });

    useEffect(() => {
        form.setData('timezone', timezone);
    }, [timezone]);

    function submitTimezone(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        form.put('/settings/timezone', { preserveScroll: true });
    }

    function useDeviceTimezone() {
        if (deviceTimezone) {
            form.setData('timezone', deviceTimezone);
        }
    }

    return (
        <Workspace title="Settings">
            <div className="space-y-8">
                <section className="card space-y-4">
                    <h2 className="section-title mb-0">Theme</h2>
                    <p className="muted-text">
                        Stored on this device only. System follows your operating system appearance automatically.
                    </p>
                    <div className="filter-tabs" role="group" aria-label="Theme">
                        {THEME_OPTIONS.map((option) => (
                            <button
                                key={option}
                                type="button"
                                className="filter-tab"
                                aria-pressed={themePreference === option}
                                onClick={() => setThemePreference(option)}
                            >
                                {THEME_LABELS[option]}
                            </button>
                        ))}
                    </div>
                </section>

                <section className="card space-y-4">
                    <h2 className="section-title mb-0">Timezone</h2>
                    <p className="muted-text">
                        Synced across your devices. Changing timezone immediately affects date display, period
                        boundaries, and new expenses or recurring occurrences. Existing pending items keep their
                        original due time; recurring occurrences always display their scheduled date.
                    </p>
                    <form onSubmit={submitTimezone} className="space-y-4">
                        <div>
                            <label className="field-label">
                                Account timezone (IANA)
                                <select
                                    className="field-input"
                                    value={form.data.timezone}
                                    onChange={(event) => form.setData('timezone', event.target.value)}
                                >
                                    {timezoneOptions.map((zone) => (
                                        <option key={zone} value={zone}>
                                            {zone}
                                        </option>
                                    ))}
                                </select>
                            </label>
                            <FieldError message={form.errors.timezone} />
                        </div>

                        <div className="flex flex-wrap items-center gap-3">
                            <button type="submit" className="btn-primary" disabled={form.processing}>
                                Save timezone
                            </button>
                            {deviceTimezone && (
                                <button
                                    type="button"
                                    className="btn"
                                    disabled={form.processing || form.data.timezone === deviceTimezone}
                                    onClick={useDeviceTimezone}
                                >
                                    Use device timezone ({deviceTimezone})
                                </button>
                            )}
                        </div>
                    </form>
                </section>

                <section className="card space-y-3">
                    <h2 className="section-title mb-0">Manage</h2>
                    <ul>
                        {SETTINGS_HUB_LINKS.map((item) => (
                            <li key={item.href} className="list-row first:border-t-0 first:pt-0 last:pb-0">
                                <Link href={item.href} className="flex min-h-11 flex-col justify-center gap-0.5 py-1">
                                    <span className="font-medium underline underline-offset-4">{item.label}</span>
                                    <span className="muted-text">{item.description}</span>
                                </Link>
                            </li>
                        ))}
                    </ul>
                </section>
            </div>
        </Workspace>
    );
}

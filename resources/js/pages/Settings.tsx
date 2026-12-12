import { Link, useForm } from '@inertiajs/react';
import { type FormEvent, useEffect, useMemo, useState } from 'react';
import { FieldError } from '../components/FormControls';
import { Workspace } from '../components/Workspace';
import { LOCALE_OPTIONS, useI18n } from '../i18n';
import {
    detectDeviceTimezone,
    LOCALE_LABEL_KEYS,
    matchingTimezoneOption,
    sameTimezone,
    SETTINGS_HUB_LINKS,
    supportedTimezones,
    THEME_LABEL_KEYS,
} from '../settings';
import { THEME_OPTIONS, useTheme } from '../theme';

interface Props {
    timezone: string;
}

export default function Settings({ timezone }: Props) {
    const { locale, setLocale, t } = useI18n();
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

    function applyDeviceTimezone() {
        if (deviceTimezone) {
            form.setData('timezone', matchingTimezoneOption(timezoneOptions, deviceTimezone));
        }
    }

    return (
        <Workspace title={t('settings.title')}>
            <div className="space-y-8">
                <section className="card space-y-4">
                    <h2 className="section-title mb-0">{t('settings.language.heading')}</h2>
                    <p className="muted-text">{t('settings.language.description')}</p>
                    <div className="filter-tabs" role="group" aria-label={t('settings.language.heading')}>
                        {LOCALE_OPTIONS.map((option) => (
                            <button
                                key={option}
                                type="button"
                                className="filter-tab"
                                aria-pressed={locale === option}
                                onClick={() => setLocale(option)}
                            >
                                {t(LOCALE_LABEL_KEYS[option])}
                            </button>
                        ))}
                    </div>
                </section>

                <section className="card space-y-4">
                    <h2 className="section-title mb-0">{t('settings.theme.heading')}</h2>
                    <p className="muted-text">{t('settings.theme.description')}</p>
                    <div className="filter-tabs" role="group" aria-label={t('settings.theme.heading')}>
                        {THEME_OPTIONS.map((option) => (
                            <button
                                key={option}
                                type="button"
                                className="filter-tab"
                                aria-pressed={themePreference === option}
                                onClick={() => setThemePreference(option)}
                            >
                                {t(THEME_LABEL_KEYS[option])}
                            </button>
                        ))}
                    </div>
                </section>

                <section className="card space-y-4">
                    <h2 className="section-title mb-0">{t('settings.timezone.heading')}</h2>
                    <p className="muted-text">{t('settings.timezone.description')}</p>
                    <form onSubmit={submitTimezone} className="space-y-4">
                        <div>
                            <label className="field-label">
                                {t('settings.timezone.label')}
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
                                {t('settings.timezone.save')}
                            </button>
                            {deviceTimezone && (
                                <button
                                    type="button"
                                    className="btn"
                                    disabled={form.processing || sameTimezone(form.data.timezone, deviceTimezone)}
                                    onClick={applyDeviceTimezone}
                                >
                                    {t('settings.timezone.useDevice', { timezone: deviceTimezone })}
                                </button>
                            )}
                        </div>
                    </form>
                </section>

                <section className="card space-y-3">
                    <h2 className="section-title mb-0">{t('settings.manage.heading')}</h2>
                    <ul>
                        {SETTINGS_HUB_LINKS.map((item) => (
                            <li key={item.href} className="list-row first:border-t-0 first:pt-0 last:pb-0">
                                <Link href={item.href} className="flex min-h-11 flex-col justify-center gap-0.5 py-1">
                                    <span className="font-medium underline underline-offset-4">{t(item.labelKey)}</span>
                                    <span className="muted-text">{t(item.descriptionKey)}</span>
                                </Link>
                            </li>
                        ))}
                    </ul>
                </section>
            </div>
        </Workspace>
    );
}

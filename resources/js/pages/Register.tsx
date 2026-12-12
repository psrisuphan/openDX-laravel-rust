import { Link, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';
import { EMAIL_RULE, PASSWORD_RULE, USERNAME_RULE } from '../auth';
import { AuthLayout } from '../components/AuthLayout';
import { FieldError } from '../components/FormControls';

export default function Register() {
    const form = useForm({
        username: '',
        email: '',
        password: '',
        password_confirmation: '',
    });

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        form.post('/register', {
            onFinish: () => form.reset('password', 'password_confirmation'),
        });
    }

    return (
        <AuthLayout title="Create account">
            <form onSubmit={submit} className="card space-y-4">
                <div>
                    <label className="field-label">
                        Username
                        <input
                            className="field-input"
                            type="text"
                            autoComplete="username"
                            autoCapitalize="none"
                            maxLength={30}
                            value={form.data.username}
                            onChange={(event) => form.setData('username', event.target.value)}
                            required
                        />
                    </label>
                    <p className="muted-text mt-1">{USERNAME_RULE}</p>
                    <FieldError message={form.errors.username} />
                </div>

                <div>
                    <label className="field-label">
                        Email
                        <input
                            className="field-input"
                            type="email"
                            autoComplete="email"
                            maxLength={254}
                            value={form.data.email}
                            onChange={(event) => form.setData('email', event.target.value)}
                            required
                        />
                    </label>
                    <p className="muted-text mt-1">{EMAIL_RULE}</p>
                    <FieldError message={form.errors.email} />
                </div>

                <div>
                    <label className="field-label">
                        Password
                        <input
                            className="field-input"
                            type="password"
                            autoComplete="new-password"
                            maxLength={128}
                            value={form.data.password}
                            onChange={(event) => form.setData('password', event.target.value)}
                            required
                        />
                    </label>
                    <p className="muted-text mt-1">{PASSWORD_RULE}</p>
                    <FieldError message={form.errors.password} />
                </div>

                <div>
                    <label className="field-label">
                        Confirm password
                        <input
                            className="field-input"
                            type="password"
                            autoComplete="new-password"
                            maxLength={128}
                            value={form.data.password_confirmation}
                            onChange={(event) => form.setData('password_confirmation', event.target.value)}
                            required
                        />
                    </label>
                    <FieldError message={form.errors.password_confirmation} />
                </div>

                <button type="submit" className="btn-primary w-full" disabled={form.processing}>
                    Create account
                </button>
            </form>

            <p className="muted-text text-center">
                Already have an account?{' '}
                <Link href="/login" className="underline underline-offset-4">
                    Log in
                </Link>
            </p>
        </AuthLayout>
    );
}

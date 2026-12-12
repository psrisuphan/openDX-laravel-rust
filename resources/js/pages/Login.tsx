import { Link, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';
import { AuthLayout } from '../components/AuthLayout';
import { FieldError } from '../components/FormControls';

export default function Login() {
    const form = useForm({
        username: '',
        password: '',
    });

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        form.post('/login', {
            onFinish: () => form.reset('password'),
        });
    }

    return (
        <AuthLayout title="Log in">
            <form onSubmit={submit} className="card space-y-4">
                <div>
                    <label className="field-label">
                        Username
                        <input
                            className="field-input"
                            type="text"
                            autoComplete="username"
                            autoCapitalize="none"
                            value={form.data.username}
                            onChange={(event) => form.setData('username', event.target.value)}
                            required
                        />
                    </label>
                    <FieldError message={form.errors.username} />
                </div>

                <div>
                    <label className="field-label">
                        Password
                        <input
                            className="field-input"
                            type="password"
                            autoComplete="current-password"
                            value={form.data.password}
                            onChange={(event) => form.setData('password', event.target.value)}
                            required
                        />
                    </label>
                    <FieldError message={form.errors.password} />
                </div>

                <button type="submit" className="btn-primary w-full" disabled={form.processing}>
                    Log in
                </button>
            </form>

            <p className="muted-text text-center">
                No account yet?{' '}
                <Link href="/register" className="underline underline-offset-4">
                    Create an account
                </Link>
            </p>
        </AuthLayout>
    );
}

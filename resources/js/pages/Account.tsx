import { router, useForm, usePage } from '@inertiajs/react';
import type { FormEvent } from 'react';
import { useState } from 'react';
import { deleteAccountDialogCopy, logoutAllDialogCopy, PASSWORD_RULE, type SharedPageProps } from '../auth';
import { ConfirmDialog, FieldError } from '../components/FormControls';
import { Workspace } from '../components/Workspace';

type AccountConfirm = 'logout-all' | 'delete-account' | null;

export default function Account() {
    const { props } = usePage();
    const user = (props as SharedPageProps).auth?.user;

    const passwordForm = useForm({
        current_password: '',
        password: '',
        password_confirmation: '',
    });

    const deleteForm = useForm({
        password: '',
    });

    const [confirming, setConfirming] = useState<AccountConfirm>(null);
    const [loggingOutAll, setLoggingOutAll] = useState(false);

    function submitPasswordChange(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        passwordForm.put('/account/password', {
            preserveScroll: true,
            onSuccess: () => passwordForm.reset(),
            onError: () => passwordForm.reset('current_password', 'password', 'password_confirmation'),
        });
    }

    function openDeleteConfirmation(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        setConfirming('delete-account');
    }

    function executeConfirmedAction() {
        if (confirming === 'logout-all') {
            setLoggingOutAll(true);
            router.post(
                '/account/logout-all',
                {},
                {
                    onFinish: () => {
                        setLoggingOutAll(false);
                        setConfirming(null);
                    },
                },
            );
            return;
        }

        if (confirming === 'delete-account') {
            deleteForm.delete('/account', {
                preserveScroll: true,
                onFinish: () => {
                    setConfirming(null);
                    deleteForm.reset('password');
                },
            });
        }
    }

    const dialogCopy =
        confirming === 'logout-all'
            ? logoutAllDialogCopy()
            : confirming === 'delete-account'
              ? deleteAccountDialogCopy(user?.username ?? '')
              : null;

    return (
        <Workspace title="Account">
            <div className="space-y-8">
                {user && (
                    <section className="card space-y-2">
                        <h2 className="section-title mb-0">Profile</h2>
                        <dl className="grid gap-3 pt-2 text-sm sm:grid-cols-2">
                            <div>
                                <dt className="muted-text">Username</dt>
                                <dd className="font-medium">{user.username}</dd>
                            </div>
                            <div>
                                <dt className="muted-text">Email</dt>
                                <dd className="font-medium">{user.email}</dd>
                            </div>
                        </dl>
                    </section>
                )}

                <section className="card space-y-4">
                    <h2 className="section-title mb-0">Change password</h2>
                    <p className="muted-text">
                        Changing your password logs out all other devices while keeping this device signed in.
                    </p>
                    <form onSubmit={submitPasswordChange} className="space-y-4">
                        <div>
                            <label className="field-label">
                                Current password
                                <input
                                    className="field-input"
                                    type="password"
                                    autoComplete="current-password"
                                    value={passwordForm.data.current_password}
                                    onChange={(event) => passwordForm.setData('current_password', event.target.value)}
                                    required
                                />
                            </label>
                            <FieldError message={passwordForm.errors.current_password} />
                        </div>

                        <div>
                            <label className="field-label">
                                New password
                                <input
                                    className="field-input"
                                    type="password"
                                    autoComplete="new-password"
                                    maxLength={128}
                                    value={passwordForm.data.password}
                                    onChange={(event) => passwordForm.setData('password', event.target.value)}
                                    required
                                />
                            </label>
                            <p className="muted-text mt-1">{PASSWORD_RULE}</p>
                            <FieldError message={passwordForm.errors.password} />
                        </div>

                        <div>
                            <label className="field-label">
                                Confirm new password
                                <input
                                    className="field-input"
                                    type="password"
                                    autoComplete="new-password"
                                    maxLength={128}
                                    value={passwordForm.data.password_confirmation}
                                    onChange={(event) =>
                                        passwordForm.setData('password_confirmation', event.target.value)
                                    }
                                    required
                                />
                            </label>
                            <FieldError message={passwordForm.errors.password_confirmation} />
                        </div>

                        <button type="submit" className="btn-primary" disabled={passwordForm.processing}>
                            Update password
                        </button>
                    </form>
                </section>

                <section className="card space-y-4">
                    <h2 className="section-title mb-0">Sessions</h2>
                    <div className="flex flex-wrap gap-3">
                        <button type="button" className="btn" onClick={() => router.post('/logout')}>
                            Log out this device
                        </button>
                        <button
                            type="button"
                            className="btn-danger"
                            disabled={loggingOutAll}
                            onClick={() => setConfirming('logout-all')}
                        >
                            Log out all devices
                        </button>
                    </div>
                </section>

                <section className="card space-y-4">
                    <h2 className="section-title mb-0">Delete account</h2>
                    <p className="muted-text">
                        Permanently removes your account and all expenses, categories, and sessions immediately without
                        Trash.
                    </p>
                    <form onSubmit={openDeleteConfirmation} className="space-y-4">
                        <div>
                            <label className="field-label">
                                Confirm password
                                <input
                                    className="field-input"
                                    type="password"
                                    autoComplete="current-password"
                                    value={deleteForm.data.password}
                                    onChange={(event) => deleteForm.setData('password', event.target.value)}
                                    required
                                />
                            </label>
                            <FieldError message={deleteForm.errors.password} />
                        </div>

                        <button type="submit" className="btn-danger" disabled={deleteForm.processing}>
                            Delete account permanently
                        </button>
                    </form>
                </section>
            </div>

            <ConfirmDialog
                open={dialogCopy !== null}
                title={dialogCopy?.title ?? ''}
                message={dialogCopy?.message ?? ''}
                confirmLabel={dialogCopy?.confirmLabel ?? 'Confirm'}
                busy={loggingOutAll || deleteForm.processing}
                onConfirm={executeConfirmedAction}
                onCancel={() => setConfirming(null)}
            />
        </Workspace>
    );
}

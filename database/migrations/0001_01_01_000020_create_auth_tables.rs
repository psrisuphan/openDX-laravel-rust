use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(
        "
        CREATE TABLE sessions (
            id text PRIMARY KEY,
            user_id uuid REFERENCES users(id) ON DELETE CASCADE,
            ip_address text,
            user_agent text,
            payload text NOT NULL,
            last_activity timestamptz NOT NULL
        );

        CREATE INDEX sessions_user_id ON sessions(user_id);
        CREATE INDEX sessions_last_activity ON sessions(last_activity);

        CREATE TABLE refresh_tokens (
            id uuid PRIMARY KEY,
            user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            session_id uuid NOT NULL,
            token_hash text NOT NULL UNIQUE,
            expires_at timestamptz NOT NULL,
            revoked_at timestamptz,
            created_at timestamptz NOT NULL
        );

        CREATE INDEX refresh_tokens_session_id ON refresh_tokens(session_id);
        CREATE INDEX refresh_tokens_user_id ON refresh_tokens(user_id);
        ",
    )
    .unprepared()
    .await?;

    Ok(())
}

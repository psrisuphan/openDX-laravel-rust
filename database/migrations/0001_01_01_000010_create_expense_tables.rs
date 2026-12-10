use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(
        "
        CREATE TABLE users (
            id uuid PRIMARY KEY,
            username text NOT NULL UNIQUE,
            email text NOT NULL,
            normalized_email text NOT NULL UNIQUE,
            password_hash text NOT NULL,
            timezone text NOT NULL DEFAULT 'Asia/Bangkok',
            failed_login_count integer NOT NULL DEFAULT 0,
            lockout_end timestamptz,
            notifications_seen_at timestamptz,
            created_at timestamptz NOT NULL,
            updated_at timestamptz NOT NULL
        );

        CREATE TABLE categories (
            id uuid PRIMARY KEY,
            user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            key text,
            name text CHECK (char_length(name) BETWEEN 1 AND 50),
            normalized_name text,
            icon text NOT NULL,
            color text NOT NULL,
            is_hidden boolean NOT NULL DEFAULT false,
            created_at timestamptz NOT NULL,
            updated_at timestamptz NOT NULL,
            CHECK ((key IS NULL) <> (name IS NULL)),
            CHECK ((name IS NULL) = (normalized_name IS NULL)),
            UNIQUE (user_id, id)
        );

        CREATE UNIQUE INDEX categories_default_key
            ON categories(user_id, key) WHERE key IS NOT NULL;
        CREATE UNIQUE INDEX categories_normalized_name
            ON categories(user_id, normalized_name) WHERE name IS NOT NULL;

        CREATE TABLE transactions (
            id uuid PRIMARY KEY,
            user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            category_id uuid NOT NULL,
            title text NOT NULL CHECK (char_length(title) BETWEEN 1 AND 100),
            amount numeric(9, 2) NOT NULL CHECK (amount > 0),
            note text CHECK (char_length(note) <= 1000),
            payment_method text CHECK (char_length(payment_method) BETWEEN 1 AND 50),
            tags text[] NOT NULL DEFAULT '{}' CHECK (cardinality(tags) <= 10),
            due_at timestamptz,
            spent_at timestamptz,
            effective_at timestamptz GENERATED ALWAYS AS (COALESCE(spent_at, due_at)) STORED NOT NULL,
            deleted_at timestamptz,
            created_at timestamptz NOT NULL,
            updated_at timestamptz NOT NULL,
            FOREIGN KEY (user_id, category_id) REFERENCES categories(user_id, id),
            CHECK (due_at IS NOT NULL OR spent_at IS NOT NULL)
        );

        CREATE INDEX transactions_active_date
            ON transactions(user_id, effective_at DESC, id DESC) WHERE deleted_at IS NULL;
        CREATE INDEX transactions_trash_date
            ON transactions(user_id, deleted_at DESC) WHERE deleted_at IS NOT NULL;
        ",
    )
    .unprepared()
    .await?;

    Ok(())
}

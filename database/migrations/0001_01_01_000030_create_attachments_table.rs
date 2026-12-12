use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(
        "
        CREATE TABLE attachments (
            id uuid PRIMARY KEY,
            transaction_id uuid NOT NULL UNIQUE REFERENCES transactions(id) ON DELETE CASCADE,
            blob_key text NOT NULL UNIQUE,
            width integer NOT NULL,
            height integer NOT NULL,
            created_at timestamptz NOT NULL
        );
        ",
    )
    .unprepared()
    .await?;

    Ok(())
}

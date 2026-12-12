use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(
        "
        CREATE TABLE recurring_rules (
            id uuid PRIMARY KEY,
            user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            category_id uuid NOT NULL,
            title text NOT NULL CHECK (char_length(title) BETWEEN 1 AND 100),
            amount numeric(9, 2) NOT NULL CHECK (amount > 0),
            note text CHECK (char_length(note) <= 1000),
            payment_method text CHECK (char_length(payment_method) BETWEEN 1 AND 50),
            tags text[] NOT NULL DEFAULT '{}' CHECK (cardinality(tags) <= 10),
            frequency_unit text NOT NULL CHECK (frequency_unit IN ('day', 'week', 'month', 'year')),
            frequency_interval integer NOT NULL DEFAULT 1 CHECK (frequency_interval >= 1),
            start_date date NOT NULL,
            end_date date,
            generated_until date,
            created_at timestamptz NOT NULL,
            updated_at timestamptz NOT NULL,
            FOREIGN KEY (user_id, category_id) REFERENCES categories(user_id, id),
            CHECK (end_date IS NULL OR end_date >= start_date)
        );

        CREATE INDEX recurring_rules_user_id
            ON recurring_rules(user_id);

        ALTER TABLE transactions
            ADD COLUMN recurring_rule_id uuid REFERENCES recurring_rules(id) ON DELETE SET NULL,
            ADD COLUMN occurrence_date date,
            ADD CONSTRAINT transactions_recurring_pair
                CHECK ((recurring_rule_id IS NULL) = (occurrence_date IS NULL));

        CREATE UNIQUE INDEX transactions_recurring_occurrence
            ON transactions(recurring_rule_id, occurrence_date) WHERE recurring_rule_id IS NOT NULL;
        CREATE INDEX transactions_recurring_rule_id
            ON transactions(recurring_rule_id) WHERE recurring_rule_id IS NOT NULL;
        ",
    )
    .unprepared()
    .await?;

    Ok(())
}

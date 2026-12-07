CREATE TABLE account_admins (
    account_id BIGINT UNSIGNED NOT NULL PRIMARY KEY,
    FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE
);

ALTER TABLE characters
    ADD COLUMN stat_overrides JSON,
    ADD COLUMN stat_revision INT UNSIGNED NOT NULL DEFAULT 0;

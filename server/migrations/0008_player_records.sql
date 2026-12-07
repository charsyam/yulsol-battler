CREATE TABLE player_records (
    account_id BIGINT UNSIGNED NOT NULL PRIMARY KEY,
    best_score BIGINT UNSIGNED NOT NULL,
    longest_chain INT UNSIGNED NOT NULL,
    FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE
);

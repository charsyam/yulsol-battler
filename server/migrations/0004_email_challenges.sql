ALTER TABLE accounts ADD COLUMN email_verified_at TIMESTAMP NULL;

CREATE TABLE email_challenges (
    account_id BIGINT UNSIGNED NOT NULL PRIMARY KEY,
    token_hash BINARY(32) NOT NULL UNIQUE,
    destination VARCHAR(254) CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_as_ci NULL,
    code_hash BINARY(32) NULL,
    expires_at BIGINT UNSIGNED NOT NULL,
    resend_after BIGINT UNSIGNED NOT NULL,
    attempts TINYINT UNSIGNED NOT NULL DEFAULT 0,
    used BOOLEAN NOT NULL DEFAULT FALSE,
    FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE,
    INDEX (expires_at)
);

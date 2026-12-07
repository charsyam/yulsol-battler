CREATE TABLE access_tokens (
    token_hash BINARY(32) NOT NULL PRIMARY KEY,
    session_hash BINARY(32) NOT NULL,
    expires_at BIGINT UNSIGNED NOT NULL,
    FOREIGN KEY (session_hash) REFERENCES sessions(token_hash) ON DELETE CASCADE,
    INDEX (expires_at)
);

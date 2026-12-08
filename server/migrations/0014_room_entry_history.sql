CREATE TABLE room_entry_history (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    account_id BIGINT UNSIGNED NOT NULL,
    username VARCHAR(32) CHARACTER SET utf8mb4 NOT NULL,
    display_name VARCHAR(64) CHARACTER SET utf8mb4 NOT NULL,
    character_name VARCHAR(16) CHARACTER SET utf8mb4 NOT NULL,
    role TINYINT UNSIGNED NOT NULL,
    room_id VARCHAR(24) CHARACTER SET ascii COLLATE ascii_bin NOT NULL,
    room_title VARCHAR(64) CHARACTER SET utf8mb4 NOT NULL,
    mode TINYINT UNSIGNED NOT NULL,
    scenario_id TINYINT UNSIGNED NULL,
    entered_at TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    INDEX room_entry_account (account_id, id),
    INDEX room_entry_room (room_id, id)
);

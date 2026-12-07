ALTER TABLE accounts
    ADD COLUMN email VARCHAR(254) CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_as_ci NULL,
    ADD CONSTRAINT accounts_email_unique UNIQUE (email);

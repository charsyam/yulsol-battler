-- Existing role ordinals 0 through 4 remain unchanged.
ALTER TABLE characters
    DROP CHECK characters_role_valid,
    ADD CONSTRAINT characters_role_valid CHECK (role < 8);

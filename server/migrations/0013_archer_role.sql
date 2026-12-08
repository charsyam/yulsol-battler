-- Append Archer as role 4; preserve the stored numbers of all existing classes.
ALTER TABLE characters
    DROP CHECK characters_chk_1,
    ADD CONSTRAINT characters_role_valid CHECK (role < 5);

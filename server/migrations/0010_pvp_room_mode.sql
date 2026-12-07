ALTER TABLE recent_rooms
    DROP CHECK recent_rooms_chk_1,
    ADD CONSTRAINT recent_rooms_mode_valid CHECK (mode IN (0, 1, 2));

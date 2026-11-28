CREATE TABLE profile_photo (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    mime TEXT NOT NULL CHECK (mime IN ('image/png', 'image/jpeg', 'image/webp')),
    data BLOB NOT NULL
);

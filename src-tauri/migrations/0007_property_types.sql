CREATE TABLE property_types (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0
);

INSERT INTO property_types (id, name, sort_order)
SELECT d.id, CASE WHEN (SELECT value FROM settings WHERE key = 'locale') = 'en' THEN d.en ELSE d.pl END, d.id
FROM (
    SELECT 1 AS id, 'Mieszkanie' AS pl, 'Apartment' AS en
    UNION ALL SELECT 2, 'Dom', 'House'
    UNION ALL SELECT 3, 'Bliźniak', 'Semi-detached house'
    UNION ALL SELECT 4, 'Działka', 'Plot'
) d;

ALTER TABLE assets ADD COLUMN property_type_id INTEGER REFERENCES property_types(id);

UPDATE assets SET property_type_id = 1 WHERE kind IN ('real_estate', 'other') AND role IN ('rental', 'own_use');

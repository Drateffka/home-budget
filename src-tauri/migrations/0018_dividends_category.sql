CREATE TEMP TABLE dividends_seed AS
SELECT CASE WHEN (SELECT value FROM settings WHERE key = 'locale') = 'en' THEN 'Dividends' ELSE 'Dywidendy' END AS name,
       COALESCE(
           (SELECT MIN(sort_order) + 1 FROM categories WHERE kind = 'income' AND scope = 'general' AND lower(name) IN ('odsetki', 'interest')),
           (SELECT COALESCE(MAX(sort_order), -1) + 1 FROM categories WHERE kind = 'income' AND scope = 'general')
       ) AS sort_order
WHERE EXISTS (SELECT 1 FROM categories)
  AND NOT EXISTS (SELECT 1 FROM categories WHERE kind = 'income' AND lower(trim(name)) IN ('dywidendy', 'dividends'));

UPDATE categories SET sort_order = sort_order + 1
WHERE kind = 'income' AND scope = 'general' AND sort_order >= (SELECT sort_order FROM dividends_seed);

INSERT INTO categories (kind, name, sort_order) SELECT 'income', name, sort_order FROM dividends_seed;

DROP TABLE dividends_seed;

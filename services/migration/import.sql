BEGIN ISOLATION LEVEL SERIALIZABLE;
SELECT pg_advisory_xact_lock(1947047280);
CREATE TEMP TABLE batch(line text);
COPY batch FROM STDIN;
-- INPUT ROWS
\.
CREATE TEMP TABLE mapped AS SELECT j->>'legacy' AS legacy,(j->>'account')::uuid AS account,j->>'evidence' AS evidence,j->'links' AS links
FROM (SELECT convert_from(decode(line,'base64'),'UTF8')::jsonb j FROM batch) t;
CREATE TEMP TABLE classified AS SELECT m.*,
CASE WHEN m.account IS NULL THEN 'awaiting_legacy_binding'
     WHEN (SELECT count(*) FROM mapped x WHERE x.account=m.account)>1 THEN 'conflicting_destination'
     WHEN EXISTS(SELECT FROM legacy_bindings b WHERE b.source='zos' AND ((b.legacy_id=m.legacy AND b.account_id<>m.account) OR (b.legacy_id<>m.legacy AND b.account_id=m.account))) THEN 'binding_conflict'
     WHEN NOT EXISTS(SELECT FROM migration_consents c WHERE c.account_id=m.account AND c.legacy_id=m.legacy) THEN 'awaiting_zid_consent'
     WHEN EXISTS(SELECT FROM jsonb_array_elements(m.links) e JOIN connected_identifiers i ON i.provider=e->>'provider' AND i.issuer=e->>'issuer' AND i.subject=e->>'subject' WHERE i.verified_at IS NOT NULL AND i.account_id<>m.account) THEN 'verified_owner_conflict'
     ELSE 'accepted' END disposition FROM mapped m;
INSERT INTO legacy_bindings(source,legacy_id,account_id,evidence_ref) SELECT 'zos',legacy,account,evidence FROM classified WHERE disposition='accepted' ON CONFLICT DO NOTHING;
INSERT INTO connected_identifiers(id,account_id,provider,issuer,subject,source)
SELECT gen_random_uuid(),account,e->>'provider',e->>'issuer',e->>'subject','zos-import' FROM classified CROSS JOIN LATERAL jsonb_array_elements(links) e
WHERE disposition='accepted' ON CONFLICT(account_id,provider,issuer,subject) DO NOTHING;
SELECT json_build_object('disposition',disposition,'accounts',count(*)) FROM classified GROUP BY disposition ORDER BY disposition;
SELECT json_build_object('provider',e->>'provider','accepted_claims',count(*)) FROM classified CROSS JOIN LATERAL jsonb_array_elements(links) e WHERE disposition='accepted' GROUP BY e->>'provider';
-- END TRANSACTION

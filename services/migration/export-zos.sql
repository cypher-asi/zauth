-- Run with psql -XAt -v ON_ERROR_STOP=1 on the read-only legacy snapshot.
-- Only users and external identifiers leave the source. Wallet rows have no
-- guaranteed chain ID here. Preserve them in a legacy namespace for review.
WITH ids AS (
    SELECT id AS owner, 'matrix' AS provider, substr(matrix_id,strpos(matrix_id,':')+1) AS issuer, matrix_id AS subject FROM users WHERE matrix_id LIKE '@%:%'
    UNION ALL
    SELECT u.id,'email','mailto',p.primary_email FROM users u JOIN profiles p ON p.id=u.profile_id WHERE p.primary_email IS NOT NULL
    UNION ALL
    SELECT user_id,'wallet','zos-unresolved-chain',public_address FROM wallets WHERE public_address IS NOT NULL
    UNION ALL
    SELECT user_id,'legacy-oauth',provider_type||'/'||provider_name,provider_id FROM authorizations WHERE provider_id IS NOT NULL
)
SELECT json_build_object('legacy_id',u.id,'identifiers',coalesce(
    json_agg(DISTINCT jsonb_build_object('provider',i.provider,'issuer',i.issuer,'subject',i.subject))
    FILTER(WHERE i.subject IS NOT NULL AND i.subject<>''),'[]'::json))
FROM users u LEFT JOIN ids i ON i.owner=u.id WHERE NOT coalesce(u.is_deleted,false) GROUP BY u.id ORDER BY u.id;

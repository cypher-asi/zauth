-- Same provider subject in different issuers is independent. Proving the same
-- tuple twice across two accounts must fail. Unverified claims may coexist.
BEGIN;
DO $test$
DECLARE
    a uuid := gen_random_uuid();
    b uuid := gen_random_uuid();
    link uuid := gen_random_uuid();
BEGIN
    INSERT INTO accounts(id,identity_id,root_key,custody) VALUES
        (a,a,'test-root-a','self_custody'),(b,b,'test-root-b','self_custody');
    INSERT INTO connected_identifiers(id,account_id,provider,issuer,subject) VALUES
        (gen_random_uuid(),a,'oidc','issuer-a','CaseSensitive'),
        (link,b,'oidc','issuer-a','CaseSensitive'),
        (gen_random_uuid(),b,'oidc','issuer-b','CaseSensitive'),
        (gen_random_uuid(),b,'oidc','issuer-a','casesensitive');
    UPDATE connected_identifiers SET verified_at=now(),verification_method='fixture'
        WHERE account_id IN (a,b) AND id<>link;
    BEGIN
        UPDATE connected_identifiers SET verified_at=now(),verification_method='fixture' WHERE id=link;
        RAISE EXCEPTION 'duplicate verified owner accepted';
    EXCEPTION WHEN unique_violation THEN NULL;
    END;
    DELETE FROM accounts WHERE id=b;
    IF EXISTS (SELECT FROM connected_identifiers WHERE account_id=b) THEN
        RAISE EXCEPTION 'account deletion left identifiers';
    END IF;
END $test$;
ROLLBACK;

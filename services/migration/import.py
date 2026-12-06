"""Join a read-only zOS export to independently approved user bindings.

Outputs aggregate counts only. The default is a transactional dry run.
"""
import argparse
import base64
import json
from pathlib import Path
import subprocess
import uuid

def rows(path):
    with open(path,encoding="utf-8") as f:
        for line in f:
            if line.strip():
                yield json.loads(line)

def valid_text(s):
    return isinstance(s,str) and 0<len(s.encode())<=512 and s==s.strip() and all(ord(c)>=32 and ord(c)!=127 for c in s)

def main():
    p=argparse.ArgumentParser()
    p.add_argument("--export",required=True)
    p.add_argument("--approved-bindings",required=True)
    p.add_argument("--apply",action="store_true")
    args=p.parse_args()
    # The operator's binding manifest attests independent control of the legacy
    # account. The destination database separately records the ZID user's consent.
    approved={}
    for b in rows(args.approved_bindings):
        if set(b)!={"legacy_id","account_id","evidence_ref"} or not valid_text(b["legacy_id"]) or not valid_text(b["evidence_ref"]) or b["legacy_id"] in approved:
            raise ValueError("invalid or duplicate legacy binding")
        approved[b["legacy_id"]]=(str(uuid.UUID(b["account_id"])),b["evidence_ref"])
    staging=[]
    for row in rows(args.export):
        legacy=row["legacy_id"]
        if not valid_text(legacy) or not isinstance(row["identifiers"],list):raise ValueError("invalid export")
        for link in row["identifiers"]:
            if set(link)!={"provider","issuer","subject"} or link["provider"] not in {"matrix","email","wallet","legacy-oauth"} or not all(valid_text(s) for s in link.values()):raise ValueError("invalid identifier")
        account,evidence=approved.get(legacy,(None,None))
        staging.append(dict(legacy=legacy,account=account,evidence=evidence,links=row["identifiers"]))
    if len({r["legacy"] for r in staging})!=len(staging):raise ValueError("duplicate source account")
    sql=Path(__file__).with_name("import.sql").read_text()
    payload="\n".join(base64.b64encode(json.dumps(r).encode()).decode() for r in staging)
    script=sql.replace("-- INPUT ROWS",payload).replace("-- END TRANSACTION","COMMIT;" if args.apply else "ROLLBACK;")
    subprocess.run(["psql","-XqAt","-v","ON_ERROR_STOP=1"],input=script,text=True,check=True)
if __name__=="__main__":main()

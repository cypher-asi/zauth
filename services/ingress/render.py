"""Render an nginx config for an operator-provisioned ML-DSA-87 certificate."""
import argparse
import pathlib
import re
from check_chain import verify

p = argparse.ArgumentParser()
for name in ("hostname", "certificate", "key", "auth-socket", "vault-socket", "web-root", "runtime","trust","openssl"):
    p.add_argument("--" + name, required=True)
p.add_argument("--port", type=int, default=443)
p.add_argument("--bind", choices=["127.0.0.1","0.0.0.0"],default="127.0.0.1")
args=p.parse_args()
if not 1 <= args.port <= 65535 or not re.fullmatch(r"[a-z0-9](?:[a-z0-9.-]*[a-z0-9])?",args.hostname):
    p.error("invalid listen settings")
for value in (args.certificate,args.key,args.auth_socket,args.vault_socket,args.web_root,args.runtime):
    if not pathlib.Path(value).is_absolute() or not re.fullmatch(r"[/A-Za-z0-9_.-]+",value):
        p.error("expected absolute configuration paths without special characters")
verify(args.openssl,args.hostname,args.certificate,args.trust,args.key)
template=pathlib.Path(__file__).with_name("nginx.conf.in").read_text()
for name,value in vars(args).items():
    template=template.replace("@"+name.upper()+"@",str(value))
print(template)

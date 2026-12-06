"""Validate the hostname, trust path, public keys and signatures before serving."""
import argparse
import pathlib
import re
import subprocess
import tempfile

def run(exe,*args,data=None):
    return subprocess.run([exe,*args],input=data,stdout=subprocess.PIPE,check=True).stdout

def certificates(path):
    data=pathlib.Path(path).read_bytes()
    pattern=rb"-----BEGIN CERTIFICATE-----\s+[A-Za-z0-9+/=\s]+?-----END CERTIFICATE-----"
    certs=re.findall(pattern,data)
    if not certs or re.sub(pattern,b"",data).strip():
        raise ValueError("expected a certificate-only PEM bundle")
    return certs

def verify(exe,host,chain,trust,key):
    server=certificates(chain)
    roots=certificates(trust)
    if len(roots)!=1:raise ValueError("pin exactly one ML-DSA trust anchor")
    for cert in server+roots:
        text=run(exe,"x509","-noout","-text",data=cert).decode()
        algs=re.findall(r"(?:Signature|Public Key) Algorithm:\s*([^\r\n]+)",text)
        if len(algs)!=3 or any(a.strip()!="ML-DSA-87" for a in algs):
            raise ValueError("every public key and certificate signature must be ML-DSA-87")
    with tempfile.TemporaryDirectory() as tmp:
        leaf=pathlib.Path(tmp,"leaf");leaf.write_bytes(server[0])
        options=["verify","-check_ss_sig","-purpose","sslserver","-verify_hostname",host,"-trusted",trust]
        if len(server)>1:
            issuer=pathlib.Path(tmp,"chain");issuer.write_bytes(b"\n".join(server[1:]));options+=["-untrusted",str(issuer)]
        run(exe,*options,str(leaf))
        if run(exe,"pkey","-in",key,"-pubout")!=run(exe,"x509","-in",str(leaf),"-noout","-pubkey"):
            raise ValueError("certificate and private key do not match")

if __name__=="__main__":
    p=argparse.ArgumentParser()
    for name in ("openssl","hostname","certificate","trust","key"):p.add_argument("--"+name,required=True)
    a=p.parse_args();verify(a.openssl,a.hostname,a.certificate,a.trust,a.key)

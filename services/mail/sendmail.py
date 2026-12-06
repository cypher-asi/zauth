#!/usr/bin/env python3
"""Submit contact verification to the operator's local, policy-configured MTA."""
import json
import re
import subprocess
import sys
from email.message import EmailMessage
from email.policy import SMTP
from pathlib import Path
from urllib.parse import urlsplit

def main():
    # The daemon clears its child environment. Configure the sender domain on
    # disk as the operator, and set a separate immutable path for this adapter.
    sender=Path("/etc/zero-auth/mail-from").read_text().strip()
    request=json.load(sys.stdin)
    recipient=request["to"]
    if not re.fullmatch(r"[^\s@<>:,;]+@[^\s@<>:,;]+",recipient) or not re.fullmatch(r"[A-Za-z0-9._+-]+@[A-Za-z0-9.-]+",sender):
        raise ValueError("invalid mail address")
    purpose=request["purpose"]
    if purpose=="signin_link":
        link=request["link"]
        parsed=urlsplit(link)
        if parsed.scheme!="https" or not parsed.hostname or parsed.username or parsed.password or parsed.path!="/" or parsed.query or not re.fullmatch(r"email-login=[a-f0-9-]{36}\.[a-f0-9]{64}",parsed.fragment) or any(c.isspace() for c in link):
            raise ValueError("invalid sign-in link")
        subject="Approve your ZERO sign-in"
        body="If you requested this sign-in, open the link and confirm. Then finish on the original device.\n\n"+link
    elif purpose in ("signin_code","verify_contact") and re.fullmatch(r"[0-9]{8}",request["code"]):
        subject="Your ZERO sign-in code" if purpose=="signin_code" else "Verify your email address for ZERO"
        body=subject+": "+request["code"]
    else:
        raise ValueError("invalid mail request")
    msg=EmailMessage(policy=SMTP);msg["From"]=sender;msg["To"]=recipient
    msg["Subject"]=subject
    msg.set_content(body+"\n\nThis request expires in ten minutes. If you did not request it, ignore this email.")
    subprocess.run(["/usr/sbin/sendmail","-oi","-t"],input=msg.as_bytes(),timeout=8,check=True)
if __name__=="__main__":main()

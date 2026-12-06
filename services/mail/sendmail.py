#!/usr/bin/env python3
"""Submit contact verification to the operator's local, policy-configured MTA."""
import json
import re
import subprocess
import sys
from email.message import EmailMessage
from email.policy import SMTP
from pathlib import Path

def main():
    # The daemon clears its child environment. Configure the sender domain on
    # disk as the operator, and set a separate immutable path for this adapter.
    sender=Path("/etc/zero-auth/mail-from").read_text().strip()
    request=json.load(sys.stdin)
    recipient=request["to"]
    code=request["code"]
    if not re.fullmatch(r"[^\s@<>:,;]+@[^\s@<>:,;]+",recipient) or not re.fullmatch(r"[A-Za-z0-9._+-]+@[A-Za-z0-9.-]+",sender) or not re.fullmatch(r"\d{8}",code) or request["purpose"]!="verify_contact":
        raise ValueError("invalid mail request")
    msg=EmailMessage(policy=SMTP);msg["From"]=sender;msg["To"]=recipient
    msg["Subject"]="Verify your email address for ZERO"
    msg.set_content("Your ZERO contact verification code is "+code+". It expires in ten minutes. If you did not request this, you can ignore this email.")
    subprocess.run(["/usr/sbin/sendmail","-oi","-t"],input=msg.as_bytes(),timeout=8,check=True)
if __name__=="__main__":main()

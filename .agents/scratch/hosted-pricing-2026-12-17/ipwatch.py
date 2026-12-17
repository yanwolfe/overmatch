"""Keep SSH open to the harness's security groups from this machine's current egress address; prints nothing identifying."""
import json, subprocess, urllib.request
try:
    ip = urllib.request.urlopen("https://checkip.amazonaws.com", timeout=10).read().decode().strip()
except Exception as error:
    print(f"ipwatch: no address ({type(error).__name__})"); raise SystemExit(0)
aws = ["aws", "--profile", "overmatch", "--region", "ap-southeast-1", "ec2"]
out = subprocess.run(aws + ["describe-security-groups", "--filters", "Name=tag:Purpose,Values=harness", "--output", "json"],
                     capture_output=True, text=True)
if out.returncode:
    print("ipwatch: describe failed"); raise SystemExit(0)
added = 0
for g in json.loads(out.stdout)["SecurityGroups"]:
    ssh = [p for p in g["IpPermissions"] if p.get("IpProtocol") == "tcp" and p.get("FromPort") == 22]
    if not ssh:
        continue
    if any(r["CidrIp"] == f"{ip}/32" for p in ssh for r in p.get("IpRanges", [])):
        continue
    r = subprocess.run(aws + ["authorize-security-group-ingress", "--group-id", g["GroupId"], "--protocol", "tcp",
                              "--port", "22", "--cidr", f"{ip}/32"], capture_output=True, text=True)
    added += r.returncode == 0
print(f"ipwatch: {added} groups opened to a new address" if added else "ipwatch: ok")

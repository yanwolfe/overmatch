import base64,sys
S=sys.path[0]; s=open(S+"/src.html").read()
for n in("tiger","t34"): s=s.replace("@@%s@@"%n,"data:image/png;base64,"+base64.b64encode(open(f"{S}/{n}.png","rb").read()).decode())
open(sys.argv[1],"w").write(s)

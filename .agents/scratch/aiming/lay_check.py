"""Checks the lay law of design-2026-12-26.md against random rigs; run it with python3."""
import math,random
def rx(p,v): c,s=math.cos(p),math.sin(p); return (v[0],v[1]*c-v[2]*s,v[1]*s+v[2]*c)
def ry(y,v): c,s=math.cos(y),math.sin(y); return (v[0]*c+v[2]*s,v[1],-v[0]*s+v[2]*c)
def unit(v): n=math.dist(v,(0,0,0)); return tuple(x/n for x in v)
def mark(l,Z,th):
    z0=unit((-l[0],-l[1],-Z-l[2])); return rx(-th,z0)
def solve(o,l,z,v,rounds):
    R2=v[0]**2+v[2]**2; wy=v[1]-o[1]; t=math.sqrt(R2+wy*wy)
    b=sum(a*c for a,c in zip(l,z)); ll=sum(a*a for a in l)
    for _ in range(rounds):
        qx=l[0]+t*z[0]; s=R2-(o[0]+qx)**2
        if s<=0: return None
        wz=-math.sqrt(s)-o[2]
        if wz>=0: return None
        c=ll-(qx*qx+wy*wy+wz*wz)
        if c>=0: return None
        t=-b+math.sqrt(b*b-c)
    q=tuple(a+t*d for a,d in zip(l,z)); A=math.hypot(q[1],q[2])
    if abs(wy)>A: return None
    p=math.asin(wy/A)-math.atan2(q[1],-q[2]); w=rx(p,q); a=(o[0]+w[0],0,o[2]+w[2])
    return math.atan2(-v[0],-v[2])-math.atan2(-a[0],-a[2]),p
def gun_point(o,y,p,H): return ry(y,(0,o[1]+math.tan(p)*math.hypot(o[0],H+o[2]),-H))
def servos(o,G):   # what drive_aim_servos computes, once the turret has arrived
    y=math.atan2(-G[0],-G[2]); m=ry(y,o); d=[a-b for a,b in zip(G,m)]; return y,math.atan2(d[1],math.hypot(d[0],d[2]))
w1=lambda a:abs((a+math.pi)%(2*math.pi)-math.pi)
random.seed(2)
rigs={"t34":((.030,.452,-.960),(-.355,.020+.020,-.118),(0,.020)),"tiger":((0,.4,-1.0),(-.458,.067,-.4),(0,0)),"sideways":((.6,.4,-1.2),(-.4,.1,-.3),(.05,.03))}
for n,(o,l,b) in rigs.items():
    for lo,hi in((3,10),(10,100),(100,5000)):
        for k in(1,2,3):
            e=s2=0;none=0
            for _ in range(20000):
                Z=1000;th=random.uniform(0,.09);y=random.uniform(-3.1,3.1);p=random.uniform(-.14,.35);d=random.uniform(lo,hi)
                z=rx(-th,unit((b[0]-l[0],b[1]-l[1],-Z-l[2]))); q=tuple(a+d*c for a,c in zip(l,z)); P=ry(y,tuple(a+c for a,c in zip(o,rx(p,q))))
                r=solve(o,l,z,P,k)
                if r is None: none+=1;continue
                e=max(e,w1(r[0]-y),abs(r[1]-p)); g=servos(o,gun_point(o,*r,math.hypot(P[0],P[2]))); s2=max(s2,w1(g[0]-r[0]),abs(g[1]-r[1]))
            print(f"{n:9}{lo:>4}-{hi:<5} rounds {k}: lay error {e:.1e} rad, server repeats it to {s2:.1e}, none {none}")

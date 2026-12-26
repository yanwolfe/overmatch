import bpy,sys,math
from mathutils import Vector,Matrix
a=sys.argv[sys.argv.index('--')+1:]
src,out,az,yaw=a[0],a[1],float(a[2]),float(a[3])
if src.endswith('.blend'): bpy.ops.wm.open_mainfile(filepath=src)
else:
    bpy.ops.wm.read_factory_settings(use_empty=True); bpy.ops.import_scene.gltf(filepath=src)
sc=bpy.context.scene
O=bpy.data.objects
for o in list(O):
    n=o.name
    if o.type in('LIGHT','CAMERA'): bpy.data.objects.remove(o); continue
    if o.type=='MESH' and any(k in n for k in('Collider','Shadow','Link_Box','Ammo','Engine','Transmission','Driver','Gunner','Commander','Loader','BowGunner')) and (n in('Driver','Gunner','Commander','Loader','BowGunner','Engine','Transmission') or 'Collider' in n or 'Shadow' in n or 'Link_Box' in n or n.startswith('Ammo')): o.hide_render=True
bpy.context.view_layer.update()
def bb(o):
    c=[o.matrix_world@Vector(v) for v in o.bound_box]
    return [min(v[i] for v in c) for i in range(3)],[max(v[i] for v in c) for i in range(3)]
link=O['Link']; ps=O['Pin_Start'].matrix_world.translation.copy(); pe=O['Pin_End'].matrix_world.translation.copy()
pitch=(ps-pe).length; lb=bb(link); print('link',pitch,lb)
# belt outline in (y,z), pins ride `off` above link's underside
pinz=ps.z-lb[0][2]
def belt(side):
    circ=[]
    for o in O:
        if o.type=='MESH' and (o.name.startswith('Wheel_'+side) or o.name in('Idler_'+side,'Sprocket_'+side)):
            l,h=bb(o); circ.append(((l[1]+h[1])/2,(l[2]+h[2])/2,(h[2]-l[2])/2+ (0.02 if 'Wheel' in o.name else -0.02)))
    pts=[(c[0]+c[2]*math.cos(t*math.pi/90),c[1]+c[2]*math.sin(t*math.pi/90)) for c in circ for t in range(180)]
    pts=sorted(set(pts))
    def half(p):
        h=[]
        for q in p:
            while len(h)>1 and (h[-1][0]-h[-2][0])*(q[1]-h[-2][1])-(h[-1][1]-h[-2][1])*(q[0]-h[-2][0])<=0: h.pop()
            h.append(q)
        return h
    h=half(pts)[:-1]+half(pts[::-1])[:-1]
    return h
def walk(h,step):
    h=h+[h[0]]; L=sum(math.dist(h[i],h[i+1]) for i in range(len(h)-1)); n=round(L/step); step=L/n
    out=[];d=0;i=0;acc=0
    for k in range(n):
        t=k*step
        while acc+math.dist(h[i],h[i+1])<t: acc+=math.dist(h[i],h[i+1]); i+=1
        s=math.dist(h[i],h[i+1]); f=(t-acc)/s if s else 0
        out.append((h[i][0]+(h[i+1][0]-h[i][0])*f,h[i][1]+(h[i+1][1]-h[i][1])*f))
    return out
base=link.matrix_world.copy(); mid=(ps+pe)/2; fwd=(pe-ps)
a0=math.atan2(fwd.z,fwd.y)
for side in 'LR':
    xs=[(bb(o)[0][0]+bb(o)[1][0])/2 for o in O if o.name.startswith('Wheel_'+side)]; x=sum(xs)/len(xs)
    lx=(lb[0][0]+lb[1][0])/2
    P=walk(belt(side),pitch)
    for i in range(len(P)):
        p,q=P[i],P[(i+1)%len(P)]
        ang=math.atan2(q[1]-p[1],q[0]-p[0])
        flip = ang-a0
        M=Matrix.Translation(Vector((x-lx+mid.x,(p[0]+q[0])/2,(p[1]+q[1])/2)))@Matrix.Rotation(flip if fwd.y>0 else flip+0,4,'X')@Matrix.Translation(-mid)@base
        n=link.copy(); n.parent=None; n.matrix_world=M; sc.collection.objects.link(n); n.hide_render=False
link.hide_render=True
if yaw: O['Turret_Yaw'].rotation_mode='XYZ'; O['Turret_Yaw'].rotation_euler.z+=math.radians(yaw)
bpy.context.view_layer.update()
paint=(.20,.17,.095) if 'tiger' in src else (.075,.10,.045)
for m in bpy.data.materials:
    n=m.name; dark=any(k in n for k in('Track','Rubber')); st=n in('GunSteel','Mat_Bare_Steel')
    col=(.03,.028,.025) if dark else tuple(c*.8 for c in paint) if st else (.10,.05,.02) if 'Wood' in n else paint
    m.use_nodes=True; t=m.node_tree; t.nodes.clear(); b=t.nodes.new('ShaderNodeBsdfPrincipled'); o_=t.nodes.new('ShaderNodeOutputMaterial')
    b.inputs['Base Color'].default_value=(*col,1); b.inputs['Roughness'].default_value=.7; t.links.new(b.outputs[0],o_.inputs[0])
sun=bpy.data.lights.new('s','SUN'); sun.energy=3.6; sun.angle=.02; so=O.new('s',sun); sc.collection.objects.link(so)
az=math.radians(az); view=Vector((math.sin(az),math.cos(az),0.03)).normalized()
so.rotation_euler=(Vector((math.sin(az-1.0),math.cos(az-1.0),0.9))).to_track_quat('Z','Y').to_euler()
w=sc.world or bpy.data.worlds.new('w'); sc.world=w; w.use_nodes=True
bg=w.node_tree.nodes.get('Background') or w.node_tree.nodes.new('ShaderNodeBackground'); bg.inputs[0].default_value=(.62,.72,.85,1); bg.inputs[1].default_value=.75
c=bpy.data.cameras.new('c'); c.type='ORTHO'; c.ortho_scale=9; co=O.new('c',c); sc.collection.objects.link(co)
co.location=view*40+Vector((0,.4,1.35)); co.rotation_euler=view.to_track_quat('Z','Y').to_euler(); sc.camera=co
sc.render.engine='CYCLES'; sc.cycles.samples=40; sc.cycles.use_denoising=True; sc.render.film_transparent=True
sc.render.resolution_x=1080; sc.render.resolution_y=420; sc.render.resolution_percentage=100; sc.render.threads_mode='FIXED'; sc.render.threads=4
sc.render.image_settings.file_format='PNG'; sc.render.image_settings.color_mode='RGBA'; sc.render.filepath=out; sc.view_settings.view_transform='Standard'
bpy.ops.render.render(write_still=True)

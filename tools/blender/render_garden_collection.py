"""Original garden collection. Run with Blender --background -noaudio --python this_file.
All geometry authored here, metres, +Z up, forward -Y. Existing atlas IDs are
retained for save compatibility. Saves editable .blend specimens and renders
five real growth stages, two variations, and inventory icons with Cycles CPU.
"""
import sys, math, random, json
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
import bpy
bpy.context.preferences.filepaths.save_version = 0
from PIL import Image
import render_sprite_sheets as bake
import sprite_models as m

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / 'web/src/assets/field3d'
TMP = Path('/tmp/farm-garden-collection')
TMP.mkdir(exist_ok=True)
SOURCE = ROOT / 'assets/blender'
SOURCE.mkdir(parents=True, exist_ok=True)

def leaf(mb, base, yaw, p, color='#608c39', width=.12, length=.38, height=.45):
    m.add_blade(mb, base, height*p, length*p, width*p, yaw, .9, .24, mb.mat(color), segs=7, fold=.17)

def beet(mb,p,v):
    r=random.Random(401+v)
    s=.18+.82*p
    purple=mb.mat('#963b61',rough=.44)
    root=mb.mat('#b75676')
    m.add_ellipsoid(mb,(0,0,.19*s),(.23*s,.22*s,.22*s),purple,segs=24,rings=14)
    m.add_tube(mb,[(0,0,.1*s),(.04*s,0,.03*s),(.08*s,0,0)],[.045*s,.022*s,.004],root)
    for i in range(7):
        a=i*math.tau/7+.2*v
        tip=(math.sin(a)*.10*s,math.cos(a)*.10*s,.39*s)
        m.add_cylinder(mb,(0,0,.27*s),tip,.014*s,.008*s,root)
        leaf(mb,tip,a,s,['#4f7b39','#719844','#446d36'][i%3],width=.105,length=.34,height=.35+r.random()*.10)

def squash(mb,p,v):
    s=.13+.87*p
    blue=mb.mat('#9cb9ac' if v==0 else '#aec8b0',rough=.65)
    dark=mb.mat('#53774d')
    for i in range(9):
        a=math.tau*i/9
        m.add_ellipsoid(mb,(math.cos(a)*.16*s,math.sin(a)*.16*s,.27*s),(.20*s,.20*s,.26*s),blue,segs=18,rings=12)
    m.add_tube(mb,[(0,0,.45*s),(.025*s,0,.62*s),(.10*s,.02*s,.65*s)],[.045*s,.035*s,.02*s],dark)
    for i in range(3): leaf(mb,(0,0,.07),i*2.1,s,width=.16,length=.48,height=.18)
    points=[(.18*s+i*.015*s,.10*s+math.sin(i*.48)*.04*s,.03*s+i*.003) for i in range(17)]
    m.add_tube(mb,points,[.009*s]*len(points),dark,segs=6)

def flax(mb,p,v):
    s=.12+.88*p
    stem=mb.mat('#648748')
    blue=mb.mat('#688ee1' if v==0 else '#89a8ed',rough=.57)
    center=mb.mat('#edc65e')
    for i in range(5):
        a=i*2.4+v*.3
        x,y=math.sin(a)*.16*s,math.cos(a)*.16*s
        h=(.78+.10*(i%3))*s
        m.add_cylinder(mb,(x*.3,y*.3,0),(x,y,h),.014*s,.007*s,stem,segs=7)
        for j in range(3): leaf(mb,(x*.65,y*.65,h*(.22+j*.18)),a+j*2,s,width=.028,length=.17,height=.13)
        if p>.32:
            f=min(1,(p-.3)/.5)*s
            for j in range(5):
                angle=j*math.tau/5
                m.add_ellipsoid(mb,(x+math.sin(angle)*.07*f,y+math.cos(angle)*.07*f,h),(.065*f,.085*f,.022*f),blue,segs=14,rings=7,rot_z=-angle)
            m.add_ellipsoid(mb,(x,y,h+.022*f),(.027*f,.027*f,.018*f),center)

def clover(mb,p,v):
    r=random.Random(72+v)
    for i in range(13):
        x,y=r.uniform(-.32,.32),r.uniform(-.25,.25)
        h=r.uniform(.12,.32)*p
        mat=mb.mat(['#70a044','#58883a','#8bb653'][i%3])
        m.add_cylinder(mb,(x,y,0),(x,y,h),.007,.004,mat,segs=5)
        for a in (0,2.1,4.2):
            m.add_ellipsoid(mb,(x+math.sin(a)*.04*p,y+math.cos(a)*.04*p,h),(.053*p,.060*p,.014*p),mat,segs=8,rings=4)

BUILDERS={'grass':(clover,'Clover'), 'carrot':(beet,'Ruby Beet'), 'pumpkin':(squash,'Moon Squash'), 'sunflower':(flax,'Blue Flax')}

def render_collection():
    meta=json.loads((OUT/'sprite_meta.json').read_text())
    shadows=Image.open(OUT/'shadows.webp').convert('RGBA')
    icons=OUT/'items';icons.mkdir(exist_ok=True)
    for kind,(builder,name) in BUILDERS.items():
        atlas=Image.new('RGBA',(bake.PLANT_CELL*5,bake.PLANT_CELL*2))
        for variant in range(2):
            for stage,p in enumerate(bake.PLANT_STAGES):
                path=TMP/f'{kind}-{variant}-{stage}.png'
                bake.reset_scene(bake.PLANT_CELL,True,24)
                bpy.context.scene.render.threads_mode='FIXED'
                bpy.context.scene.render.threads=4
                bake.add_camera(bake.PLANT_TARGET,bake.PLANT_ELEV,bake.PLANT_ORTHO)
                bake.add_sun(energy=2.8,angle_deg=10)
                bake.add_fill_light(bake.PLANT_TARGET)
                mesh=m.MeshBuilder();builder(mesh,p,variant)
                obj=mesh.build(name)
                obj['source']='Original The Farm Two garden collection'
                obj['units']='metres';obj['forward']='-Y';obj['up']='+Z'
                if variant==0 and stage==4:
                    bpy.ops.wm.save_as_mainfile(filepath=str(SOURCE/(name.lower().replace(' ', '-')+'.blend')))
                if not path.exists(): bake.render_png(str(path))
                im=Image.open(path).convert('RGBA')
                atlas.paste(im,(stage*bake.PLANT_CELL,variant*bake.PLANT_CELL))
                row=meta['shadow']['kinds'].index(kind)*2+variant
                sh=bake.make_shadow_cell(im)
                shadows.paste(sh,(stage*bake.SHADOW_CELL_W,row*bake.SHADOW_CELL_H))
                if variant==0 and stage==4:
                    box=im.getchannel('A').getbbox()
                    icon=im.crop(box);icon.thumbnail((112,112),Image.Resampling.LANCZOS)
                    canvas=Image.new('RGBA',(128,128));canvas.alpha_composite(icon,((128-icon.width)//2,(128-icon.height)//2))
                    canvas.save(icons/f'{kind}.webp',quality=94)
        atlas.save(OUT/'plants'/f'{kind}.webp',quality=93)
        print('FINISHED',name,flush=True)
    shadows.save(OUT/'shadows.webp',quality=88)
    # Quiet ground: one real soil/grass specimen per season, four seeded atlas tiles.
    for season,green in [('summer','#71964a'),('spring','#83a95a'),('autumn','#a49459'),('winter','#c0ccbc')]:
        atlas=Image.new('RGB',(1024,1024))
        for v in range(4):
            path=TMP/f'ground-{season}-{v}.png'
            bake.reset_scene(512,False,16)
            bpy.context.scene.render.threads_mode='FIXED';bpy.context.scene.render.threads=4
            camera=bake.add_camera((0,0,0),90,2)
            bake.add_sun(energy=2.0,angle_deg=18)
            mesh=m.MeshBuilder();mat=mesh.mat(green)
            m.add_box(mesh,(0,0,-.025),(2.1,2.1,.05),mat)
            rng=random.Random(80+v)
            for i in range(55):
                x,y=rng.uniform(-1,1),rng.uniform(-1,1)
                leaf(mesh,(x,y,0),rng.random()*math.tau,.25,green,width=.055,length=.18,height=.12)
            mesh.build('Meadow tile')
            if not path.exists(): bake.render_png(str(path))
            atlas.paste(Image.open(path).convert('RGB'),((v%2)*512,(v//2)*512))
        atlas.save(OUT/f'grass_{season}.jpg',quality=92)

if __name__=='__main__': render_collection()

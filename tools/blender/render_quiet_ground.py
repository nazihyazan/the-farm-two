"""Original quiet tilled-soil atlas. Blender --background -noaudio --python this_file."""
import sys, random
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent))
import bpy
from PIL import Image
import render_sprite_sheets as bake
import sprite_models as m
ROOT=Path(__file__).resolve().parents[2]
OUT=ROOT/'web/src/assets/field3d'
TMP=Path('/tmp/farm-quiet-ground');TMP.mkdir(exist_ok=True)
bpy.context.preferences.filepaths.save_version=0
for season,base,ridge in [('summer','#876a4c','#927659'),('spring','#816849','#8e7655'),('autumn','#927150','#9e7d5a'),('winter','#a29c8b','#b4b0a0')]:
    atlas=Image.new('RGB',(512,512))
    for v in range(4):
        bake.reset_scene(256,False,12)
        bpy.context.scene.render.threads_mode='FIXED';bpy.context.scene.render.threads=3
        bake.add_camera((0,0,0),90,2)
        bake.add_sun(energy=1.5,angle_deg=28)
        mesh=m.MeshBuilder();mat=mesh.mat(base);raised=mesh.mat(ridge)
        m.add_box(mesh,(0,0,-.04),(2.1,2.1,.08),mat)
        for j in range(5):
            y=-.8+j*.4
            m.add_ellipsoid(mesh,(0,y,-.035),(1.1,.115,.06),raised,segs=16,rings=6)
        rng=random.Random(530+v)
        for j in range(12):
            x,y=rng.uniform(-1,1),rng.uniform(-1,1)
            m.add_ellipsoid(mesh,(x,y,.005),(.013,.018,.008),mat,segs=6,rings=3)
        mesh.build('Quiet cultivated soil')
        path=TMP/f'{season}-{v}.png';bake.render_png(str(path))
        atlas.paste(Image.open(path).convert('RGB'),((v%2)*256,(v//2)*256))
        if season=='summer' and v==0:
            bpy.ops.wm.save_as_mainfile(filepath=str(ROOT/'assets/blender/quiet-soil.blend'))
    atlas.save(OUT/f'soil_{season}.jpg',quality=94)
    print('FINISHED',season,flush=True)

//! Orthographic 3D field. The GPU owns mesh data; each frame sends only
//! transforms and tints. The CPU uses the same camera basis for tile picking.
use crate::{field::{Camera,Frame,shadow_row},models::*};
use eframe::{egui::{self,Pos2,Rect,Vec2,Color32},egui_glow,glow::{self,HasContext}};
use std::sync::{Arc,Mutex};

#[derive(Clone,Copy)]
struct View {
    origin:Pos2, scale:f32, right:Vec2, north:Vec2, elevation:f32, size:f32,
}
impl View {
    fn new(rect:Rect,c:&Camera,size:f32)->Self {
        let (s,t)=c.yaw.sin_cos();
        let elevation=c.elevation.to_radians();
        let span=(size+0.32)*(s.abs()+t.abs());
        let scale=((rect.width()-24.).max(12.)/span)
            .min((rect.height()-24.).max(12.)/(span*elevation.sin()+1.65*elevation.cos()))
            .min(270.)*c.zoom.max(0.65);
        Self{origin:rect.center()+c.pan+Vec2::new(0.,scale*0.42*elevation.cos()),scale,
             right:Vec2::new(t,s),north:Vec2::new(-s,t),elevation,size}
    }
    fn screen(&self,x:f32,y:f32,z:f32)->Pos2 {
        let v=Vec2::new(x,y)-Vec2::splat(self.size*0.5);
        self.origin+self.scale*Vec2::new(v.dot(self.right),-v.dot(self.north)*self.elevation.sin()-z*self.elevation.cos())
    }
    fn pick(&self,p:Pos2)->Option<(u32,u32)> {
        let v=(p-self.origin)/self.scale;
        let q=Vec2::splat(self.size*0.5)+self.right*v.x-self.north*(v.y/self.elevation.sin());
        (q.x>=0. && q.y>=0. && q.x<self.size && q.y<self.size).then(||(q.x as u32,q.y as u32))
    }
}

const VS:&str=r#"#version 330 core
layout(location=0) in vec3 pos;
layout(location=1) in vec3 pigment;
layout(location=2) in vec3 center;
layout(location=3) in vec3 stretch;
layout(location=4) in vec3 tint;
layout(location=5) in float turn;
uniform vec4 camera;
uniform vec4 screen;
uniform float half_size;
out vec3 world;
out vec3 color;
void main() {
    vec3 p = pos * stretch;
    float c=cos(turn),s=sin(turn);
    world = center + vec3(c*p.x-s*p.y,s*p.x+c*p.y,p.z);
    vec2 q = world.xy - vec2(half_size);
    float u = dot(q,camera.xy);
    float v = dot(q,vec2(-camera.y,camera.x));
    float height = v*camera.z+world.z*camera.w;
    float depth = world.z*camera.z-v*camera.w;
    gl_Position=vec4(vec2(u,height)*screen.xy+screen.zw,-depth/48.0,1.0);
    color=pigment*tint;
}"#;
const FS:&str=r#"#version 330 core
in vec3 world;
in vec3 color;
out vec4 frag;
void main() {
    vec3 normal=normalize(cross(dFdx(world),dFdy(world)));
    float sun=max(dot(normal,normalize(vec3(-0.45,-0.56,0.92))),0.0);
    vec3 light=vec3(0.665,0.71,0.76)+vec3(0.45,0.39,0.30)*sun;
    frag=vec4(color*light,1.0);
}"#;

type Instance=[f32;10];
struct Batch(Vec<Vec<Instance>>);
impl Batch {
    fn new()->Self {Self(vec![vec![];N_MODELS as usize])}
    fn add(&mut self,id:u8,[x,y,z]:[f32;3],[a,b,c]:[f32;3],color:u32,lit:f32,angle:f32) {
        let k=lit/255.;
        self.0[id as usize].push([x,y,z,a,b,c,((color>>16)&255) as f32*k,
            ((color>>8)&255) as f32*k,(color&255) as f32*k,angle]);
    }
    fn field(frame:&Frame<'_>,grid:bool,hover:Option<(u32,u32)>)->Self {
        let mut b=Self::new();
        let size=frame.state.size.max(1);
        let n=size as f32;
        let season=frame.season%4;
        let grass=[0x8cbc52,0xa7b940,0xd5a54c,0xcce2de][season];
        let dirt=[0xba774d,0xc98857,0xad6343,0x887163][season];
        let shadow=[0x537f3e,0x697d35,0x925f37,0x91afbf][season];
        b.add(BED,[n*0.5,n*0.5,0.],[n+0.12,n+0.12,1.],0xffffff,1.,0.);
        for x in [-0.023,n+0.023]{for y in [-0.023,n+0.023]{
            b.add(PEG,[x,y,0.],[1.;3],0xffffff,1.,0.);
        }}
        for (idx,tile) in frame.state.tiles.iter().enumerate(){
            let (i,j)=(idx as u32%size,idx as u32/size);
            let (x,y)=(i as f32+0.5,j as f32+0.5);
            let soil=tile.ground==farm::Ground::Soil;
            let hash=(idx as u32).wrapping_mul(2654435761)>>28;
            let tone=1.04-hash as f32*0.004-tile.water.clamp(0.,1.)*0.105;
            let angle=if soil{0.}else{(hash%4) as f32*std::f32::consts::FRAC_PI_2};
            b.add(if soil{EARTH}else{TURF},[x,y,0.],[1.;3],if soil{dirt}else{grass},tone,angle);
            if grid || hover==Some((i,j)){
                b.add(MARK,[x,y,0.03],[1.;3],if hover==Some((i,j)){0xffefa1}else if soil{0x925f42}else{0x749943},1.,0.);
            }
            if let Some(plant)=&tile.plant {
                let g=super::field::growth_at(frame,idx,plant);
                let s=0.27+0.73*g.sqrt();
                let id=shadow_row(plant.kind) as u8;
                let w=if id==5{0.94}else{0.75};
                b.add(SHADE,[x+0.055*s,y+0.054*s,0.027],[w*s,w*s*0.79,1.],if soil{0x75402e}else{shadow},tone,0.);
                let rotation=if id==8||id==7{0.}else{(hash+plant.variant%3) as f32*0.18};
                b.add(BASE_CROP+id,[x,y,0.03],[s,s,s],0xffffff,0.88+g*0.12,rotation);
            }
        }
        for d in frame.drones{
            if d.opacity<=0.01{continue}
            let (x,y)=(d.x+0.5,d.y+0.5);
            let z=1.17+0.39*d.lift+if frame.replaying{0.035*(frame.animation_time as f32*6.+d.id as f32).sin()}else{0.};
            let turn=(-d.dx).atan2(d.dy);
            let (sn,cs)=turn.sin_cos();
            let size=d.opacity*(if d.id==0{1.}else{0.82});
            let ground=frame.state.tiles.get((d.y.round().max(0.) as u32*frame.state.size+d.x.round().max(0.) as u32) as usize);
            let shade=if ground.is_some_and(|t|t.ground==farm::Ground::Soil){0x633d2c}else{0x42633f};
            b.add(SHADE,[x+0.078,y+0.066,0.033],[0.55*size,0.42*size,1.],shade,1.,turn);
            if d.line!=0 && d.action!="move_dir"{
                b.add(MARK,[x,y,0.046],[0.975,0.975,1.],0xffdc73,1.,0.);
            }
            b.add(AIRFRAME,[x,y,z],[size;3],if d.id==0{0xffffff}else{0xb3eefc},1.,turn);
            for a in [-0.25,0.25]{for v in [-0.25,0.25]{
                let spin=if a*v>0.{1.}else{-1.};
                let angle=turn+spin*(frame.animation_time as f32*19.+0.41);
                b.add(ROTOR,[x+size*(a*cs-v*sn),y+size*(a*sn+v*cs),z+0.083*size],[size;3],0xffffff,1.,angle);
            }}
        }
        b
    }
}

struct Gpu {
    program:glow::Program,
    vao:glow::VertexArray,
    vertices:glow::Buffer,
    instances:glow::Buffer,
    spans:Vec<(i32,i32)>,
}
// Each slice is an array of tightly packed floats. Bytes are borrowed only for
// the synchronous upload, never retained past the lifetime of the source data.
fn bytes<const N:usize>(v:&[[f32;N]])->&[u8] {
    unsafe{std::slice::from_raw_parts(v.as_ptr().cast(),std::mem::size_of_val(v))}
}
impl Gpu {
    // Called only from the eframe paint callback with its GL context current.
    unsafe fn init(gl:&glow::Context)->Result<Self,String>{
        let program=gl.create_program()?;
        for (ty,source) in [(glow::VERTEX_SHADER,VS),(glow::FRAGMENT_SHADER,FS)]{
            let shader=gl.create_shader(ty)?;
            gl.shader_source(shader,source);gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader){
                let log=gl.get_shader_info_log(shader);gl.delete_shader(shader);gl.delete_program(program);return Err(log)
            }
            gl.attach_shader(program,shader);gl.delete_shader(shader);
        }
        gl.link_program(program);
        if !gl.get_program_link_status(program){
            let log=gl.get_program_info_log(program);gl.delete_program(program);return Err(log)
        }
        let vao=gl.create_vertex_array()?;
        gl.bind_vertex_array(Some(vao));
        let vertices=gl.create_buffer()?;
        let instances=gl.create_buffer()?;
        let mut spans=Vec::new();let mut v=Vec::new();
        for id in 0..N_MODELS {
            let part=build(id);
            spans.push((v.len() as i32,part.len() as i32));v.extend(part);
        }
        gl.bind_buffer(glow::ARRAY_BUFFER,Some(vertices));
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER,bytes(&v),glow::STATIC_DRAW);
        for i in 0..2u32{
            gl.enable_vertex_attrib_array(i);
            gl.vertex_attrib_pointer_f32(i,3,glow::FLOAT,false,24,i as i32*12);
        }
        gl.bind_buffer(glow::ARRAY_BUFFER,Some(instances));
        for (i,offset,width) in [(2,0,3),(3,12,3),(4,24,3),(5,36,1)]{
            gl.enable_vertex_attrib_array(i);
            gl.vertex_attrib_pointer_f32(i,width,glow::FLOAT,false,40,offset);
            gl.vertex_attrib_divisor(i,1);
        }
        gl.bind_vertex_array(None);gl.bind_buffer(glow::ARRAY_BUFFER,None);
        Ok(Self{program,vao,vertices,instances,spans})
    }
    unsafe fn paint(&self,gl:&glow::Context,rect:Rect,v:View,b:&Batch){
        gl.enable(glow::DEPTH_TEST);gl.depth_mask(true);
        gl.depth_func(glow::LESS);gl.clear_depth_f32(1.);gl.clear(glow::DEPTH_BUFFER_BIT);
        gl.disable(glow::BLEND);gl.disable(glow::CULL_FACE);
        gl.use_program(Some(self.program));gl.bind_vertex_array(Some(self.vao));
        let uniform=|name:&str|gl.get_uniform_location(self.program,name);
        gl.uniform_4_f32(uniform("camera").as_ref(),v.right.x,v.right.y,v.elevation.sin(),v.elevation.cos());
        let offset=v.origin-rect.center();
        gl.uniform_4_f32(uniform("screen").as_ref(),2.*v.scale/rect.width(),2.*v.scale/rect.height(),
                           2.*offset.x/rect.width(),-2.*offset.y/rect.height());
        gl.uniform_1_f32(uniform("half_size").as_ref(),v.size*0.5);
        gl.bind_buffer(glow::ARRAY_BUFFER,Some(self.instances));
        for (group,&(first,count)) in b.0.iter().zip(&self.spans) {
            if group.is_empty(){continue}
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER,bytes(group),glow::STREAM_DRAW);
            gl.draw_arrays_instanced(glow::TRIANGLES,first,count,group.len() as i32);
        }
        gl.bind_vertex_array(None);gl.bind_buffer(glow::ARRAY_BUFFER,None);gl.use_program(None);
        gl.disable(glow::DEPTH_TEST);gl.enable(glow::BLEND);
    }
    unsafe fn delete(self,gl:&glow::Context){
        gl.delete_program(self.program);gl.delete_buffer(self.vertices);
        gl.delete_buffer(self.instances);gl.delete_vertex_array(self.vao);
    }
}
#[derive(Default)]
pub struct Scene(Arc<Mutex<Option<Result<Gpu,String>>>>);
impl Scene {
    pub fn destroy(&self,gl:&glow::Context){
        if let Some(Ok(gpu))=self.0.lock().unwrap().take(){unsafe{gpu.delete(gl)}}
    }
    pub fn error(&self)->Option<String>{
        self.0.lock().unwrap().as_ref().and_then(|r|r.as_ref().err().cloned())
    }
    pub fn draw(&self,ui:&mut egui::Ui,frame:&Frame<'_>,camera:&mut Camera,rect:Rect,response:egui::Response){
        if response.dragged_by(egui::PointerButton::Secondary){
            let d=ui.input(|i|i.pointer.delta());
            camera.yaw=(camera.yaw+d.x*0.009).rem_euclid(std::f32::consts::TAU);
            camera.elevation=(camera.elevation+d.y*0.18).clamp(25.,85.);
        }
        let v=View::new(rect,camera,frame.state.size as f32);
        let hover=response.hover_pos().and_then(|p|v.pick(p));
        let painter=ui.painter_at(rect);
        painter.rect_filled(rect,5.,Color32::from_rgb(25,47,48));
        let batch=Batch::field(frame,camera.grid,hover);
        let context=self.0.clone();
        let ctx=ui.ctx().clone();
        let callback=egui_glow::CallbackFn::new(move |_,painter|{
            let gl=painter.gl();
            let mut gpu=context.lock().unwrap();
            let result=gpu.get_or_insert_with(||unsafe{Gpu::init(gl)});
            match result {
                Ok(gpu)=>unsafe{gpu.paint(gl,rect,v,&batch)},
                Err(e)=>{eprintln!("3D field failed: {e}");ctx.request_repaint();}
            }
        });
        painter.add(egui::PaintCallback{rect,callback:Arc::new(callback)});
        if let Some(effects)=frame.effects {
            for e in effects.iter().rev().take(5) {
                let age=(frame.clock-e.t).max(0.) as f32;
                if age>1.8 || e.text.is_empty(){continue}
                let p=v.screen(e.x as f32+0.5,e.y as f32+0.5,0.72)-Vec2::new(0.,age*18.);
                let a=(255.*(1.-age/1.8)) as u8;
                for (dy,color) in [(1.5,Color32::from_black_alpha(a)),(0.,Color32::from_rgba_unmultiplied(255,234,161,a))]{
                    painter.text(p+Vec2::new(0.,dy),egui::Align2::CENTER_BOTTOM,&e.text,egui::FontId::proportional(14.),color);
                }
            }
        }
        if let Some((x,y))=hover {
            let i=(y*frame.state.size+x) as usize;
            let tile=&frame.state.tiles[i];
            response.on_hover_ui(|ui|{
                ui.strong(format!("Tile ({x}, {y})"));
                ui.label(format!("{:?} · {:.0}% water",tile.ground,tile.water*100.));
                if let Some(p)=&tile.plant{
                    ui.label(format!("{} · {:.0}% ready",crate::content::plant_name(p.kind),crate::field::growth_at(frame,i,p)*100.));
                }else{ui.label("Empty");}
            });
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picked_tile_follows_camera() {
        let rect=Rect::from_min_size(Pos2::new(15.,40.),Vec2::new(711.,506.));
        for n in [1,2,4,8,16,32]{
            let mut c=Camera::default();c.reset();c.pan=Vec2::new(4.,10.);
            for deg in [25.,58.,85.]{
                c.elevation=deg;
                for yaw in [0.,0.36,1.57,3.14,5.31]{
                    c.yaw=yaw;
                    let v=View::new(rect,&c,n as f32);
                    for x in 0..n{for y in 0..n{
                        assert_eq!(v.pick(v.screen(x as f32+0.5,y as f32+0.5,0.)),Some((x,y)));
                    }}
                }
            }
        }
    }
}

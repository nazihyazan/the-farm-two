//! Lightweight axonometric renderer built from the project's original baked
//! art. Ground is batched by two textures; crops and drones are depth-sorted.
use eframe::egui::{self, Color32, ColorImage, Pos2, Rect, TextureHandle, TextureOptions, Vec2, Stroke};
use eframe::egui::epaint::{Mesh, Vertex, WHITE_UV};
use farm::{GameState, Ground, PlantKind};
use std::{collections::{BTreeMap,VecDeque}, f32::consts::{PI,TAU}};
use crate::{content::plant_name,replay::{DronePose,Effect}};

macro_rules! asset {($name:literal)=>{include_bytes!(concat!("../../web/src/assets/field3d/",$name))};}
const AX:Vec2=Vec2::new(0.94,0.31);
const AY:Vec2=Vec2::new(0.55,-0.63);
const SEASONS:[&str;4]=["spring","summer","autumn","winter"];

#[derive(Default)]
pub struct Camera { pub zoom:f32, pub pan:Vec2, pub grid:bool, pub yaw:f32, pub elevation:f32 }
impl Camera {
    pub fn reset(&mut self){self.zoom=1.0;self.pan=Vec2::ZERO;self.yaw=0.26;self.elevation=54.;}
    pub fn zoom_by(&mut self,delta:f32){self.zoom=(self.zoom.max(0.65)*delta).clamp(0.65,3.5);}
    pub fn zoom_percent(&self)->u32 {(self.zoom.max(0.65)*100.0).round() as u32}
}
struct Projection {origin:Pos2, scale:f32}
impl Projection {
    fn new(rect:Rect,n:f32,camera:&Camera)->Self {
        let width=((rect.width()-44.0).max(60.0))/((AX.x+AY.x)*(n+1.15));
        let height=((rect.height()-38.0).max(60.0))/((AX.y-AY.y)*(n+1.15)+1.50);
        let scale=width.min(height).min(195.0).max(8.0)*camera.zoom.max(0.65);
        let origin=rect.center()+camera.pan+Vec2::new(0.0,0.27*scale)-(AX+AY)*(n*0.5*scale);
        Self{origin,scale}
    }
    fn point(&self,x:f32,y:f32)->Pos2 {self.origin+(AX*x+AY*y)*self.scale}
    fn cell(&self,x:f32,y:f32)->[Pos2;4] {[self.point(x,y),self.point(x+1.0,y),self.point(x+1.0,y+1.0),self.point(x,y+1.0)]}
    fn inverse(&self,p:Pos2)->(f32,f32) {
        let v=(p-self.origin)/self.scale;let det=AX.x*AY.y-AX.y*AY.x;
        ((v.x*AY.y-v.y*AY.x)/det,(AX.x*v.y-AX.y*v.x)/det)
    }
}
#[derive(Default)]
pub struct FieldArt {
    textures:BTreeMap<&'static str,TextureHandle>,
    pub scene:crate::scene::Scene,
}
pub fn growth_at(frame:&Frame<'_>,i:usize,plant:&farm::PlantState)->f32 {
    let elapsed=frame.patch_time.and_then(|ts|ts.get(i)).map(|t|(frame.clock-*t).max(0.0)).unwrap_or(0.0);
    if plant.kind.is_special(){1.0}else if plant.needed>0.0 {
        ((plant.growth+plant.rate*elapsed)/plant.needed).clamp(0.0,1.0) as f32
    }else{0.0}
}
pub struct Frame<'a> {
    pub state:&'a GameState,
    pub drones:&'a [DronePose],
    pub patch_time:Option<&'a [f64]>,
    pub effects:Option<&'a VecDeque<Effect>>,
    pub season:usize,
    pub clock:f64,
    pub animation_time:f64,
    pub replaying:bool,
}

impl FieldArt {
    fn load_flat(&mut self,ctx:&egui::Context) {
        let assets: &[(&str,&[u8])]=&[
            ("grass_spring",asset!("grass_spring.jpg")),("soil_spring",asset!("soil_spring.jpg")),
            ("grass_summer",asset!("grass_summer.jpg")),("soil_summer",asset!("soil_summer.jpg")),
            ("grass_autumn",asset!("grass_autumn.jpg")),("soil_autumn",asset!("soil_autumn.jpg")),
            ("grass_winter",asset!("grass_winter.jpg")),("soil_winter",asset!("soil_winter.jpg")),
            ("rim_spring",asset!("rim_spring.jpg")),("wall_spring",asset!("wall_spring.jpg")),
            ("rim_summer",asset!("rim_summer.jpg")),("wall_summer",asset!("wall_summer.jpg")),
            ("rim_autumn",asset!("rim_autumn.jpg")),("wall_autumn",asset!("wall_autumn.jpg")),
            ("rim_winter",asset!("rim_winter.jpg")),("wall_winter",asset!("wall_winter.jpg")),
            ("grass",asset!("plants/grass.webp")),("bush",asset!("plants/bush.webp")),
            ("tree",asset!("plants/tree.webp")),("carrot",asset!("plants/carrot.webp")),
            ("pumpkin",asset!("plants/pumpkin.webp")),("sunflower",asset!("plants/sunflower.webp")),
            ("cactus",asset!("plants/cactus.webp")),("hedge",asset!("plants/hedge.webp")),
            ("treasure",asset!("plants/treasure.webp")),("dead_pumpkin",asset!("plants/dead_pumpkin.webp")),
            ("drone",asset!("drone.webp")),("shadows",asset!("shadows.webp")),
        ];
        let mut textures=BTreeMap::new();
        for &(name,bytes) in assets {
            if let Ok(img)=image::load_from_memory(bytes) {
                let img=if SEASONS.iter().any(|s|name.ends_with(s)) {
                    img.resize(768,768,image::imageops::FilterType::Triangle)
                } else {img}.to_rgba8();
                let pixels=ColorImage::from_rgba_unmultiplied([img.width() as usize,img.height() as usize],img.as_raw());
                textures.insert(name,ctx.load_texture(name,pixels,TextureOptions::LINEAR));
            }
        }
        self.textures=textures;
    }

    pub fn draw(&mut self,ui:&mut egui::Ui,frame:Frame<'_>,camera:&mut Camera,flat:bool) {
        let extent=ui.available_size().max(Vec2::new(40.0,40.0));
        let (rect,response)=ui.allocate_exact_size(extent,egui::Sense::click_and_drag());
        let painter=ui.painter_at(rect);
        if response.dragged_by(egui::PointerButton::Primary){camera.pan+=ui.input(|i|i.pointer.delta());}
        if response.hovered(){
            let scroll=ui.input(|i|i.smooth_scroll_delta.y);
            if scroll.abs()>0.1 {camera.zoom_by((scroll*0.0025).exp());}
        }
        if response.double_clicked(){camera.reset();}
        let pan_limit=rect.size()*camera.zoom.max(1.0);
        camera.pan.x=camera.pan.x.clamp(-pan_limit.x,pan_limit.x);
        camera.pan.y=camera.pan.y.clamp(-pan_limit.y,pan_limit.y);
        if !flat && self.scene.error().is_none() {
            self.scene.draw(ui,&frame,camera,rect,response);
            return
        }
        if self.textures.is_empty(){self.load_flat(ui.ctx());}
        let n=frame.state.size.max(1);
        let p=Projection::new(rect,n as f32,camera);
        let s=p.scale;
        let season=SEASONS[frame.season%4];
        let (top,bottom)=match frame.season%4 {
            1=>(Color32::from_rgb(34,61,61),Color32::from_rgb(15,30,34)),
            2=>(Color32::from_rgb(69,53,39),Color32::from_rgb(29,29,31)),
            3=>(Color32::from_rgb(62,86,100),Color32::from_rgb(23,38,48)),
            _=>(Color32::from_rgb(37,65,59),Color32::from_rgb(17,32,35)),
        };
        // Smooth backdrop without a giant separate image or a realtime 3D engine.
        let mut bg=Mesh::default();
        for (pos,col) in [(rect.left_top(),top),(rect.right_top(),top),(rect.right_bottom(),bottom),(rect.left_bottom(),bottom)] {
            bg.vertices.push(Vertex{pos,uv:WHITE_UV,color:col});
        }
        bg.indices.extend_from_slice(&[0,1,2,0,2,3]);painter.add(egui::Shape::mesh(bg));
        let b=0.34;
        let island=[p.point(-b,-b),p.point(n as f32+b,-b),p.point(n as f32+b,n as f32+b),p.point(-b,n as f32+b)];
        let depth=Vec2::new(0.0,(s*0.36).clamp(9.0,42.0));
        // Soil cross-section beneath two visible faces. Use the original
        // horizontal soil-wall texture, keeping each tile segment proportional.
        let mut shade=island.to_vec();
        for v in &mut shade{*v+=depth+Vec2::new(5.0,9.0);}
        painter.add(egui::Shape::convex_polygon(shade,Color32::from_black_alpha(47),Stroke::NONE));
        let wall_key=format!("wall_{season}");
        if let Some(wall)=self.textures.get(wall_key.as_str()) {
            let mut mesh=Mesh::with_texture(wall.id());
            for i in 0..n {
                let x=i as f32;
                let x0=if i==0{-b}else{x};
                let x1=if i+1==n{n as f32+b}else{x+1.0};
                let u=(i%8) as f32/8.0;
                let uv=Rect::from_min_max(Pos2::new(u,0.0),Pos2::new(u+0.125,1.0));
                let a=p.point(x0,-b);let c=p.point(x1,-b);
                add_quad(&mut mesh,[a,c,c+depth,a+depth],uv,Color32::from_gray(213));
                // Right-hand field face.
                let a=p.point(n as f32+b,x1);let c=p.point(n as f32+b,x0);
                add_quad(&mut mesh,[a,c,c+depth,a+depth],uv,Color32::from_gray(166));
            }
            painter.add(egui::Shape::mesh(mesh));
        } else {
            for (a,c) in [(island[0],island[1]),(island[1],island[2])] {
                painter.add(egui::Shape::convex_polygon(vec![a,c,c+depth,a+depth],Color32::from_rgb(107,74,49),Stroke::NONE));
            }
        }
        let rim_key=format!("rim_{season}");
        if let Some(rim)=self.textures.get(rim_key.as_str()) {
            let mut m=Mesh::with_texture(rim.id());add_quad(&mut m,island,unit_uv(),Color32::from_gray(220));painter.add(egui::Shape::mesh(m));
        } else {painter.add(egui::Shape::convex_polygon(island.to_vec(),Color32::from_rgb(79,117,54),Stroke::NONE));}
        // Tile geometry is perspective-correct affine quads, not stretched
        // axis-aligned rectangles. Batch all 1,024 tiles into at most two meshes.
        for ground in [Ground::Grassland,Ground::Soil] {
            let key=format!("{}_{season}",if ground==Ground::Soil{"soil"}else{"grass"});
            let tex=self.textures.get(key.as_str());
            let mut mesh=tex.map(|t|Mesh::with_texture(t.id()));
            for (idx,tile) in frame.state.tiles.iter().enumerate() {
                if tile.ground!=ground {continue}
                let x=(idx as u32%n) as f32;let y=(idx as u32/n) as f32;
                let quad=p.cell(x,y);
                let water=tile.water.clamp(0.0,1.0);
                let hash=((idx as u32).wrapping_mul(2654435761)>>28) as f32;
                let lit=(251.0-hash*1.15-water*19.0) as u8;
                if let Some(m)=mesh.as_mut(){add_quad(m,quad,unit_uv(),Color32::from_gray(lit));}
                else {painter.add(egui::Shape::convex_polygon(quad.to_vec(),if ground==Ground::Soil{Color32::from_rgb(132,83,48)}else{Color32::from_rgb(87,144,56)},Stroke::NONE));}
            }
            if let Some(m)=mesh {painter.add(egui::Shape::mesh(m));}
        }
        if camera.grid && s>10.0 {
            let stroke=Stroke::new(0.65_f32,Color32::from_black_alpha(64));
            for i in 0..=n {let j=i as f32;painter.line_segment([p.point(j,0.0),p.point(j,n as f32)],stroke);painter.line_segment([p.point(0.0,j),p.point(n as f32,j)],stroke);}
        }
        // Interaction stays on the map (no extra permanent panel).
        let hovered=response.hover_pos().and_then(|pos|{
            let (x,y)=p.inverse(pos);
            if x>=0.0&&y>=0.0&&x<n as f32&&y<n as f32 {Some((x.floor() as u32,y.floor() as u32))}else{None}
        });
        if let Some((x,y))=hovered {
            painter.add(egui::Shape::closed_line(p.cell(x as f32,y as f32).to_vec(),Stroke::new(1.7_f32,Color32::from_rgb(240,224,158))));
        }
        for d in frame.drones {
            if d.line>0 && d.opacity>0.1 && d.x>=0.0&&d.y>=0.0&&d.x<n as f32&&d.y<n as f32 && d.action!="move_dir" {
                let c=p.cell(d.x.floor(),d.y.floor());
                let alpha=(60.0+60.0*(PI*d.progress).sin()) as u8;
                painter.add(egui::Shape::convex_polygon(c.to_vec(),Color32::from_rgba_unmultiplied(241,209,112,alpha),Stroke::new(1.0_f32,Color32::from_rgb(230,209,138))));
            }
        }
        // Visual crop growth is sampled from the latest authoritative patch,
        // then rounded to the actual atlas stage, rather than 5 equal buckets.
        let mut plants=Vec::new();
        let shadow_tex=self.textures.get("shadows");
        let mut shadow_mesh=shadow_tex.map(|t|Mesh::with_texture(t.id()));
        for (i,tile) in frame.state.tiles.iter().enumerate() {
            let Some(plant)=&tile.plant else{continue};
            let growth=growth_at(&frame,i,plant);
            let x=(i as u32%n) as f32+0.5;let y=(i as u32/n) as f32+0.5;
            let center=p.point(x,y);
            plants.push((center.y,i,growth,center));
            if s>7.0 {
                let shadow_size=plant_scale(plant.kind)*s;
                if let (Some(tex),Some(mesh))=(shadow_tex,shadow_mesh.as_mut()){
                    let kind=shadow_row(plant.kind);
                    let uv=atlas_uv(tex,5,20,stage_column(growth),kind*2+(plant.variant as usize%2));
                    let rect=Rect::from_center_size(center+Vec2::new(s*0.07,s*0.01),Vec2::new(shadow_size*0.83,shadow_size*0.24));
                    add_quad(mesh,[rect.left_top(),rect.right_top(),rect.right_bottom(),rect.left_bottom()],uv,Color32::from_white_alpha(155));
                } else {
                    ellipse(&painter,center+Vec2::new(s*0.06,s*0.025),Vec2::new(shadow_size*0.28,shadow_size*0.13),Color32::from_black_alpha(64));
                }
            }
        }
        if let Some(mesh)=shadow_mesh{painter.add(egui::Shape::mesh(mesh));}
        // Drone shadows are grounded even while the body moves vertically.
        for d in frame.drones {
            if d.opacity<=0.01{continue}
            let center=p.point(d.x+0.5,d.y+0.5);
            ellipse(&painter,center,Vec2::new(s*0.25,s*0.095),Color32::from_black_alpha((84.0*d.opacity*(1.0-d.lift.max(0.0)*0.35)) as u8));
        }
        enum Object { Plant(usize,f32,Pos2), Drone(usize) }
        let mut objects=Vec::with_capacity(plants.len()+frame.drones.len());
        for (depth,i,growth,center) in plants {objects.push((depth,Object::Plant(i,growth,center)));}
        for (i,d) in frame.drones.iter().enumerate(){objects.push((p.point(d.x+0.5,d.y+0.5).y+0.1,Object::Drone(i)));}
        objects.sort_by(|a,b|a.0.total_cmp(&b.0));
        for (_,o) in objects {
            match o {
                Object::Plant(i,growth,base)=>{
                    let plant=frame.state.tiles[i].plant.as_ref().unwrap();
                    let stage=stage_column(growth);
                    let size=s*plant_scale(plant.kind);
                    if let Some(tex)=self.textures.get(plant_name(plant.kind)) {
                        let rows=(tex.size()[1]/288).max(1);
                        let row=plant.variant as usize%rows;
                        let uv=atlas_uv(tex,5,rows,stage,row);
                        // Foot of the Blender crop is at 81.742% of its cell.
                        let pos=base-Vec2::new(size*0.5,size*0.81742);
                        painter.image(tex.id(),Rect::from_min_size(pos,Vec2::splat(size)),uv,Color32::WHITE);
                    } else {painter.circle_filled(base-Vec2::new(0.0,size*0.1),size*0.2,Color32::from_rgb(156,194,75));}
                }
                Object::Drone(i)=>{
                    let d=&frame.drones[i];if d.opacity<=0.01{continue}
                    let ground=p.point(d.x+0.5,d.y+0.5);
                    let hover=if frame.replaying{(frame.animation_time as f32*7.0+d.id as f32).sin()*0.022}else{0.0};
                    let center=ground-Vec2::new(0.0,s*(0.42+d.lift*0.28+hover));
                    let size=(s*1.10).clamp(18.0,160.0);
                    let facing=AX*d.dx+AY*d.dy;
                    let heading=((facing.y.atan2(facing.x)+PI/2.0)/TAU*8.0).round() as i32;
                    let col=heading.rem_euclid(8) as usize;
                    let row=if frame.replaying{(frame.animation_time*25.0).floor() as usize%4}else{0};
                    if let Some(tex)=self.textures.get("drone") {
                        let uv=atlas_uv(tex,8,4,col,row);
                        let tint=Color32::from_rgba_unmultiplied(255,255,255,(d.opacity*255.0) as u8);
                        painter.image(tex.id(),Rect::from_center_size(center,Vec2::splat(size)),uv,tint);
                    } else {painter.circle_filled(center,size*0.23,Color32::from_rgb(204,210,211));}
                    painter.circle_filled(center+Vec2::new(0.0,size*0.04),(size*0.021).max(1.0),Color32::from_rgba_unmultiplied(133,244,172,(d.opacity*255.0) as u8));
                    if d.id!=0&&s>24.0 {painter.text(center-Vec2::new(0.0,size*0.37),egui::Align2::CENTER_BOTTOM,format!("#{}",d.id),egui::FontId::monospace(10.0),Color32::WHITE);}
                }
            }
        }
        // Small, bounded action pulses and resource labels. No particles run
        // while the simulation is idle; all effects follow the replay clock.
        if let Some(effects)=frame.effects {
            for e in effects.iter().rev().take(7).rev() {
                let age=(frame.clock-e.t).max(0.0) as f32;
                if age>2.5||e.x>=n||e.y>=n {continue}
                let base=p.point(e.x as f32+0.5,e.y as f32+0.5);
                let fade=(1.0-age/2.5).clamp(0.0,1.0);
                let rgb=if e.kind=="harvest"{(247,214,125)}else{(170,232,183)};
                if age<0.7&&s>10.0 {
                    painter.circle_stroke(base,s*(0.12+age*0.55),Stroke::new(1.5_f32,Color32::from_rgba_unmultiplied(rgb.0,rgb.1,rgb.2,(fade*160.0) as u8)));
                }
                if !e.text.is_empty()&&age<2.3 {
                    let pos=base-Vec2::new(0.0,s*0.58+age*18.0);
                    painter.text(pos+Vec2::new(1.0,1.0),egui::Align2::CENTER_BOTTOM,&e.text,egui::FontId::proportional(12.0),Color32::from_black_alpha((fade*235.0) as u8));
                    painter.text(pos,egui::Align2::CENTER_BOTTOM,&e.text,egui::FontId::proportional(12.0),Color32::from_rgba_unmultiplied(rgb.0,rgb.1,rgb.2,(fade*255.0) as u8));
                }
            }
        }
        if let Some((x,y))=hovered {
            let tile=&frame.state.tiles[(y*n+x) as usize];
            response.on_hover_ui(|ui|{
                ui.strong(format!("Tile ({x}, {y})"));
                ui.label(if tile.ground==Ground::Soil{"Soil"}else{"Grassland"});
                ui.label(format!("Moisture {:.0}%",tile.water*100.0));
                if let Some(plant)=&tile.plant {ui.label(format!("{} · {:.0}% ready",plant_name(plant.kind),plant.progress()*100.0));}
                else {ui.label("Empty");}
            });
        }
    }
}
fn unit_uv()->Rect {Rect::from_min_max(Pos2::ZERO,Pos2::new(1.0,1.0))}
fn add_quad(mesh:&mut Mesh,points:[Pos2;4],uv:Rect,color:Color32) {
    let i=mesh.vertices.len() as u32;
    for (pos,uv) in points.into_iter().zip([uv.left_top(),uv.right_top(),uv.right_bottom(),uv.left_bottom()]) {
        mesh.vertices.push(Vertex{pos,uv,color});
    }
    mesh.indices.extend_from_slice(&[i,i+1,i+2,i,i+2,i+3]);
}
fn atlas_uv(tex:&TextureHandle,cols:usize,rows:usize,col:usize,row:usize)->Rect {
    let [w,h]=tex.size();let du=0.5/w as f32;let dv=0.5/h as f32;
    Rect::from_min_max(Pos2::new(col as f32/cols as f32+du,row as f32/rows as f32+dv),
        Pos2::new((col+1) as f32/cols as f32-du,(row+1) as f32/rows as f32-dv))
}
fn stage_column(growth:f32)->usize {
    let mut best=0;let mut distance=f32::INFINITY;
    for (i,stage) in [0.15_f32,0.35,0.6,0.82,1.0].into_iter().enumerate(){
        let d=(stage-growth).abs();if d<distance{best=i;distance=d;}
    }
    best
}
pub fn shadow_row(k:PlantKind)->usize {
    match k {PlantKind::Grass=>0,PlantKind::Carrot=>1,PlantKind::Pumpkin=>2,
        PlantKind::Sunflower=>3,PlantKind::Bush=>4,PlantKind::Tree=>5,PlantKind::Cactus=>6,
        PlantKind::Hedge=>7,PlantKind::Treasure=>8,PlantKind::DeadPumpkin=>9}
}
fn plant_scale(k:PlantKind)->f32 {
    match k {PlantKind::Tree=>1.72,PlantKind::Sunflower=>1.38,PlantKind::Bush=>1.33,
        PlantKind::Hedge=>1.16,PlantKind::Grass=>1.13,PlantKind::Pumpkin=>1.20,
        PlantKind::Cactus=>1.30,_=>1.06}
}
fn ellipse(p:&egui::Painter,center:Pos2,r:Vec2,color:Color32) {
    // Feathered contact shadow (one tiny GPU mesh, no per-frame image decode).
    let mut m=Mesh::default();
    m.vertices.push(Vertex{pos:center,uv:WHITE_UV,color});
    for i in 0..=12 {
        let a=TAU*i as f32/12.0;
        m.vertices.push(Vertex{pos:center+Vec2::new(a.cos()*r.x,a.sin()*r.y),uv:WHITE_UV,color:Color32::TRANSPARENT});
        if i>0 {m.indices.extend_from_slice(&[0,i as u32,i as u32+1]);}
    }
    p.add(egui::Shape::mesh(m));
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn projection_round_trip() {
        let mut camera=Camera::default();camera.reset();
        let p=Projection::new(Rect::from_min_size(Pos2::ZERO,Vec2::new(800.0,600.0)),8.0,&camera);
        let (x,y)=p.inverse(p.point(3.5,6.5));
        assert!((x-3.5).abs()<0.001 && (y-6.5).abs()<0.001);
    }
    #[test] fn stage_quantization_matches_atlas() {assert_eq!(stage_column(0.6),2);assert_eq!(stage_column(1.0),4);}
}

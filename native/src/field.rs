// Original baked farm art, rendered without a browser or DOM.
use eframe::egui::{self, Color32, ColorImage, Pos2, Rect, TextureHandle, TextureOptions, Vec2};
use farm::{GameState, Ground};
use std::collections::BTreeMap;
use crate::content::plant_name;

macro_rules! asset {($name:literal)=>{include_bytes!(concat!("../../web/src/assets/field3d/",$name))};}
pub struct FieldArt {
    textures:BTreeMap<&'static str,TextureHandle>,
}
impl FieldArt {
    pub fn new(ctx:&egui::Context)->Self {
        let assets: &[(&str,&[u8])]=&[
            ("grass_spring",asset!("grass_spring.jpg")),("soil_spring",asset!("soil_spring.jpg")),
            ("grass_summer",asset!("grass_summer.jpg")),("soil_summer",asset!("soil_summer.jpg")),
            ("grass_autumn",asset!("grass_autumn.jpg")),("soil_autumn",asset!("soil_autumn.jpg")),
            ("grass_winter",asset!("grass_winter.jpg")),("soil_winter",asset!("soil_winter.jpg")),
            ("grass",asset!("plants/grass.webp")),("bush",asset!("plants/bush.webp")),
            ("tree",asset!("plants/tree.webp")),("carrot",asset!("plants/carrot.webp")),
            ("pumpkin",asset!("plants/pumpkin.webp")),("sunflower",asset!("plants/sunflower.webp")),
            ("cactus",asset!("plants/cactus.webp")),("hedge",asset!("plants/hedge.webp")),
            ("treasure",asset!("plants/treasure.webp")),("dead_pumpkin",asset!("plants/dead_pumpkin.webp")),
            ("drone",asset!("drone.webp"))
        ];
        let mut textures=BTreeMap::new();
        for &(name,bytes) in assets {
            if let Ok(img)=image::load_from_memory(bytes) {
                let img=img.to_rgba8();
                // Downsample high resolution ground art for a modest GPU footprint.
                let img=if name.contains('_') && !name.starts_with("dead") {
                    image::imageops::resize(&img,512,512,image::imageops::FilterType::Triangle)
                } else {img};
                let pixels=ColorImage::from_rgba_unmultiplied([img.width() as usize,img.height() as usize],img.as_raw());
                textures.insert(name,ctx.load_texture(name,pixels,TextureOptions::LINEAR));
            }
        }
        Self {textures}
    }
    pub fn draw(&self, ui:&mut egui::Ui, state:&GameState, drones:&BTreeMap<u32,(u32,u32)>,season:usize) {
        let extent=ui.available_width().min(ui.available_height()).max(100.0);
        let (rect,_)=ui.allocate_exact_size(Vec2::splat(extent),egui::Sense::hover());
        let painter=ui.painter_at(rect);
        painter.rect_filled(rect,8.0,Color32::from_rgb(15,30,24));
        let n=state.size.max(1);
        let cell=(extent-20.0)/n as f32;
        let origin=rect.min+Vec2::splat(10.0);
        let season=["spring","summer","autumn","winter"][season%4];
        for (idx,tile) in state.tiles.iter().enumerate() {
            let x=idx as u32%n;
            let y=n-1-(idx as u32/n).min(n-1);
            let pos=origin+Vec2::new(x as f32*cell,y as f32*cell);
            let r=Rect::from_min_size(pos,Vec2::splat(cell-0.8));
            let key=format!("{}_{}",if tile.ground==Ground::Soil{"soil"}else{"grass"},season);
            if let Some(tex)=self.textures.get(key.as_str()) {
                painter.image(tex.id(),r,Rect::from_min_max(Pos2::ZERO,Pos2::new(1.0,1.0)),Color32::WHITE);
            } else {
                painter.rect_filled(r,1.0,if tile.ground==Ground::Soil {Color32::from_rgb(103,67,44)}else{Color32::from_rgb(67,120,55)});
            }
            if let Some(p)=&tile.plant {
                if let Some(tex)=self.textures.get(plant_name(p.kind)) {
                    let rows=(tex.size()[1]/288).max(1);
                    let row=(p.variant as usize)%rows;
                    let stage=(p.progress()*4.0).round() as usize;
                    let uv=Rect::from_min_max(Pos2::new(stage as f32/5.0,row as f32/rows as f32),
                        Pos2::new((stage+1) as f32/5.0,(row+1) as f32/rows as f32));
                    painter.image(tex.id(),r,uv,Color32::WHITE);
                }
            }
        }
        for (&id,&(x,y)) in drones {
            if x>=n||y>=n {continue}
            let center=origin+Vec2::new((x as f32+0.5)*cell,(n as f32-y as f32-0.5)*cell);
            let sz=cell.min(100.0).max(12.0);
            if let Some(tex)=self.textures.get("drone") {
                let row=id%4;
                painter.image(tex.id(),Rect::from_center_size(center,Vec2::splat(sz)),
                    Rect::from_min_max(Pos2::new(0.0,row as f32/4.0),Pos2::new(0.125,(row+1) as f32/4.0)),Color32::WHITE);
            } else {painter.circle_filled(center,sz*0.2,Color32::GOLD);}
        }
    }
}

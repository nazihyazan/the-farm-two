//! Original miniature farm models. Units are tiles, Z is up. These are built
//! once for the GL context. Every visible copy shares its model's vertex data.
use std::f32::consts::TAU;

pub const TURF:u8=0;
pub const EARTH:u8=1;
pub const BED:u8=2;
pub const SHADE:u8=3;
pub const MARK:u8=4;
pub const AIRFRAME:u8=5;
pub const ROTOR:u8=6;
pub const PEG:u8=7;
pub const BASE_CROP:u8=8;
pub const N_MODELS:u8=18;
type V=[f32;3];
const WHITE:u32=0xffffff;
const LEAF:u32=0x6caa36;
const LIME:u32=0xafd44d;
const PINE:u32=0x36754d;
const BARK:u32=0x895133;
const INK:u32=0x253945;
const HONEY:u32=0xffb833;

#[derive(Default)]
struct Mesh(Vec<[f32;6]>);
impl Mesh {
    fn tri(&mut self,a:V,b:V,c:V,color:u32){
        let rgb=[((color>>16)&255) as f32/255., ((color>>8)&255) as f32/255., (color&255) as f32/255.];
        for [x,y,z] in [a,b,c]{self.0.push([x,y,z,rgb[0],rgb[1],rgb[2]]);}
    }
    fn quad(&mut self,a:V,b:V,c:V,d:V,col:u32){
        self.tri(a,b,c,col);self.tri(a,c,d,col);
    }
    fn block(&mut self,[x,y,z]:V,[w,d,h]:V,col:u32){
        let (u,v)=(w/2.,d/2.);
        let a=[x-u,y-v,z];let b=[x+u,y-v,z];let c=[x+u,y+v,z];let e=[x-u,y+v,z];
        let top=|p:V|[p[0],p[1],p[2]+h];
        for (p,q) in [(a,b),(b,c),(c,e),(e,a)]{self.quad(p,q,top(q),top(p),col);}
        self.quad(top(a),top(b),top(c),top(e),col);self.quad(a,e,c,b,col);
    }
    fn ring(&mut self,[x,y,z]:V,[rx,ry,h]:V,low:f32,high:f32,sides:usize,col:u32){
        let point=|i:usize,r:f32,dz:f32| {
            let a=TAU*(i as f32+0.5)/sides as f32;
            [x+rx*r*a.cos(),y+ry*r*a.sin(),z+dz]
        };
        for i in 0..sides{
            let a=point(i,low,0.);let b=point(i+1,low,0.);
            let c=point(i+1,high,h);let d=point(i,high,h);
            if low>0.{self.tri(a,b,c,col);}
            if high>0.{self.tri(a,c,d,col);self.tri(d,c,[x,y,z+h],col);}
        }
    }
    fn bud(&mut self,[x,y,z]:V,[w,d,h]:V,col:u32){
        self.ring([x,y,z],[w,d,h*0.44],0.42,1.,7,col);
        self.ring([x,y,z+h*0.44],[w,d,h*0.56],1.,0.46,7,col);
    }
    fn leaves(&mut self,x:f32,y:f32,z:f32,r:f32,h:f32,n:usize) {
        for i in 0..n {
            let a=i as f32*TAU/n as f32;
            let (s,c)=a.sin_cos();
            let p=[x,y,z];let tip=[x+c*r,y+s*r,z+h*(0.8+0.2*(a*3.).cos())];
            let mid=[x+c*r*0.48,y+s*r*0.48,z+h*0.77];
            let width=r*0.29;
            self.quad(p,[mid[0]-s*width,mid[1]+c*width,mid[2]],tip,
                [mid[0]+s*width,mid[1]-c*width,mid[2]],if i%2==0{LIME}else{LEAF});
        }
    }
}
pub fn build(id:u8)->Vec<[f32;6]> {
    let mut m=Mesh::default();
    match id {
        TURF|EARTH=>{
            m.block([0.,0.,-0.092],[1.,1.,0.082],0xd0cebf);
            m.block([0.,0.,-0.01],[0.994,0.994,0.01],WHITE);
            if id==EARTH{
                for i in 0..4 {
                    let y=i as f32*0.234-0.35;
                    m.block([0.,y,0.],[0.91,0.144,0.023],0xf2dfc9);
                    m.block([-0.01,y+0.069,0.],[0.9,0.029,0.018],0xbaa58c);
                }
            }
            for i in 0..15 {
                let x=((37*i+3)%47) as f32/52.-0.44;
                let y=((i*i*5+7*i+1)%43) as f32/48.-0.44;
                let z=if id==EARTH{0.024}else{0.004};
                let c=if i%3==0{0xdedfd1}else{0xfff9d4};
                m.quad([x,y,z],[x+0.043,y,z],[x+0.043,y+0.023,z],[x,y+0.023,z],c);
            }
        }
        BED=>{
            m.block([0.,0.,-0.38],[1.,1.,0.31],0x784c38);
            m.block([0.,0.,-0.29],[1.002,1.002,0.18],0xa96a46);
            m.block([0.,0.,-0.14],[1.005,1.005,0.114],0x679644);
        }
        SHADE=>m.ring([0.,0.,0.],[0.5,0.5,0.001],0.,1.,12,WHITE),
        MARK=>{
            for d in [-0.483,0.483]{
                m.block([d,0.,0.],[0.027,0.938,0.009],WHITE);
                m.block([0.,d,0.],[0.995,0.027,0.009],WHITE);
            }
        }
        AIRFRAME=>{
            // A honey-yellow survey quadcopter with a teal glass canopy.
            for x in [-0.25,0.25]{
                m.block([x,0.,-0.014],[0.059,0.55,0.049],INK);
                m.block([x*0.59,0.,0.],[0.22,0.07,0.051],0xf4d9a1);
                for y in [-0.25,0.25]{
                    m.ring([x,y,0.],[0.064,0.064,0.078],1.,0.86,8,HONEY);
                }
                m.block([x*0.44,0.,-0.115],[0.025,0.216,0.029],INK);
                m.block([x*0.44,0.,-0.093],[0.025,0.034,0.076],INK);
            }
            m.bud([0.,0.,-0.073],[0.19,0.24,0.17],INK);
            m.bud([0.,0.,-0.007],[0.186,0.226,0.16],HONEY);
            m.bud([0.,0.053,0.069],[0.138,0.141,0.103],0x235162);
            m.block([0.,0.144,0.117],[0.142,0.034,0.026],0x8dfde8);
            m.block([0.,-0.124,0.132],[0.102,0.05,0.015],0xfff5cd);
            m.block([0.,0.205,0.026],[0.065,0.088,0.047],0xfdf8cd);
        }
        ROTOR=>{
            m.block([0.,0.,0.],[0.348,0.041,0.014],INK);
            for x in [-0.157,0.157]{m.block([x,0.,0.014],[0.034,0.041,0.009],0xfff4c8);}
            m.ring([0.,0.,0.01],[0.035,0.035,0.028],1.,0.78,7,0xe5e6df);
        }
        PEG=>{
            m.block([0.,0.,-0.3],[0.118,0.118,0.51],BARK);
            m.block([0.,0.,0.14],[0.136,0.136,0.045],0x57392a);
            m.block([0.,0.,0.182],[0.121,0.121,0.047],0xf1c780);
        }
        8=>{ // Meadow tuft
            for (x,y,h) in [(-0.21,0.14,0.27),(0.19,0.07,0.31),(-0.04,-0.16,0.25)] {
                m.leaves(x,y,0.,0.21,h,7);
                m.block([x,y,0.],[0.023,0.023,h],0x769b37);
                m.bud([x,y,h],[0.046,0.046,0.069],0xffe49a);
            }
        }
        9=>{ // Carrots
            for (x,y) in [(-0.2,0.11),(0.19,0.12),(0.,-0.2)] {
                m.ring([x,y,0.],[0.14,0.14,0.136],0.73,1.,7,0xeb6823);
                m.ring([x,y,0.136],[0.14,0.14,0.054],1.,0.56,7,0xffa043);
                m.leaves(x,y,0.155,0.166,0.251,6);
            }
        }
        10|17=>{
            let colors=if id==10{[0xf48327,0xffab34]}else{[0x735541,0x987859]};
            for i in 0..8{
                let a=i as f32*TAU/8.;
                m.bud([0.223*a.cos(),0.223*a.sin(),0.01],[0.18,0.18,0.453],colors[i%2]);
            }
            m.ring([0.,0.,0.12],[0.12,0.12,0.414],1.,0.45,6,BARK);
            if id==10 {m.leaves(0.,0.,0.439,0.195,0.115,3);}
        }
        11=>{
            m.block([0.,0.,0.],[0.053,0.053,0.594],PINE);
            m.leaves(0.,0.,0.143,0.282,0.181,5);
            for i in 0..11{
                let a=i as f32*TAU/11.;
                m.bud([0.234*a.cos(),0.214*a.sin(),0.54+0.07*a.sin()],[0.106,0.111,0.144],0xffc536);
            }
            m.bud([0.,0.,0.554],[0.19,0.19,0.184],0x74422b);
            m.bud([0.,0.,0.71],[0.096,0.096,0.042],0xc18137);
        }
        12|13=>{
            let h=if id==13{0.393}else{0.013};
            m.ring([0.,0.,0.],[0.118,0.118,h+0.24],1.,0.66,7,BARK);
            for (x,y,d,c) in [(-0.159,0.103,0.,PINE),(0.161,0.062,0.031,LEAF),(-0.079,-0.123,0.115,0x78b43c),(0.024,0.05,0.237,0x99c949)]{
                m.bud([x,y,h+d],[0.294,0.28,0.353],c);
            }
            for (x,y,d) in [(-0.23,-0.23,0.33),(0.25,-0.12,0.275),(0.04,0.193,0.504)] {
                m.bud([x,y,h+d],[0.047,0.047,0.085],0xf16549);
            }
        }
        14=>{
            m.bud([0.,0.,0.],[0.161,0.144,0.731],0x419273);
            for x in [-0.23,0.23] {
                let h=if x<0.{0.154}else{0.274};
                m.block([x*0.5,0.,h],[0.269,0.132,0.109],0x388865);
                m.bud([x,0.,h],[0.105,0.098,0.31],0x5aaa74);
            }
            m.leaves(0.,0.,0.67,0.104,0.046,5);
            m.bud([0.,0.,0.713],[0.082,0.082,0.12],0xff6874);
        }
        15=>{
            m.block([0.,0.,0.],[0.914,0.908,0.463],PINE);
            for x in [-0.222,0.222]{for y in [-0.222,0.222]{
                m.bud([x,y,0.336],[0.285,0.283,0.289],LEAF);
            }}
        }
        16=>{
            m.block([0.,0.,0.],[0.642,0.473,0.338],BARK);
            m.block([0.,0.,0.31],[0.665,0.49,0.137],0xb26736);
            for d in [-0.234,0.234]{m.block([d,0.,0.012],[0.064,0.503,0.454],HONEY);}
            m.block([0.,0.,0.229],[0.691,0.517,0.061],HONEY);
            m.block([0.,-0.26,0.158],[0.127,0.049,0.166],0xffdd75);
        }
        _=>unreachable!(),
    }
    m.0
}

#[cfg(test)]
mod tests {
    #[test]
    fn foundation_does_not_cover_the_soil() {
        let top=super::build(super::BED).iter().map(|v|v[2]).fold(f32::NEG_INFINITY,f32::max);
        assert!(top < -0.01);
    }
    #[test]
    fn geometry_has_finite_complete_triangles() {
        for id in 0..super::N_MODELS {
            let v=super::build(id);
            assert!(!v.is_empty() && v.len()%3==0);
            assert!(v.iter().flatten().all(|v| v.is_finite()));
        }
    }
}

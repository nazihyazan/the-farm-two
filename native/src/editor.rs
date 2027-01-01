//! Small native Rust syntax highlighter. Cached galley: no allocation or
//! tokenization for an unchanged editor at idle.
use eframe::egui::{self, Color32, FontId, TextFormat};
use eframe::egui::text::{Galley, LayoutJob};
use std::{ops::Range,sync::Arc};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Kind { Plain, Keyword, Type, Number, String, Comment, Api, Symbol }
#[derive(Clone)]
struct Token {range:Range<usize>,kind:Kind,line:u32}

#[derive(Default)]
pub struct EditorCache {
    source:String,
    tokens:Vec<Token>,
    galley:Option<Arc<Galley>>,
    line:Option<u32>,
    points:f32,
}
impl EditorCache {
    fn layout(&mut self,ui:&egui::Ui,source:&str,active:Option<u32>)->Arc<Galley> {
        let ppp=ui.ctx().pixels_per_point();
        let changed=self.source!=source;
        if changed {
            self.source.clear();self.source.push_str(source);
            self.tokens=lex(source);self.galley=None;
        }
        if self.line!=active || self.points!=ppp {self.galley=None;}
        if let Some(g)=&self.galley{return g.clone()}
        let mut job=LayoutJob::default();
        job.wrap.max_width=f32::INFINITY;
        let font=FontId::monospace(14.0);
        for token in &self.tokens {
            let foreground=match token.kind {
                Kind::Plain=>Color32::from_rgb(220,228,222),
                Kind::Keyword=>Color32::from_rgb(198,165,241),
                Kind::Type=>Color32::from_rgb(122,203,221),
                Kind::Number=>Color32::from_rgb(232,188,126),
                Kind::String=>Color32::from_rgb(184,216,135),
                Kind::Comment=>Color32::from_rgb(114,147,139),
                Kind::Api=>Color32::from_rgb(123,221,171),
                Kind::Symbol=>Color32::from_rgb(160,180,185),
            };
            job.append(&source[token.range.clone()],0.0,TextFormat{
                font_id:font.clone(),color:foreground,
                background:if active==Some(token.line){Color32::from_rgb(44,75,60)}else{Color32::TRANSPARENT},
                ..Default::default()
            });
        }
        if self.tokens.is_empty(){job.append("",0.0,TextFormat{font_id:font,..Default::default()});}
        let galley=ui.fonts(|f|f.layout_job(job));
        self.galley=Some(galley.clone());self.line=active;self.points=ppp;galley
    }
    pub fn show(&mut self,ui:&mut egui::Ui,code:&mut String,active:Option<u32>,editable:bool,height:f32)->bool {
        let mut changed=false;
        // Unwrapped text keeps actual Rust source lines stable. The vertical
        // scroll area is shared by the editor and gutter; horizontal scrolling
        // is local to long code lines.
        let count=code.lines().count().max(1)+usize::from(code.ends_with('\n'));
        egui::ScrollArea::both().id_salt("rust_source").max_height(height.max(100.0)).auto_shrink([false,false]).show(ui,|ui|{
            ui.horizontal_top(|ui|{
                // Line number gutter uses the same monospaced font size.
                let digits=(1..=count).map(|i|format!("{i:>3}")).collect::<Vec<_>>().join("\n");
                ui.add(egui::Label::new(egui::RichText::new(digits).monospace().size(14.0).color(Color32::from_rgb(96,121,117))).selectable(false));
                ui.separator();
                let mut layouter=|ui:&egui::Ui,buffer:&str,_width:f32|self.layout(ui,buffer,active);
                let edit=egui::TextEdit::multiline(code).id_salt("program_code")
                    .code_editor().font(FontId::monospace(14.0)).interactive(editable)
                    .desired_width(ui.available_width().max(235.0)).desired_rows(count.max(15))
                    .layouter(&mut layouter);
                changed=ui.add(edit).changed();
            });
        });
        changed
    }
}
fn lex(src:&str)->Vec<Token> {
    let bytes=src.as_bytes();
    let mut i=0;
    let mut line=1u32;
    let mut out=Vec::new();
    // Every span is split at newlines so a highlighted trace line has a
    // consistent background even inside a multiline Rust token.
    let push=|out:&mut Vec<Token>,start:usize,end:usize,kind:Kind,line:&mut u32|{
        let mut from=start;
        for at in start..end {
            if bytes[at]==b'\n' {
                out.push(Token{range:from..at+1,kind,line:*line});
                *line+=1;from=at+1;
            }
        }
        if from<end{out.push(Token{range:from..end,kind,line:*line});}
    };
    while i<bytes.len() {
        let start=i;
        let b=bytes[i];
        let kind=if bytes.get(i..i+2)==Some(b"//") {
            i+=2;while i<bytes.len()&&bytes[i]!=b'\n'{i+=1} Kind::Comment
        } else if bytes.get(i..i+2)==Some(b"/*") {
            i+=2;let mut depth=1;
            while i<bytes.len()&&depth>0{
                if bytes.get(i..i+2)==Some(b"/*"){depth+=1;i+=2;}
                else if bytes.get(i..i+2)==Some(b"*/"){depth-=1;i+=2;}
                else{i+=1}
            } Kind::Comment
        } else if b==b'"' {
            i+=1;while i<bytes.len(){
                if bytes[i]==b'\\'{i=(i+2).min(bytes.len());}
                else if bytes[i]==b'"'{i+=1;break}
                else {i+=1}
            } Kind::String
        } else if b.is_ascii_digit() {
            i+=1;while i<bytes.len()&&(bytes[i].is_ascii_alphanumeric()||bytes[i]==b'_'||(bytes[i]==b'.'&&bytes.get(i+1).is_some_and(u8::is_ascii_digit))){i+=1} Kind::Number
        } else if b.is_ascii_alphabetic()||b==b'_'||b>=128 {
            // UTF-8 continuation bytes stay within their source token.
            i+=1;while i<bytes.len()&&(bytes[i].is_ascii_alphanumeric()||bytes[i]==b'_'||bytes[i]>=128){i+=1}
            let word=&src[start..i];
            match word {
                "as"|"async"|"await"|"break"|"const"|"continue"|"crate"|"else"|"enum"|"extern"|"false"|"fn"|"for"|"if"|"impl"|"in"|"let"|"loop"|"match"|"mod"|"move"|"mut"|"pub"|"ref"|"return"|"self"|"Self"|"static"|"struct"|"super"|"trait"|"true"|"type"|"unsafe"|"use"|"where"|"while"=>Kind::Keyword,
                "harvest"|"plant"|"move_dir"|"can_harvest"|"till"|"get_pos_x"|"get_pos_y"|"get_world_size"|"get_time"|"get_water"|"get_entity_type"|"get_ground_type"|"num_items"|"num_unlocked"|"spawn_drone"|"join"|"max_drones"|"measure"|"get_companion"|"swap"|"use_item"|"unlock"|"println"|"print"|"format"=>Kind::Api,
                "u8"|"u16"|"u32"|"u64"|"u128"|"usize"|"i8"|"i16"|"i32"|"i64"|"i128"|"isize"|"f32"|"f64"|"bool"|"str"|"char"=>Kind::Type,
                _ if word.as_bytes()[0].is_ascii_uppercase()=>Kind::Type,
                _=>Kind::Plain,
            }
        } else if b.is_ascii_whitespace() {
            i+=1;while i<bytes.len()&&bytes[i].is_ascii_whitespace(){i+=1} Kind::Plain
        } else {i+=1;Kind::Symbol};
        push(&mut out,start,i,kind,&mut line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn lexer_preserves_all_utf8_bytes() {
        let src="fn main() {\n // مرحبا\n println!(\"é 🌱\"); /* x\n/* y */ z */\n }";
        let tokens=lex(src);
        let reconstructed=tokens.iter().map(|t|&src[t.range.clone()]).collect::<String>();
        assert_eq!(reconstructed,src);
        assert!(tokens.iter().any(|t|t.kind==Kind::Comment&&t.line==2));
    }
}

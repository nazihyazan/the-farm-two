#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod content;
mod field;
mod save;

use content::Content;
use eframe::egui::{self, Color32, RichText};
use farm::{economy, Catalog, GameState, RunOutput, Unlock};
use farm_server::{LocalRunner, ServerOptions};
use serde_json::Value;
use std::{collections::BTreeMap, path::PathBuf, sync::mpsc, time::{Duration, Instant}};

#[derive(Clone,Copy,PartialEq,Eq)]
enum Mode { Farm, Academy, Trials, Trophies, Guide }
struct Replay {
    output:RunOutput, state:GameState, index:usize, clock:f64,
    drones:BTreeMap<u32,(u32,u32)>, last:Instant, paused:bool,
}
impl Replay {
    fn new(output:RunOutput,state:GameState)->Self {
        let clock=output.meta.time_start;
        Self{output,state,index:0,clock,drones:BTreeMap::from([(0,(0,0))]),last:Instant::now(),paused:false}
    }
    fn tick(&mut self,speed:f64)->bool {
        let now=Instant::now();
        let dt=now.duration_since(self.last).as_secs_f64().min(0.1);
        self.last=now;
        if self.paused{return false}
        self.clock=(self.clock+dt*speed).min(self.output.meta.time_end+0.001);
        self.apply_until();
        self.clock>=self.output.meta.time_end && self.index>=self.output.events.len()
    }
    fn apply_until(&mut self) {
        while let Some(e)=self.output.events.get(self.index) {
            if e.t>self.clock {break}
            if let Some(snapshot)=&e.snapshot {self.state=snapshot.clone()}
            else {
                for (&item,&delta) in &e.res {
                    let amount=self.state.resources.entry(item).or_default();
                    if delta>=0 {*amount=amount.saturating_add(delta as u64)}else{*amount=amount.saturating_sub(delta.unsigned_abs())}
                }
                for patch in &e.patches {if let Some(tile)=self.state.tiles.get_mut(patch.i){*tile=patch.tile.clone()}}
                if let Some(u)=&e.unlock {self.state.unlocks.insert(u.tech,u.level);}
            }
            if e.kind=="leave" {self.drones.remove(&e.drone);}
            else if e.kind=="move" {self.drones.insert(e.drone,(e.x,e.y));}
            if let Some(d)=&e.new_drone {self.drones.insert(d.id,(d.x,d.y));}
            self.index+=1;
        }
        self.state.time=self.clock;
    }
    fn step(&mut self) {
        let next=self.output.events.get(self.index).map(|e|e.t).unwrap_or(self.output.meta.time_end);
        self.clock=next.max(self.clock).min(self.output.meta.time_end+0.001);
        self.apply_until();
    }
}
struct Worker {rx:mpsc::Receiver<Value>, start:GameState, source:String, exercise:Option<usize>}
struct Game {
    content:Content, catalog:Catalog, art:field::FieldArt, save:save::Save, path:PathBuf,
    runner:LocalRunner, mode:Mode, selected:Option<usize>, practice_code:String,
    worker:Option<Worker>, replay:Option<Replay>, replay_exercise:Option<usize>, speed:f64,
    practice_result:Option<GameState>, checks:Vec<(String,bool)>, console:String, status:String,
    dirty:bool, last_edit:Instant, protect_save:bool, import_path:String, confirm_reset:bool,
    show_solution:bool, show_hints:bool, drone_idle:BTreeMap<u32,(u32,u32)>,
}
impl Game {
    fn new(ctx:&egui::Context)->Self {
        let content=Content::load();
        let catalog=economy::catalog();
        let path=save::directory().join("save.json");
        let mut status=String::from("Ready");let mut protect_save=false;
        let save=if path.exists() {
            match save::load(&path) {Ok(s)=>s,Err(e)=>{status=format!("Save not overwritten: {e}. Import a valid save or confirm New game.");protect_save=true;save::Save::fresh(content.starter.clone())}}
        }else{save::Save::fresh(content.starter.clone())};
        let mut opts=ServerOptions::from_env(None);
        if std::env::var_os("FARM_CACHE_DIR").is_none(){opts.cache_root=save::directory().join("jobs");}
        let mut visuals=egui::Visuals::dark();
        visuals.panel_fill=Color32::from_rgb(19,31,28);
        visuals.window_fill=Color32::from_rgb(25,43,36);
        visuals.selection.bg_fill=Color32::from_rgb(58,111,79);
        ctx.set_visuals(visuals);
        Self {content,catalog,art:field::FieldArt::new(ctx),save,path,runner:LocalRunner::new(opts),
            mode:Mode::Farm,selected:None,practice_code:String::new(),worker:None,replay:None,replay_exercise:None,
            speed:4.0,practice_result:None,checks:vec![],console:String::new(),status,dirty:false,last_edit:Instant::now(),
            protect_save,import_path:String::new(),confirm_reset:false,show_solution:false,show_hints:false,drone_idle:BTreeMap::from([(0,(0,0))])}
    }
    fn busy(&self)->bool {self.worker.is_some()||self.replay.is_some()}
    fn mark_dirty(&mut self){self.dirty=true;self.last_edit=Instant::now()}
    fn persist(&mut self) {
        if self.protect_save||!self.dirty {return}
        match save::write(&self.path,&self.save){Ok(())=>self.dirty=false,Err(e)=>self.status=format!("Save failed: {e}")}
    }
    fn switch(&mut self,mode:Mode) {
        if !self.busy()&&self.mode!=mode{self.mode=mode;self.selected=None;self.practice_result=None;self.checks.clear();self.console.clear();self.show_hints=false;self.show_solution=false;}
    }
    fn unlocked(&self,i:usize)->bool {
        let e=&self.content.exercises[i];
        let prior=self.content.exercises[..i].iter().rev().find(|p|p.chapter.is_some()==e.chapter.is_some());
        prior.is_none_or(|p| if e.chapter.is_some(){self.save.academy.contains(&p.id)}else{self.save.trials.contains_key(&p.id)})
    }
    fn select(&mut self,i:usize){
        if self.busy()||!self.unlocked(i){return}
        self.selected=Some(i);self.practice_code=self.content.exercises[i].starter.clone();
        self.practice_result=None;self.checks.clear();self.console.clear();self.show_hints=false;self.show_solution=false;
    }
    fn launch(&mut self,ctx:&egui::Context) {
        if self.busy(){return}
        let exercise=if self.mode==Mode::Farm{None}else{self.selected};
        if self.mode!=Mode::Farm&&exercise.is_none(){return}
        let (source,start)=match exercise {
            Some(i)=>(self.practice_code.clone(),self.content.exercises[i].state()),
            None=>(self.save.code.clone(),self.save.state.clone()),
        };
        let runner=self.runner.clone();
        let ctx=ctx.clone();let code=source.clone();let state=start.clone();
        let (tx,rx)=mpsc::channel();
        std::thread::spawn(move||{
            let result=match tokio::runtime::Builder::new_current_thread().enable_all().build(){
                Ok(rt)=>rt.block_on(runner.run(code,state)),Err(e)=>serde_json::json!({"ok":false,"message":e.to_string()})
            };
            let _=tx.send(result);ctx.request_repaint();
        });
        self.worker=Some(Worker{rx,start,source,exercise});self.status="Compiling and running the isolated Rust program…".into();self.console.clear();self.checks.clear();
    }
    fn poll(&mut self) {
        let Some(worker)=self.worker.as_ref()else{return};
        let value=match worker.rx.try_recv(){
            Ok(v)=>v,Err(mpsc::TryRecvError::Empty)=>return,
            Err(_)=>serde_json::json!({"ok":false,"message":"Runner stopped unexpectedly."})
        };
        let worker=self.worker.take().unwrap();
        let text=|key:&str|value[key].as_str().unwrap_or("").to_string();
        if value["ok"]!=true {
            self.status=text("message");self.console=format!("{}\n{}\n{}",text("raw"),text("stderr"),text("stdout"));return
        }
        let Ok(output)=serde_json::from_value::<RunOutput>(value["result"].clone())else{self.status="Invalid runtime output".into();return};
        let stdout=text("stdout");self.console=format!("{}\n{}",stdout,text("stderr"));
        self.status=format!("{} actions · {:.1}s simulated · compile {} ms",output.meta.actions,output.meta.time_end-output.meta.time_start,value["compile_ms"].as_u64().unwrap_or(0));
        if let Some(i)=worker.exercise {
            let e=&self.content.exercises[i];
            let flags=content::check(&e.id,&worker.source,&stdout,&output);
            self.checks=std::iter::once(("Compiles and runs without errors".into(),true)).chain(e.goals.iter().enumerate().map(|(j,g)|(g.clone(),flags.get(j).copied().unwrap_or(false)))).collect();
            if flags.len()==e.goals.len()&&flags.iter().all(|v|*v){
                if e.chapter.is_some(){self.save.academy.insert(e.id.clone());}
                else {let medal=if output.meta.actions<=e.gold.unwrap_or(0){3}else if output.meta.actions<=e.silver.unwrap_or(0){2}else{1};let old=self.save.trials.entry(e.id.clone()).or_default();*old=(*old).max(medal);}
                self.mark_dirty();self.persist();
            }
        }
        self.replay_exercise=worker.exercise;
        self.replay=Some(Replay::new(output,worker.start));
    }
    fn finish(&mut self) {
        if let Some(replay)=self.replay.take(){
            if self.replay_exercise.take().is_some(){self.practice_result=Some(replay.output.state);}
            else {self.save.state=replay.output.state;self.mark_dirty();self.persist();}
        }
    }
    fn shown_state(&self)->&GameState {
        if let Some(r)=&self.replay {&r.state}
        else if let Some(s)=&self.practice_result {s}
        else if let Some(w)=&self.worker {&w.start}
        else {&self.save.state}
    }
    fn reset(&mut self,rewrite:bool) {
        if self.busy(){return}
        self.save.state=economy::new_game(if rewrite{self.save.state.legacy.saturating_add(1)}else{0});
        if !rewrite {self.save.code=self.content.starter.clone()}
        self.protect_save=false;self.confirm_reset=false;self.mark_dirty();self.persist();self.status="New farm created.".into();
    }
    fn trophy(&self,id:&str)->(u64,u64){
        let s=&self.save.state;let st=&s.stats;
        let academy=self.save.academy.len() as u64;let trials=self.save.trials.len() as u64;
        let gold=self.save.trials.values().filter(|&&m|m==3).count() as u64;
        let league=|n|self.content.exercises.iter().filter(|e|e.league==Some(n)&&self.save.trials.contains_key(&e.id)).count() as u64;
        match id {
            "first-harvest"=>(st.total_harvests,1),"green-thumb"=>(st.plants_planted,100),"shift-hand"=>(st.shifts,10),
            "land-baron"=>(s.size as u64,8),"wide-horizon"=>(s.size as u64,16),"farm-empire"=>(s.size as u64,32),
            "research-scholar"=>(self.catalog.techs.iter().map(|t|s.level(t.id) as u64).sum(),self.catalog.techs.iter().map(|t|t.max_level as u64).sum()),
            "pumpkin-architect"=>(st.max_fusion,9),"cactus-whisperer"=>(st.best_chain,16),"maze-runner"=>(st.mazes_solved,1),
            "crop-rotator"=>(st.rotated_harvests,100),"legendary-farmer"=>(s.level(Unlock::Leaderboard) as u64,1),"rewritten"=>(s.legacy as u64,1),
            "academy-first"=>(academy,1),"academy-ten"=>(academy,10),"academy-twenty"=>(academy,20),"academy-legend"=>(academy,35),
            "trial-first"=>(trials,1),"trial-gold-ten"=>(gold,10),"league-sprout"=>(league(1),8),"league-market"=>(league(2),8),
            "league-engineer"=>(league(3),8),"league-mastery"=>(league(4),8),"trial-perfect"=>(gold,32),_ => (0,1)
        }
    }
}
impl eframe::App for Game {
    fn update(&mut self,ctx:&egui::Context,_frame:&mut eframe::Frame){
        self.poll();
        if self.replay.as_mut().is_some_and(|r|r.tick(self.speed)){self.finish()}
        if self.replay.is_some(){ctx.request_repaint_after(Duration::from_millis(16));}
        if self.dirty {
            if self.last_edit.elapsed()>=Duration::from_millis(600){self.persist()}
            else{ctx.request_repaint_after(Duration::from_millis(600));}
        }
        egui::TopBottomPanel::top("nav").show(ctx,|ui|{
            ui.horizontal_wrapped(|ui|{
                ui.heading(RichText::new("THE FARMER WAS REWRITTEN").color(Color32::from_rgb(219,192,123)));
                for (mode,label) in [(Mode::Farm,"Farm"),(Mode::Academy,"Academy"),(Mode::Trials,"Trials"),(Mode::Trophies,"Trophies"),(Mode::Guide,"Reference")]{
                    if ui.add_enabled(!self.busy(),egui::Button::new(label).selected(self.mode==mode)).clicked(){self.switch(mode)}
                }
            });
            ui.label(&self.status);
        });
        if matches!(self.mode,Mode::Farm|Mode::Academy|Mode::Trials) {
            egui::SidePanel::left("research").default_width(280.0).resizable(true).show(ctx,|ui|{
                if self.mode==Mode::Farm {
                    ui.heading("Research");
                    ui.label(format!("Field {} × {} · Legacy {}",self.save.state.size,self.save.state.size,self.save.state.legacy));
                    let mut buy=None;let busy=self.busy();
                    egui::ScrollArea::vertical().show(ui,|ui|{
                        for tech in &self.catalog.techs {
                            let level=self.save.state.level(tech.id);
                            ui.group(|ui|{
                                ui.label(RichText::new(format!("{}  {}/{}",tech.name,level,tech.max_level)).strong());
                                ui.label(&tech.tagline);
                                if let Some(next)=tech.levels.get(level as usize){
                                    let cost=next.cost.iter().map(|c|format!("{} {}",c.amount,c.item.display_name())).collect::<Vec<_>>().join(" · ");
                                    ui.small(cost);
                                    let allowed=economy::prereqs_met(&self.save.state,tech.id)&&economy::can_afford(&self.save.state,&next.cost);
                                    if ui.add_enabled(!busy&&allowed,egui::Button::new("Research")).clicked(){buy=Some(tech.id);}
                                    if !economy::prereqs_met(&self.save.state,tech.id){ui.small(economy::missing_prereqs(&self.save.state,tech.id).join(", "));}
                                }
                            });
                        }
                    });
                    if let Some(t)=buy {match economy::purchase(&mut self.save.state,t){Ok(_)=>{self.mark_dirty();self.persist()},Err(e)=>self.status=e}}
                } else {
                    let academy=self.mode==Mode::Academy;
                    ui.heading(if academy{"Rust Trail Academy"}else{"Harvest Trials"});
                    ui.label(if academy{format!("{}/35 completed · {} XP",self.save.academy.len(),self.content.exercises.iter().filter(|e|self.save.academy.contains(&e.id)).map(|e|e.xp.unwrap_or(0)).sum::<u32>())}else{format!("{}/32 completed",self.save.trials.len())});
                    let mut selected=None;
                    egui::ScrollArea::vertical().show(ui,|ui|{
                        for (i,e) in self.content.exercises.iter().enumerate().filter(|(_,e)|e.chapter.is_some()==academy){
                            let completed=if academy{self.save.academy.contains(&e.id)}else{self.save.trials.contains_key(&e.id)};
                            let label=format!("{} {} · {}",if completed{"✓"}else if self.unlocked(i){"•"}else{"🔒"},e.chapter.or(e.league).unwrap_or(0),e.title);
                            if ui.add_enabled(!self.busy()&&self.unlocked(i),egui::Button::new(label).selected(self.selected==Some(i))).clicked(){selected=Some(i)}
                        }
                    });
                    if let Some(i)=selected{self.select(i)}
                }
            });
            egui::SidePanel::right("editor").default_width(490.0).resizable(true).show(ctx,|ui|{
                ui.heading(if self.mode==Mode::Farm{"Rust editor"}else{"Exercise"});
                if self.mode!=Mode::Farm && self.selected.is_none(){ui.label("Select an unlocked exercise.");return}
                let busy=self.busy();
                if let Some(i)=self.selected{
                    let e=&self.content.exercises[i];
                    ui.label(RichText::new(&e.title).strong());ui.small(&e.concept);ui.label(&e.objective);
                    ui.horizontal(|ui|{ui.toggle_value(&mut self.show_hints,"Hints");ui.toggle_value(&mut self.show_solution,"Solution");});
                    if self.show_hints {for hint in &e.hints{ui.label(hint);}}
                    if self.show_solution {if ui.add_enabled(!busy,egui::Button::new("Load solution")).clicked(){self.practice_code=e.solution.clone();}}
                }else{
                    egui::ComboBox::from_label("Templates").selected_text("Load a template").show_ui(ui,|ui|{
                        for t in &self.content.templates{if ui.add_enabled(!busy,egui::Button::new(&t.name)).on_hover_text(&t.description).clicked(){self.save.code=t.code.clone();self.dirty=true;self.last_edit=Instant::now();}}
                    });
                }
                let code=if self.mode==Mode::Farm{&mut self.save.code}else{&mut self.practice_code};
                let edit=egui::TextEdit::multiline(code).code_editor().desired_width(f32::INFINITY).desired_rows(15);
                let changed=ui.add_enabled(!busy,edit).changed();
                if changed&&self.mode==Mode::Farm{self.mark_dirty()}
                ui.horizontal(|ui|{
                    if ui.add_enabled(!busy,egui::Button::new("Run Rust  ▶")).clicked(){self.launch(ctx)}
                    if let Some(r)=self.replay.as_mut(){
                        if ui.button(if r.paused{"Resume"}else{"Pause"}).clicked(){r.paused=!r.paused;}
                        if ui.button("Step").clicked(){r.paused=true;r.step();}
                    }
                    if ui.add_enabled(self.replay.is_some(),egui::Button::new("Skip replay")).clicked(){self.finish()}
                });
                ui.add(egui::Slider::new(&mut self.speed,1.0..=32.0).text("Replay speed"));
                ui.separator();ui.label(RichText::new("Output").strong());
                egui::ScrollArea::vertical().max_height(180.0).show(ui,|ui|{ui.monospace(&self.console);for (label,passed) in &self.checks{ui.colored_label(if *passed{Color32::LIGHT_GREEN}else{Color32::LIGHT_RED},format!("{} {label}",if *passed{"✓"}else{"×"}));}});
            });
        }
        egui::CentralPanel::default().show(ctx,|ui|{
            if self.mode==Mode::Trophies {
                ui.heading("Trophies");
                egui::ScrollArea::vertical().show(ui,|ui|{
                    for t in &self.content.achievements {
                        let (current,target)=self.trophy(&t.id);
                        ui.group(|ui|{
                            ui.label(RichText::new(format!("{} · {}  {}/{}",t.group,t.title,current.min(target),target)).strong().color(if current>=target{Color32::GOLD}else{Color32::LIGHT_GRAY}));
                            ui.label(&t.description);ui.add(egui::ProgressBar::new((current as f32/target.max(1) as f32).min(1.0)));
                        });
                    }
                });
            }else if self.mode==Mode::Guide {
                ui.heading("Farm API reference");
                egui::ScrollArea::vertical().show(ui,|ui|{
                    for group in &self.content.api_groups{
                        ui.heading(&group.title);ui.label(&group.blurb);
                        for entry in &group.entries{ui.monospace(&entry.signature);ui.label(&entry.desc);if let Some(note)=&entry.note{ui.small(note);}}
                    }
                    for ty in &self.content.api_types{ui.label(ty.to_string());}
                    for rule in &self.content.field_rules{ui.heading(&rule.title);ui.label(&rule.body);}
                });
            }else{
                let busy=self.busy();
                ui.horizontal_wrapped(|ui|{
                    if self.mode==Mode::Farm {
                        if ui.add_enabled(!busy,egui::Button::new("New game")).clicked(){self.confirm_reset=true}
                        if self.save.state.level(Unlock::Leaderboard)>0&&ui.add_enabled(!busy,egui::Button::new("Rewrite +")).clicked(){self.reset(true)}
                    }
                    let old=self.save.season;
                    egui::ComboBox::from_id_salt("season").selected_text(["Spring","Summer","Autumn","Winter"][old%4]).show_ui(ui,|ui|{
                        for (i,season) in ["Spring","Summer","Autumn","Winter"].iter().enumerate(){ui.selectable_value(&mut self.save.season,i,*season);}
                    });
                    if old!=self.save.season{self.mark_dirty()}
                });
                if self.confirm_reset {
                    ui.horizontal(|ui|{
                        ui.label("Reset the main farm and code?");
                        if ui.button("Confirm reset").clicked(){self.reset(false)}
                        if ui.button("Cancel").clicked(){self.confirm_reset=false}
                    });
                }
                if self.mode==Mode::Farm {
                    ui.collapsing("Save & import",|ui|{
                        ui.small(self.path.display().to_string());
                        ui.text_edit_singleline(&mut self.import_path);
                        if ui.add_enabled(!busy,egui::Button::new("Import JSON save")).clicked(){
                            match save::load(&PathBuf::from(&self.import_path)){
                                Ok(s)=>{self.save=s;self.protect_save=false;self.mark_dirty();self.persist();self.status="Save imported.".into()},
                                Err(e)=>self.status=format!("Import failed: {e}")
                            }
                        }
                    });
                }
                // Build a training plot before the first run, not the main farm.
                let training=if self.replay.is_none()&&self.worker.is_none()&&self.practice_result.is_none(){self.selected.map(|i|self.content.exercises[i].state())}else{None};
                let state=training.as_ref().unwrap_or_else(||self.shown_state());
                ui.horizontal_wrapped(|ui|{ui.label(format!("Time {:.1}s",state.time));for item in &self.catalog.items{let n=state.amount(item.id);if n>0{ui.label(format!("{}: {}",item.name,n));}}});
                let drones=self.replay.as_ref().map(|r|&r.drones).unwrap_or(&self.drone_idle);
                self.art.draw(ui,state,drones,self.save.season);
            }
        });
    }
    fn on_exit(&mut self,_gl:Option<&eframe::glow::Context>){
        // Preserve completed farm shifts even if the window closes mid-replay.
        if self.replay.is_some(){self.finish()}self.persist();
    }
}
fn main()->eframe::Result<()> {
    let options=eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_inner_size([1500.0,900.0]).with_min_inner_size([1000.0,650.0]),..Default::default()};
    eframe::run_native("The Farmer Was Rewritten — Native Rust",options,Box::new(|cc|Ok(Box::new(Game::new(&cc.egui_ctx)))))
}

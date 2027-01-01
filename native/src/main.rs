#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod content;
mod editor;
mod field;
mod scene;
mod models;
mod learning;
mod replay;
mod save;

use content::Content;
use eframe::egui::{self, Color32, RichText, Vec2};
use farm::{economy, Catalog, GameState, RunOutput, Unlock};
use farm_server::{LocalRunner, ServerOptions};
use replay::{Replay,DronePose};
use serde_json::Value;
use std::{path::PathBuf, sync::mpsc, time::{Duration, Instant}};

const ACCENT:Color32=Color32::from_rgb(110,204,157);
const MUTED:Color32=Color32::from_rgb(141,166,160);
const GOLD:Color32=Color32::from_rgb(236,194,113);

#[derive(Clone,Copy,PartialEq,Eq)]
enum Mode { Farm, Academy, Trials }
#[derive(Clone,Copy,PartialEq,Eq)]
enum Drawer { Research, Library, Reference, Trophies, Templates, Settings, Solution }
struct SmokeCapture {path:PathBuf, start:Instant, requested:bool}
struct Worker {rx:mpsc::Receiver<Value>, start:GameState, source:String, exercise:Option<usize>, paused:bool}
struct Game {
    content:Content, catalog:Catalog, art:field::FieldArt, save:save::Save, path:PathBuf,
    runner:LocalRunner, mode:Mode, drawer:Option<Drawer>,
    selected:Option<usize>, practice_code:String, training_start:Option<GameState>,
    worker:Option<Worker>, replay:Option<Replay>, replay_exercise:Option<usize>, speed:f64,
    practice_landing:Option<DronePose>, practice_result:Option<GameState>, checks:Vec<(String,bool)>, console:String, status:String,
    dirty:bool, last_edit:Instant, protect_save:bool, import_path:String, confirm_reset:bool,
    hint_count:usize, show_objective:bool, output_open:bool, error_line:Option<u32>,
    camera:field::Camera, editor:editor::EditorCache, query:String,
    reset_practice:bool, smoke:Option<SmokeCapture>,
}
impl Game {
    fn new(ctx:&egui::Context)->Self {
        let content=Content::load();
        let catalog=economy::catalog();
        let path=save::directory().join("save.json");
        let mut status=String::from("Ready");let mut protect_save=false;
        let save=if path.exists() {
            match save::load(&path) {
                Ok(s)=>s,
                Err(e)=>{status=format!("Save not overwritten: {e}. Import a valid save or confirm New game.");protect_save=true;save::Save::fresh(content.starter.clone())}
            }
        }else{save::Save::fresh(content.starter.clone())};
        let mut opts=ServerOptions::from_env(None);
        if std::env::var_os("FARM_CACHE_DIR").is_none(){opts.cache_root=save::directory().join("jobs");}
        let mut style=(*ctx.style()).clone();
        let mut visuals=egui::Visuals::dark();
        visuals.panel_fill=Color32::from_rgb(22,31,33);
        visuals.window_fill=Color32::from_rgb(28,42,43);
        visuals.extreme_bg_color=Color32::from_rgb(15,22,25);
        visuals.selection.bg_fill=Color32::from_rgb(49,101,78);
        visuals.widgets.inactive.bg_fill=Color32::from_rgb(37,50,52);
        visuals.widgets.hovered.bg_fill=Color32::from_rgb(52,75,71);
        visuals.widgets.active.bg_fill=Color32::from_rgb(47,105,78);
        style.visuals=visuals;style.spacing.item_spacing=Vec2::new(9.0,8.0);
        style.spacing.button_padding=Vec2::new(11.0,7.0);ctx.set_style(style);
        let mut camera=field::Camera::default();camera.reset();
        let smoke=std::env::var_os("FARM_UI_SCREENSHOT").map(|p|SmokeCapture{path:p.into(),start:Instant::now(),requested:false});
        let mut game=Self {content,catalog,art:field::FieldArt::default(),save,path,runner:LocalRunner::new(opts),
            mode:Mode::Farm,drawer:None,selected:None,practice_code:String::new(),training_start:None,
            worker:None,replay:None,replay_exercise:None,speed:2.0,practice_landing:None,practice_result:None,checks:vec![],
            console:String::new(),status,dirty:false,last_edit:Instant::now(),protect_save,import_path:String::new(),
            confirm_reset:false,hint_count:0,show_objective:true,output_open:false,error_line:None,
            camera,editor:editor::EditorCache::default(),query:String::new(),reset_practice:false,smoke};
        if game.smoke.is_some(){game.prepare_smoke_fixture();}
        game
    }
    // Test-only fixture. Never write it to an actual player's save.
    fn prepare_smoke_fixture(&mut self) {
        self.protect_save=true;self.dirty=false;
        self.save=save::Save::fresh(self.content.starter.clone());
        let scene=std::env::var("FARM_UI_SCENE").unwrap_or_default();
        if scene=="orbit" {self.camera.yaw=1.12;self.camera.elevation=34.;}
        if scene=="lesson" {
            self.save.academy.insert("hello-farm".into());
            self.switch(Mode::Academy);
        } else {
            economy::reset_field(&mut self.save.state,3);
            self.save.state.unlocks.insert(Unlock::Expand,3);
            let crops=[farm::PlantKind::Grass,farm::PlantKind::Carrot,farm::PlantKind::Tree,farm::PlantKind::Pumpkin,
                farm::PlantKind::Sunflower,farm::PlantKind::Cactus,farm::PlantKind::Bush];
            for (i,tile) in self.save.state.tiles.iter_mut().enumerate(){
                let group=(i/8)%crops.len();
                if (i+group)%5==0 {tile.plant=None;continue}
                tile.ground=if group==0||group==2||group==6{farm::Ground::Grassland}else{farm::Ground::Soil};
                let mut plant=farm::PlantState::simple(crops[group],5.0,(i%2) as u32);
                plant.growth=1.0+(i%5) as f64;tile.plant=Some(plant);
            }
            self.save.state.resources.insert(farm::Item::Hay,128);
            self.save.state.resources.insert(farm::Item::Wood,24);
        }
    }
    fn capture_smoke(&mut self,ctx:&egui::Context) {
        let Some(capture)=&mut self.smoke else{return};
        let screenshot=ctx.input(|i|i.events.iter().find_map(|e|if let egui::Event::Screenshot{image,..}=e{Some(image.clone())}else{None}));
        if let Some(image)=screenshot {
            if !self.save.flat_view {
                assert!(self.art.scene.error().is_none(),"3D render failed: {:?}",self.art.scene.error());
                let greens=image.pixels.iter().enumerate().filter(|(i,p)|{
                    i%image.size[0]<image.size[0]/2 && p.g()>88 && p.g() as i32>p.b() as i32+30
                }).count();
                assert!(greens>4000,"3D frame is missing terrain: {greens} green pixels");
            }
            let mut rgb=Vec::with_capacity(image.pixels.len()*3);
            for color in &image.pixels {rgb.extend_from_slice(&[color.r(),color.g(),color.b()]);}
            if let Err(e)=image::save_buffer(&capture.path,&rgb,image.size[0] as u32,image.size[1] as u32,image::ColorType::Rgb8){
                eprintln!("UI screenshot failed: {e}");
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else {
            if !capture.requested&&capture.start.elapsed()>Duration::from_millis(650){
                capture.requested=true;ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            }
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
    fn busy(&self)->bool {self.worker.is_some()||self.replay.is_some()}
    fn mark_dirty(&mut self){self.dirty=true;self.last_edit=Instant::now()}
    fn persist(&mut self) {
        if self.protect_save||!self.dirty {return}
        match save::write(&self.path,&self.save){Ok(())=>self.dirty=false,Err(e)=>self.status=format!("Save failed: {e}")}
    }
    fn store_practice(&mut self) {
        let Some(i)=self.selected else{return};
        let id=self.content.exercises[i].id.clone();
        let old=self.save.exercise_drafts.get(&id).map(String::len).unwrap_or(0);
        let size=self.save.exercise_drafts.values().map(String::len).sum::<usize>()-old+self.practice_code.len();
        if self.practice_code.len()>200_000||size>2_000_000 {
            self.status="Practice draft too large to autosave; copy it before leaving.".into();return
        }
        if self.practice_code==self.content.exercises[i].starter {self.save.exercise_drafts.remove(&id);}
        else {self.save.exercise_drafts.insert(id,self.practice_code.clone());}
        self.mark_dirty();
    }
    fn open(&mut self,drawer:Drawer) {
        self.drawer=if self.drawer==Some(drawer){None}else{Some(drawer)};
        self.query.clear();self.confirm_reset=false;
    }
    fn complete(&self,i:usize)->bool {
        let e=&self.content.exercises[i];
        if e.chapter.is_some(){self.save.academy.contains(&e.id)}else{self.save.trials.contains_key(&e.id)}
    }
    fn belongs(&self,i:usize,mode:Mode)->bool {
        let e=&self.content.exercises[i];
        match mode{Mode::Farm=>false,Mode::Academy=>e.chapter.is_some(),Mode::Trials=>e.league.is_some()}
    }
    fn switch(&mut self,mode:Mode) {
        if self.busy()||self.mode==mode{return}
        self.mode=mode;self.drawer=None;self.selected=None;self.training_start=None;
        self.practice_result=None;self.practice_landing=None;self.checks.clear();self.console.clear();self.error_line=None;
        self.output_open=false;self.hint_count=0;self.camera.reset();self.camera.grid=false;self.status="Ready".into();
        if mode!=Mode::Farm {
            let i=(0..self.content.exercises.len()).find(|&i|self.belongs(i,mode)&&self.unlocked(i)&&!self.complete(i))
                .or_else(||(0..self.content.exercises.len()).rev().find(|&i|self.belongs(i,mode)&&self.unlocked(i)));
            if let Some(i)=i{self.select(i);}
        }
    }
    fn unlocked(&self,i:usize)->bool {
        let e=&self.content.exercises[i];
        let prior=self.content.exercises[..i].iter().rev().find(|p|p.chapter.is_some()==e.chapter.is_some());
        prior.is_none_or(|p|if e.chapter.is_some(){self.save.academy.contains(&p.id)}else{self.save.trials.contains_key(&p.id)})
    }
    fn select(&mut self,i:usize){
        if self.busy()||!self.unlocked(i){return}
        let e=&self.content.exercises[i];
        self.practice_code=self.save.exercise_drafts.get(&e.id).cloned().unwrap_or_else(||e.starter.clone());
        self.training_start=Some(e.state());self.selected=Some(i);
        self.practice_result=None;self.practice_landing=None;self.checks.clear();self.console.clear();self.error_line=None;
        self.hint_count=0;self.show_objective=true;self.output_open=false;self.reset_practice=false;
        self.status="Training plot ready".into();self.camera.reset();self.camera.grid=true;
    }
    fn launch(&mut self,ctx:&egui::Context,paused:bool) {
        if self.busy(){return}
        let exercise=if self.mode==Mode::Farm{None}else{self.selected};
        if self.mode!=Mode::Farm&&exercise.is_none(){return}
        let (source,start)=match exercise {
            Some(i)=>(self.practice_code.clone(),self.content.exercises[i].state()),
            None=>(self.save.code.clone(),self.save.state.clone()),
        };
        if source.len()>200_000 {self.status="Rust source must be at most 200 KB.".into();return}
        let runner=self.runner.clone();let ctx=ctx.clone();let code=source.clone();let state=start.clone();
        let (tx,rx)=mpsc::channel();
        std::thread::spawn(move||{
            let result=match tokio::runtime::Builder::new_current_thread().enable_all().build(){
                Ok(rt)=>rt.block_on(runner.run(code,state)),Err(e)=>serde_json::json!({"ok":false,"message":e.to_string()})
            };
            let _=tx.send(result);ctx.request_repaint();
        });
        self.worker=Some(Worker{rx,start,source,exercise,paused});
        self.status="Compiling Rust…".into();self.console.clear();self.checks.clear();self.error_line=None;
        self.practice_result=None;self.practice_landing=None;self.drawer=None;self.output_open=false;
    }
    fn poll(&mut self) {
        let Some(worker)=self.worker.as_ref()else{return};
        let mut value=match worker.rx.try_recv(){
            Ok(v)=>v,Err(mpsc::TryRecvError::Empty)=>return,
            Err(_)=>serde_json::json!({"ok":false,"message":"Runner stopped unexpectedly."})
        };
        let worker=self.worker.take().unwrap();
        let text=|key:&str|value[key].as_str().unwrap_or("").to_string();
        let stdout=text("stdout");let stderr=text("stderr");
        let compile_ms=value["compile_ms"].as_u64().unwrap_or(0);
        if value["ok"]!=true {
            self.status=text("message");
            self.error_line=value["diagnostics"].as_array().and_then(|ds|ds.iter().find(|d|d["level"]=="error"&&d["line"].is_number()))
                .and_then(|d|d["line"].as_u64()).and_then(|n|u32::try_from(n).ok());
            self.console=format!("{}\n{}\n{}",text("raw"),stderr,stdout);self.output_open=true;
            if worker.exercise.is_some(){self.checks.push(("Compiles and runs without errors".into(),false));}
            return
        }
        let raw=value.get_mut("result").map(std::mem::take).unwrap_or(Value::Null);
        let Ok(output)=serde_json::from_value::<RunOutput>(raw)else{self.status="Invalid runtime output".into();return};
        self.console=format!("{}\n{}",stdout,stderr);self.output_open=!self.console.trim().is_empty();
        self.status=format!("{} actions · {:.1}s simulation · compiled in {} ms",output.meta.actions,output.meta.time_end-output.meta.time_start,compile_ms);
        if let Some(i)=worker.exercise {
            let e=&self.content.exercises[i];
            let flags=content::check(&e.id,&worker.source,&stdout,&output);
            self.checks=std::iter::once(("Compiles and runs without errors".into(),true)).chain(e.goals.iter().enumerate().map(|(j,g)|(g.clone(),flags.get(j).copied().unwrap_or(false)))).collect();
            if flags.len()==e.goals.len()&&flags.iter().all(|v|*v) {
                if e.chapter.is_some(){self.save.academy.insert(e.id.clone());}
                else {
                    let medal=if output.meta.actions<=e.gold.unwrap_or(0){3}else if output.meta.actions<=e.silver.unwrap_or(0){2}else{1};
                    let old=self.save.trials.entry(e.id.clone()).or_default();*old=(*old).max(medal);
                }
                self.mark_dirty();self.persist();
            }
        }
        self.replay_exercise=worker.exercise;
        let mut replay=Replay::new(output,worker.start);
        if worker.paused{replay.step();}
        self.replay=Some(replay);
    }
    fn finish(&mut self) {
        if let Some(replay)=self.replay.take(){
            if self.replay_exercise.take().is_some(){
                self.practice_landing=replay.output.events.iter().rev()
                    .find(|e|e.drone==0 && e.kind=="move")
                    .map(|e|DronePose::idle(0,e.x as f32,e.y as f32));
                self.practice_result=Some(replay.output.state);
            }
            else {self.save.state=replay.output.state;self.mark_dirty();self.persist();}
        }
    }
    fn shown_state(&self)->&GameState {
        if let Some(r)=&self.replay {&r.state}
        else if let Some(w)=&self.worker {&w.start}
        else if let Some(s)=&self.practice_result {s}
        else if let Some(s)=&self.training_start {s}
        else {&self.save.state}
    }
    fn reset(&mut self,rewrite:bool) {
        if self.busy(){return}
        self.save.state=economy::new_game(if rewrite{self.save.state.legacy.saturating_add(1)}else{0});
        if !rewrite {self.save.code=self.content.starter.clone()}
        self.protect_save=false;self.confirm_reset=false;self.mark_dirty();self.persist();
        self.status="New farm created.".into();self.camera.reset();
    }
    fn shortcut(&mut self,ctx:&egui::Context) {
        if self.drawer.is_some() {return}
        let run=ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND,egui::Key::Enter)||i.consume_key(egui::Modifiers::NONE,egui::Key::F5));
        let step=ctx.input_mut(|i|i.consume_key(egui::Modifiers::NONE,egui::Key::F6));
        if ctx.input_mut(|i|i.consume_key(egui::Modifiers::NONE,egui::Key::F7)) {
            if let Some(r)=&mut self.replay {if r.can_back(){r.back();}}
        }
        if run {
            if let Some(r)=&mut self.replay {r.toggle_pause();}
            else{self.launch(ctx,false);}
        }
        if step {
            if let Some(r)=&mut self.replay {r.step();}
            else{self.launch(ctx,true);}
        }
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
    fn toolbar(&mut self,ctx:&egui::Context) {
        egui::TopBottomPanel::top("toolbar").show(ctx,|ui|{
            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui|{
                ui.label(RichText::new("THE FARMER WAS REWRITTEN").size(17.0).strong().color(ACCENT));
                ui.separator();
                for (mode,label) in [(Mode::Farm,"Farm"),(Mode::Academy,"Learn"),(Mode::Trials,"Trials")] {
                    if ui.add_enabled(!self.busy(),egui::Button::new(label).selected(self.mode==mode)).clicked(){self.switch(mode)}
                }
                ui.separator();
                if self.mode==Mode::Farm {
                    if ui.add_enabled(!self.busy(),egui::Button::new("Research")).clicked(){self.open(Drawer::Research)}
                } else if ui.add_enabled(!self.busy(),egui::Button::new("Lesson library")).clicked(){self.open(Drawer::Library)}
                if ui.button("Reference").clicked(){self.open(Drawer::Reference)}
                if ui.button("Trophies").clicked(){self.open(Drawer::Trophies)}
                if ui.button("Settings").clicked(){self.open(Drawer::Settings)}
            });
            ui.add_space(3.0);
        });
    }
    fn lesson_card(&mut self,ui:&mut egui::Ui) {
        let Some(i)=self.selected else{return};
        let label=if self.mode==Mode::Academy{"Lesson"}else{"Trial"};
        let done=self.complete(i);
        let e=&self.content.exercises[i];
        let title=e.title.clone();let objective=e.objective.clone();let concept=e.concept.clone();
        let summary=e.summary.clone();let minutes=e.minutes;
        let hints=e.hints.clone();let goals=e.goals.clone();
        let medal=self.save.trials.get(&e.id).map(|m|match m{3=>"Gold",2=>"Silver",_=>"Bronze"});
        let xp=e.xp;let targets=e.gold.zip(e.silver);
        let explanation=learning::explain(&e.id);
        ui.group(|ui|{
            ui.horizontal_wrapped(|ui|{
                ui.label(RichText::new(format!("{label}: {title}")).size(17.0).strong());
                if done{ui.colored_label(ACCENT,medal.unwrap_or("Completed"));}
                if let Some(xp)=xp{ui.small(format!("{xp} XP"));}
                if let Some(m)=minutes{ui.small(format!("{m} min"));}
                if ui.small_button(if self.show_objective{"Hide details"}else{"Show details"}).clicked(){self.show_objective=!self.show_objective;}
            });
            if self.show_objective {
                ui.label(RichText::new(summary).color(MUTED));
                egui::ScrollArea::vertical().id_salt("lesson_objective").max_height(155.0).show(ui,|ui|{
                    ui.label(RichText::new(concept).monospace().color(ACCENT));
                    ui.label(objective);
                    if let Some(explanation)=explanation {
                        ui.collapsing("Understand the concept",|ui|{ui.label(explanation);});
                    }
                    if let Some((gold,silver))=targets{ui.small(format!("Gold: at most {gold} actions · Silver: at most {silver} actions"));}
                    ui.add_space(2.0);
                    let compile=self.checks.first().map(|(_,pass)|*pass);
                    goal_line(ui,"Compiles and runs without errors",compile);
                    for (j,goal) in goals.iter().enumerate(){goal_line(ui,goal,self.checks.get(j+1).map(|(_,pass)|*pass));}
                    for (j,hint) in hints.iter().take(self.hint_count).enumerate(){ui.label(RichText::new(format!("Hint {}: {hint}",j+1)).color(GOLD));}
                });
            }
            ui.horizontal_wrapped(|ui|{
                if ui.add_enabled(self.hint_count<hints.len(),egui::Button::new("Get a hint")).clicked(){self.hint_count+=1;self.show_objective=true;}
                if self.hint_count>0&&ui.small_button("Hide hints").clicked(){self.hint_count=0;}
                if ui.add_enabled(!self.busy(),egui::Button::new("Solution")).clicked(){self.open(Drawer::Solution);}
                if done {
                    let next=i+1;
                    if next<self.content.exercises.len()&&self.belongs(next,self.mode)&&self.unlocked(next) {
                        if ui.add_enabled(!self.busy(),egui::Button::new(RichText::new("Next exercise →").color(ACCENT))).clicked(){self.select(next);}
                    }
                }
            });
        });
    }
    fn editor_panel(&mut self,ui:&mut egui::Ui,ctx:&egui::Context) {
        ui.horizontal(|ui|{
            ui.label(RichText::new("main.rs").monospace().size(17.0).strong());
            ui.label(RichText::new("Rust").small().color(MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                if self.mode==Mode::Farm {
                    if ui.add_enabled(!self.busy(),egui::Button::new("Templates")).clicked(){self.open(Drawer::Templates);}
                }else{
                    if ui.add_enabled(!self.busy(),egui::Button::new("Reset starter")).clicked(){self.reset_practice=!self.reset_practice;}
                }
            });
        });
        if self.reset_practice {
            ui.horizontal(|ui|{
                ui.small("Discard this exercise's edits?");
                if ui.button("Reset").clicked(){
                    if let Some(i)=self.selected {self.practice_code=self.content.exercises[i].starter.clone();self.store_practice();self.select(i);}
                    self.reset_practice=false;self.error_line=None;self.checks.clear();
                }
                if ui.button("Cancel").clicked(){self.reset_practice=false;}
            });
        }
        let busy=self.busy();
        ui.horizontal_wrapped(|ui|{
            if ui.add_enabled(!busy,egui::Button::new(RichText::new("▶ Run").color(Color32::from_rgb(12,34,23)).strong()).fill(ACCENT)).on_hover_text("F5 or Ctrl/Command + Enter").clicked(){self.launch(ctx,false)}
            if let Some(r)=&mut self.replay {
                if ui.add_enabled(r.can_back(),egui::Button::new("Back")).on_hover_text("F7: previous farm call").clicked(){r.back();}
                if ui.button(if r.paused{"Resume"}else{"Pause"}).clicked(){r.toggle_pause();}
            }
            if ui.add_enabled(self.worker.is_none(),egui::Button::new("Step")).on_hover_text("F6: advance a timed Rust API call").clicked(){
                if let Some(r)=&mut self.replay{r.step()}else{self.launch(ctx,true)}
            }
            if ui.add_enabled(self.replay.is_some(),egui::Button::new("Finish")).on_hover_text("Skip only the animation and apply the compiled result").clicked(){self.finish()}
            egui::ComboBox::from_id_salt("speed").selected_text(format!("{}×",self.speed)).width(54.0).show_ui(ui,|ui|{
                for s in [0.5,1.0,2.0,4.0,8.0,16.0,32.0]{ui.selectable_value(&mut self.speed,s,format!("{s}×"));}
            });
        });
        let active=self.replay.as_ref().and_then(Replay::active_line);
        if let Some(r)=&self.replay{
            ui.add(egui::ProgressBar::new(r.progress()).text(format!("{:.1}/{:.1}s",r.elapsed(),r.duration())));
            if let Some(s)=r.inspected(){
                ui.label(RichText::new(format!("L{}  {}()  ·  #{}  ({}, {}) → ({}, {})",s.line,s.api,s.drone,s.from_x,s.from_y,s.to_x,s.to_y)).color(ACCENT).monospace());
            }else if let Some((line,api))=&active{ui.label(RichText::new(format!("Line {line}  ·  {api}()")).color(ACCENT).monospace());}
            else {ui.small(if r.paused && r.elapsed()<1e-7{"Start of run"}else if r.paused{"Paused"}else{"Replaying"});}
        }else if self.worker.is_some(){
            ui.horizontal(|ui|{ui.spinner();ui.small("Compiling and running…");});
        }else{ui.small(&self.status);}
        ui.separator();
        let line=active.map(|(line,_)|line).or(self.error_line);
        let reserve=if self.output_open{205.0}else{67.0};
        let height=(ui.available_height()-reserve).max(115.0);
        let source=if self.mode==Mode::Farm{&mut self.save.code}else{&mut self.practice_code};
        let before=(!busy).then(||source.clone());
        if self.editor.show(ui,source,line,!busy,height){
            if source.len()>200_000 {
                *source=before.unwrap_or_default();
                self.status="Edit rejected: Rust source is limited to 200 KB.".into();
            } else {
                self.error_line=None;self.checks.clear();
                if self.mode==Mode::Farm{self.mark_dirty();}else {self.store_practice();}
            }
        }
        ui.separator();
        ui.horizontal(|ui|{
            if ui.selectable_label(self.output_open,if self.output_open{"Hide output"}else{"Output"}).clicked(){self.output_open=!self.output_open;}
            if self.error_line.is_some(){ui.colored_label(Color32::LIGHT_RED,"Compiler diagnostic");}
            else if !self.console.trim().is_empty(){ui.small("Program output available");}
        });
        if self.output_open{
            egui::ScrollArea::vertical().id_salt("console").max_height(126.0).show(ui,|ui|{
                if self.console.trim().is_empty(){ui.small("No output yet. println!() writes here.");}
                else{ui.monospace(&self.console);}
            });
        }
    }
    fn map_panel(&mut self,ui:&mut egui::Ui) {
        if self.mode!=Mode::Farm{self.lesson_card(ui);}
        ui.horizontal_wrapped(|ui|{
            let state=self.shown_state();
            ui.label(RichText::new(format!("{} × {} field",state.size,state.size)).strong());
            for item in &self.catalog.items{
                let n=state.amount(item.id);
                if n>0||item.id==farm::Item::Hay{ui.label(RichText::new(format!("{} {}",n,item.name)).color(GOLD));}
            }
        });
        ui.horizontal_wrapped(|ui|{
            if ui.small_button("−").on_hover_text("Zoom out").clicked(){self.camera.zoom_by(0.83);}
            ui.small(format!("{}%",self.camera.zoom_percent()));
            if ui.small_button("+").on_hover_text("Zoom in").clicked(){self.camera.zoom_by(1.2);}
            if ui.small_button("Fit").clicked(){self.camera.reset();}
            ui.checkbox(&mut self.camera.grid,"Grid");
            if !self.save.flat_view && self.art.scene.error().is_none(){
                if ui.small_button("Turn left").on_hover_text("Rotate left").clicked(){self.camera.yaw-=std::f32::consts::FRAC_PI_4;}
                if ui.small_button("Turn right").on_hover_text("Rotate right").clicked(){self.camera.yaw+=std::f32::consts::FRAC_PI_4;}
                ui.small(RichText::new("Right-drag to orbit · scroll to zoom").color(MUTED));
            } else {
                ui.small("Drag to pan · scroll to zoom");
                if let Some(err)=self.art.scene.error(){ui.colored_label(GOLD,"3D unavailable").on_hover_text(err);}
            }
        });
        let poses=self.replay.as_ref().map(Replay::poses).unwrap_or_else(||vec![self.practice_landing.clone().unwrap_or_else(||DronePose::idle(0,0.0,0.0))]);
        let animation=self.replay.as_ref().map(|r|r.clock-r.output.meta.time_start).unwrap_or(0.0);
        // Borrow the camera independently of the authoritative state.
        let state=if let Some(r)=&self.replay{&r.state}else if let Some(w)=&self.worker{&w.start}
            else if let Some(s)=&self.practice_result{s}else if let Some(s)=&self.training_start{s}else{&self.save.state};
        let frame=field::Frame{state,drones:&poses,patch_time:self.replay.as_ref().map(|r|r.patch_time.as_slice()),
            effects:self.replay.as_ref().map(|r|&r.effects),season:self.save.season,
            clock:self.replay.as_ref().map(|r|r.clock).unwrap_or(state.time),animation_time:animation,replaying:self.replay.is_some()};
        self.art.draw(ui,frame,&mut self.camera,self.save.flat_view);
    }
    fn show_drawer(&mut self,ctx:&egui::Context) {
        let Some(drawer)=self.drawer else{return};
        let title=match drawer {
            Drawer::Research=>"Research",Drawer::Library=>"Exercise library",Drawer::Reference=>"Rust farm API",
            Drawer::Trophies=>"Trophies",Drawer::Templates=>"Code templates",Drawer::Settings=>"Settings",Drawer::Solution=>"Worked solution",
        };
        let mut open=true;
        egui::Window::new(title).id(egui::Id::new("workbench_drawer")).open(&mut open)
            .default_width(480.0).max_height(630.0).resizable(true).show(ctx,|ui|{
                match drawer {
                    Drawer::Research=>self.research(ui),
                    Drawer::Library=>self.library(ui),
                    Drawer::Reference=>self.reference(ui),
                    Drawer::Trophies=>self.trophies(ui),
                    Drawer::Templates=>self.templates(ui),
                    Drawer::Settings=>self.settings(ui),
                    Drawer::Solution=>self.solution(ui),
                }
            });
        if !open{self.drawer=None;}
    }
    fn research(&mut self,ui:&mut egui::Ui) {
        ui.small(format!("Field {} × {} · Legacy {}",self.save.state.size,self.save.state.size,self.save.state.legacy));
        let mut buy=None;let can_buy=!self.busy()&&self.mode==Mode::Farm;
        egui::ScrollArea::vertical().max_height(570.0).show(ui,|ui|{
            for tech in &self.catalog.techs {
                let level=self.save.state.level(tech.id);
                ui.group(|ui|{
                    ui.label(RichText::new(format!("{}  {}/{}",tech.name,level,tech.max_level)).strong());
                    ui.label(&tech.tagline);
                    if let Some(next)=tech.levels.get(level as usize){
                        ui.small(next.cost.iter().map(|c|format!("{} {}",c.amount,c.item.display_name())).collect::<Vec<_>>().join(" · "));
                        let allowed=economy::prereqs_met(&self.save.state,tech.id)&&economy::can_afford(&self.save.state,&next.cost);
                        if ui.add_enabled(can_buy&&allowed,egui::Button::new("Research")).clicked(){buy=Some(tech.id);}
                        if !economy::prereqs_met(&self.save.state,tech.id){ui.small(economy::missing_prereqs(&self.save.state,tech.id).join(", "));}
                    }
                });
            }
        });
        if let Some(t)=buy {
            match economy::purchase(&mut self.save.state,t){Ok(_)=>{self.mark_dirty();self.persist()},Err(e)=>self.status=e}
        }
    }
    fn library(&mut self,ui:&mut egui::Ui) {
        let academy=self.mode==Mode::Academy;
        let count=if academy{self.save.academy.len()}else{self.save.trials.len()};
        let total=if academy{35}else{32};
        ui.add(egui::ProgressBar::new(count as f32/total as f32).text(format!("{count}/{total} completed")));
        if academy{ui.small(format!("{} XP",self.content.exercises.iter().filter(|e|self.save.academy.contains(&e.id)).map(|e|e.xp.unwrap_or(0)).sum::<u32>()));}
        ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Search exercises"));
        let query=self.query.to_lowercase();let mut chosen=None;let mut group=0;
        egui::ScrollArea::vertical().max_height(520.0).show(ui,|ui|{
            for (i,e) in self.content.exercises.iter().enumerate().filter(|(_,e)|e.chapter.is_some()==academy){
                if !query.is_empty()&&!format!("{} {}",e.title,e.concept).to_lowercase().contains(&query){continue}
                let k=e.chapter.or(e.league).unwrap_or(0);
                if k!=group {group=k;ui.separator();ui.label(RichText::new(group_name(academy,k)).strong().color(ACCENT));}
                let done=self.complete(i);let unlocked=self.unlocked(i);
                let mark=if done{"✓"}else if unlocked{"•"}else{"Locked"};
                let medal=self.save.trials.get(&e.id).map(|m|match m{3=>" · Gold",2=>" · Silver",_=>" · Bronze"}).unwrap_or("");
                if ui.add_enabled(!self.busy()&&unlocked,egui::Button::new(format!("{mark}  {}{medal}",e.title)).selected(self.selected==Some(i))).on_hover_text(&e.summary).clicked(){chosen=Some(i);}
            }
        });
        if let Some(i)=chosen{self.select(i);self.drawer=None;}
    }
    fn reference(&mut self,ui:&mut egui::Ui) {
        ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Search Rust API"));let query=self.query.to_lowercase();
        egui::ScrollArea::vertical().max_height(565.0).show(ui,|ui|{
            for g in &self.content.api_groups{
                let entries:Vec<_>=g.entries.iter().filter(|e|query.is_empty()||format!("{} {}",e.signature,e.desc).to_lowercase().contains(&query)).collect();
                if entries.is_empty(){continue}
                ui.heading(&g.title);ui.small(&g.blurb);
                for e in entries{ui.monospace(&e.signature);ui.label(&e.desc);if let Some(note)=&e.note{ui.small(note);}ui.separator();}
            }
            if query.is_empty(){
                for t in &self.content.api_types {
                    ui.label(RichText::new(t["name"].as_str().unwrap_or("Type")).strong());
                    if let Some(desc)=t["desc"].as_str(){ui.label(desc);}
                    if let Some(variants)=t["variants"].as_array(){ui.monospace(variants.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" · "));}
                }
                for r in &self.content.field_rules{ui.heading(&r.title);ui.label(&r.body);}
            }
        });
    }
    fn trophies(&self,ui:&mut egui::Ui) {
        egui::ScrollArea::vertical().max_height(575.0).show(ui,|ui|{
            for t in &self.content.achievements {
                let (current,target)=self.trophy(&t.id);
                ui.group(|ui|{
                    ui.label(RichText::new(format!("{} · {}  {}/{}",t.group,t.title,current.min(target),target)).strong().color(if current>=target{GOLD}else{Color32::LIGHT_GRAY}));
                    ui.label(&t.description);ui.add(egui::ProgressBar::new((current as f32/target.max(1) as f32).min(1.0)));
                });
            }
        });
    }
    fn templates(&mut self,ui:&mut egui::Ui) {
        let mut code=None;
        egui::ScrollArea::vertical().max_height(570.0).show(ui,|ui|{
            for t in &self.content.templates{
                ui.group(|ui|{ui.strong(&t.name);ui.label(&t.description);if ui.add_enabled(!self.busy(),egui::Button::new("Load template")).clicked(){code=Some(t.code.clone());}});
            }
        });
        if let Some(code)=code{self.save.code=code;self.error_line=None;self.mark_dirty();self.drawer=None;}
    }
    fn solution(&mut self,ui:&mut egui::Ui) {
        let Some(i)=self.selected else{return};
        let code=self.content.exercises[i].solution.clone();
        ui.label("Read the example and compare it with your own approach.");
        egui::ScrollArea::both().max_height(470.0).show(ui,|ui|{ui.monospace(&code);});
        if ui.add_enabled(!self.busy(),egui::Button::new("Load example into editor")).clicked(){
            self.practice_code=code;self.store_practice();self.error_line=None;self.checks.clear();self.drawer=None;
        }
    }
    fn settings(&mut self,ui:&mut egui::Ui) {
        let old=self.save.season;
        egui::ComboBox::from_label("Season").selected_text(["Spring","Summer","Autumn","Winter"][old%4]).show_ui(ui,|ui|{
            for (i,season) in ["Spring","Summer","Autumn","Winter"].iter().enumerate(){ui.selectable_value(&mut self.save.season,i,*season);}
        });
        if old!=self.save.season{self.mark_dirty()}
        ui.checkbox(&mut self.camera.grid,"Tile grid");
        if ui.checkbox(&mut self.save.flat_view,"Use the classic 2.5D field").changed(){
            self.camera.reset();self.mark_dirty();
        }
        if !self.save.flat_view{
            ui.add(egui::Slider::new(&mut self.camera.elevation,25.0..=85.0).text("Camera elevation"));
        }
        ui.separator();ui.label(RichText::new("Save file").strong());ui.small(self.path.display().to_string());
        ui.add(egui::TextEdit::singleline(&mut self.import_path).hint_text("/path/to/save.json"));
        if ui.add_enabled(!self.busy(),egui::Button::new("Import JSON save")).clicked(){
            match save::load(&PathBuf::from(&self.import_path)){
                Ok(s)=>{self.save=s;self.protect_save=false;self.mode=Mode::Farm;self.selected=None;self.training_start=None;self.practice_result=None;self.practice_landing=None;
                    self.console.clear();self.checks.clear();self.error_line=None;self.mark_dirty();self.persist();self.status="Save imported.".into();self.drawer=None;}
                Err(e)=>self.status=format!("Import failed: {e}")
            }
        }
        if self.mode==Mode::Farm {
            ui.separator();
            if ui.add_enabled(!self.busy(),egui::Button::new("New game")).clicked(){self.confirm_reset=true;}
            if self.confirm_reset {
                ui.label("Reset the main farm and its code? Academy and Trials progress stays.");
                if ui.add_enabled(!self.busy(),egui::Button::new("Confirm reset")).clicked(){self.reset(false);}
                if ui.button("Cancel").clicked(){self.confirm_reset=false;}
            }
            if self.save.state.level(Unlock::Leaderboard)>0&&ui.add_enabled(!self.busy(),egui::Button::new("Rewrite +")).clicked(){self.reset(true);}
        }
    }
}
fn goal_line(ui:&mut egui::Ui,label:&str,passed:Option<bool>) {
    let (mark,color)=match passed{Some(true)=>("✓",ACCENT),Some(false)=>("×",Color32::LIGHT_RED),None=>("○",MUTED)};
    ui.horizontal_wrapped(|ui|{ui.colored_label(color,mark);ui.label(label);});
}
fn group_name(academy:bool,n:u32)->&'static str {
    if academy {match n{1=>"Getting Started",2=>"Loops",3=>"Branching & Sensing",4=>"Types & Functions",5=>"Collections & Iterators",_=>"Advanced & Automation"}}
    else {match n{1=>"Sprout Circuit",2=>"Market League",3=>"Engineer League",_=>"Mastery League"}}
}
impl eframe::App for Game {
    fn update(&mut self,ctx:&egui::Context,_frame:&mut eframe::Frame){
        self.poll();self.shortcut(ctx);
        if self.replay.as_mut().is_some_and(|r|r.tick(self.speed)){self.finish()}
        if self.replay.as_ref().is_some_and(|r|!r.paused){ctx.request_repaint_after(Duration::from_millis(16));}
        if self.worker.is_some(){ctx.request_repaint_after(Duration::from_millis(100));}
        if self.dirty {
            if self.last_edit.elapsed()>=Duration::from_millis(600){self.persist()}
            else{ctx.request_repaint_after(Duration::from_millis(600));}
        }
        self.toolbar(ctx);
        let w=ctx.screen_rect().width();
        egui::SidePanel::right("code_workspace").default_width(w*0.43).min_width(330.0).max_width((w*0.62).max(330.0))
            .resizable(true).show(ctx,|ui|self.editor_panel(ui,ctx));
        egui::CentralPanel::default().show(ctx,|ui|self.map_panel(ui));
        self.show_drawer(ctx);
        self.capture_smoke(ctx);
    }
    fn on_exit(&mut self,gl:Option<&eframe::glow::Context>){
        if let Some(gl)=gl{self.art.scene.destroy(gl);}
        if self.replay.is_some(){self.finish()}self.persist();
    }
}
fn main()->eframe::Result<()> {
    let options=eframe::NativeOptions{depth_buffer:24,viewport:egui::ViewportBuilder::default().with_inner_size([1440.0,850.0]).with_min_inner_size([960.0,600.0]),..Default::default()};
    eframe::run_native("The Farmer Was Rewritten — Native Rust",options,Box::new(|cc|Ok(Box::new(Game::new(&cc.egui_ctx)))))
}

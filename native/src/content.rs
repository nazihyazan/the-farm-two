use farm::{economy, GameState, Ground, Item, PlantKind, PlantState, RunOutput, Tile, Unlock};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub struct Content {
    pub exercises: Vec<Exercise>,
    pub api_groups: Vec<ApiGroup>,
    pub api_types: Vec<serde_json::Value>,
    pub field_rules: Vec<Rule>,
    pub templates: Vec<Template>,
    pub starter: String,
    pub achievements: Vec<Achievement>,
}
impl Content {
    pub fn load() -> Self {
        serde_json::from_str(include_str!("../content/game.json")).expect("bundled game content is valid")
    }
}

#[derive(Deserialize)]
pub struct ApiGroup { pub title: String, pub blurb: String, pub entries: Vec<ApiEntry> }
#[derive(Deserialize)]
pub struct ApiEntry { pub signature: String, pub desc: String, pub note: Option<String> }
#[derive(Deserialize)]
pub struct Rule { pub title: String, pub body: String }
#[derive(Deserialize)]
pub struct Template { pub name: String, pub description: String, pub code: String }
#[derive(Deserialize)]
pub struct Achievement { pub id: String, pub title: String, pub description: String, pub group: String }
#[derive(Deserialize)]
pub struct Exercise {
    pub id: String, pub title: String, pub concept: String, pub objective: String,
    pub summary: String, pub minutes: Option<u32>,
    pub starter: String, pub solution: String, pub hints: Vec<String>, pub goals: Vec<String>,
    pub chapter: Option<u32>, pub league: Option<u32>, pub xp: Option<u32>,
    pub gold: Option<u64>, pub silver: Option<u64>, spec: TrainingSpec,
}
#[derive(Deserialize)]
struct TrainingSpec {
    size: u32, ground: Option<Ground>, water: Option<f32>, bare: Option<f32>,
    #[serde(default)] resources: BTreeMap<Item,u64>,
    #[serde(default)] unlocks: BTreeMap<Unlock,u32>,
    #[serde(default)] tiles: Vec<(usize, TrainingTile)>,
}
#[derive(Deserialize)]
struct TrainingTile {
    ground: Option<Ground>, water: Option<f32>, bare: Option<f32>,
    plant: Option<PlantKind>, mature: Option<bool>, growth: Option<f64>,
    variant: Option<u32>, last_crop: Option<PlantKind>,
}
impl Exercise {
    pub fn state(&self) -> GameState {
        let spec = &self.spec;
        let mut state = economy::new_game(0);
        state.size = spec.size;
        state.resources = spec.resources.clone();
        state.unlocks = spec.unlocks.clone();
        state.tiles = (0..(spec.size*spec.size) as usize).map(|i| {
            let extra = spec.tiles.iter().find(|(idx,_)| *idx == i).map(|(_,s)|s);
            let water = extra.and_then(|s|s.water).or(spec.water).unwrap_or(0.3);
            let ground = extra.and_then(|s|s.ground).or(spec.ground).unwrap_or(Ground::Grassland);
            let plant = extra.and_then(|s| {
                let kind = s.plant?;
                let needed = match kind {
                    PlantKind::Grass => 1.0, PlantKind::Bush => 4.0, PlantKind::Tree => 7.0,
                    PlantKind::Carrot => 6.0, PlantKind::Pumpkin | PlantKind::Sunflower => 5.0,
                    PlantKind::Cactus => 2.0, _ => 0.0,
                };
                let growth = if s.mature.unwrap_or(false) { needed } else { s.growth.unwrap_or(0.0).clamp(0.0,1.0)*needed };
                Some(PlantState {kind, growth, needed, rate: if growth >= needed {0.0} else {economy::water_growth_multiplier(water)},
                    variant:s.variant.unwrap_or(0), doomed:false, fertilized:false})
            });
            Tile { ground, water, plant, bare:extra.and_then(|s|s.bare).or(spec.bare).unwrap_or(0.0),
                last_crop:extra.and_then(|s|s.last_crop) }
        }).collect();
        state
    }
}
pub fn plant_name(kind: PlantKind) -> &'static str {
    match kind {
        PlantKind::Grass=>"grass", PlantKind::Bush=>"bush", PlantKind::Tree=>"tree", PlantKind::Carrot=>"carrot",
        PlantKind::Pumpkin=>"pumpkin", PlantKind::Sunflower=>"sunflower", PlantKind::Cactus=>"cactus",
        PlantKind::Hedge=>"hedge", PlantKind::Treasure=>"treasure", PlantKind::DeadPumpkin=>"dead_pumpkin",
    }
}
fn item_of(state:&GameState,id:&str)->u64 { state.resources.iter().find(|(i,_)|i.id()==id).map(|(_,v)|*v).unwrap_or(0) }
fn hay_of(state:&GameState)->u64 { state.amount(Item::Hay) }
fn harvested_of(state:&GameState,id:&str)->u64 { state.stats.harvested.iter().find(|(i,_)|i.id()==id).map(|(_,v)|*v).unwrap_or(0) }
fn stat_of(state:&GameState,key:&str)->u64 {
    let s=&state.stats;
    match key {"moves"=>s.moves,"tills"=>s.tills,"total_harvests"=>s.total_harvests,"plants_planted"=>s.plants_planted,
        "unlocks_bought"=>s.unlocks_bought,"max_fusion"=>s.max_fusion,"best_chain"=>s.best_chain,
        "mazes_solved"=>s.mazes_solved,"rotated_harvests"=>s.rotated_harvests,_=>0}
}
fn tile_at(state:&GameState,x:u32,y:u32)->Option<&Tile> { state.in_bounds(x as i64,y as i64).then(||state.tiles.get(state.idx(x,y))).flatten() }
fn plant_at(state:&GameState,x:u32,y:u32)->Option<&'static str> { tile_at(state,x,y)?.plant.as_ref().map(|p|plant_name(p.kind)) }
fn all_ground(state:&GameState,ground:&str)->bool { state.tiles.iter().all(|t| match t.ground {Ground::Soil=>ground=="soil",Ground::Grassland=>ground=="grassland"}) }
fn planted_everywhere(state:&GameState,kind:&str)->bool { state.tiles.iter().all(|t|t.plant.as_ref().is_some_and(|p|plant_name(p.kind)==kind)) }
fn none_planted(state:&GameState)->bool { state.tiles.iter().all(|t|t.plant.is_none()) }
fn final_pos(run:&RunOutput)->(u32,u32) { run.events.iter().rev().find(|e|e.drone==0 && e.kind=="move").map(|e|(e.x,e.y)).unwrap_or((0,0)) }
fn same_lines(a:&[&str],b:&[&str])->bool { a==b }
fn matches(src:&str,pattern:&str)->bool { regex::Regex::new(pattern).is_ok_and(|r|r.is_match(src)) }
fn count_matches(src:&str,pattern:&str)->usize { regex::Regex::new(pattern).map(|r|r.find_iter(src).count()).unwrap_or(0) }
fn strip_comments(code:&str)->String {
    // Preserve quoted strings, strip nested Rust block comments.
    let mut chars=code.chars().peekable();
    let mut result=String::new();
    while let Some(c)=chars.next() {
        if c=='/' && chars.peek()==Some(&'/') {
            for c in chars.by_ref() { if c=='\n' { result.push(c); break; } }
        } else if c=='/' && chars.peek()==Some(&'*') {
            chars.next();let mut depth=1;
            while let Some(c)=chars.next() {
                if c=='/' && chars.peek()==Some(&'*') { chars.next();depth+=1; }
                else if c=='*' && chars.peek()==Some(&'/') { chars.next();depth-=1;if depth==0 {break;} }
                else if c=='\n' { result.push(c); }
            }
        } else if c=='"' {
            result.push(c);
            while let Some(c)=chars.next() {
                result.push(c);
                if c=='\\' { if let Some(next)=chars.next(){result.push(next);} }
                else if c=='"' {break;}
            }
        } else {result.push(c)}
    }
    result
}

#[path = "grade_rules.rs"]
mod grade_rules;
pub use grade_rules::check;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_exercises_have_valid_plots_and_grade_rules() {
        let data=Content::load();
        assert_eq!(data.exercises.iter().filter(|e|e.chapter.is_some()).count(),35);
        assert_eq!(data.exercises.iter().filter(|e|e.league.is_some()).count(),32);
        assert_eq!(data.achievements.len(),24);
        for e in &data.exercises {
            let state=e.state();
            assert!(state.is_valid(),"{}",e.id);
            let run=RunOutput{state,events:vec![],trace:vec![],meta:farm::RunMeta{actions:0,api_calls:0,time_start:0.0,time_end:0.0,shift_seconds:60.0,budget_hit:false,unlock_count:0}};
            assert_eq!(check(&e.id,"","",&run).len(),e.goals.len(),"{}",e.id);
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
mod integration {
    use super::*;
    use farm_server::{LocalRunner, ServerOptions};

    #[test]
    #[ignore = "requires a built libfarm.rlib and Linux sandbox"]
    fn first_move_compiles_and_grades() {
        let data = Content::load();
        let lesson = data.exercises.iter().find(|e| e.id == "first-move").unwrap();
        let runner = LocalRunner::new(ServerOptions::from_env(None));
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        for (source, correct, position) in [
            (&lesson.starter, false, (0, 1)),
            (&lesson.solution, true, (1, 0)),
        ] {
            let mut value = rt.block_on(runner.run(source.to_owned(), lesson.state()));
            assert_eq!(value["ok"], true, "{value}");
            let result: RunOutput = serde_json::from_value(value["result"].take()).unwrap();
            let checks = check(&lesson.id, source, value["stdout"].as_str().unwrap(), &result);
            assert_eq!(checks.iter().all(|ok| *ok), correct);
            let step = result.trace.iter().find(|s| s.api == "move_dir").unwrap();
            assert_eq!((step.to_x, step.to_y), position);
            assert_eq!(step.line, 4);
        }
    }
}

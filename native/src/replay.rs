//! Presentation clock. The compiled simulation is authoritative; interpolation
//! never writes a new game state or changes the result of a player's program.
use farm::{types::TraceStep, GameState, RunOutput};
use std::{collections::{BTreeMap, VecDeque}, time::Instant};

#[derive(Clone, Debug)]
pub struct DronePose {
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub dx: f32,
    pub dy: f32,
    pub lift: f32,
    pub opacity: f32,
    pub action: String,
    pub progress: f32,
    pub line: u32,
}
impl DronePose {
    pub fn idle(id: u32, x: f32, y: f32) -> Self {
        Self { id, x, y, dx: 0.0, dy: -1.0, lift: 0.0, opacity: 1.0,
            action: String::new(), progress: 0.0, line: 0 }
    }
}

#[derive(Clone)]
pub struct Effect {
    pub x: u32,
    pub y: u32,
    pub t: f64,
    pub kind: String,
    pub text: String,
}
#[derive(Default)]
struct Track {
    spawn: Option<(f64,u32,u32)>,
    leave: Option<f64>,
    steps: Vec<usize>,
}
pub struct Replay {
    pub output: RunOutput,
    pub state: GameState,
    pub clock: f64,
    pub paused: bool,
    pub patch_time: Vec<f64>,
    pub effects: VecDeque<Effect>,
    index: usize,
    trace: BTreeMap<u32, Track>,
    fallback: BTreeMap<u32,(u32,u32)>,
    initial: GameState,
    inspecting: bool,
    boundaries: Vec<(f64,usize)>,
    end: f64,
    last: Instant,
}
impl Replay {
    pub fn new(output: RunOutput, state: GameState) -> Self {
        let clock=output.meta.time_start;
        let mut end=output.meta.time_end.max(clock);
        let mut trace=BTreeMap::<u32,Track>::new();
        trace.entry(0).or_default().spawn=Some((clock,0,0));
        let mut boundaries=Vec::new();
        for (i,s) in output.trace.iter().enumerate() {
            if !s.t0.is_finite() || !s.t1.is_finite() || s.t1<s.t0
                || s.t0<clock-0.001 || s.t1>clock+farm::types::SHIFT_SECONDS+0.001
                || s.from_x>=32 || s.from_y>=32 || s.to_x>=32 || s.to_y>=32 {continue}
            end=end.max(s.t1);
            if let Some(id)=s.spawned {trace.entry(id).or_default().spawn=Some((s.t1,s.to_x,s.to_y));}
            let tr=trace.entry(s.drone).or_default();
            if s.kind=="leave" {tr.leave=Some(s.t1)}
            else {
                tr.steps.push(i);
                if s.line>0 {boundaries.push((s.t1,i));}
            }
        }
        for e in &output.events {
            end=end.max(e.t);
            if let Some(d)=&e.new_drone {
                trace.entry(d.id).or_default().spawn.get_or_insert((e.t,d.x,d.y));
            }
            if e.kind=="leave" {trace.entry(e.drone).or_default().leave.get_or_insert(e.t);}
        }
        for tr in trace.values_mut() {
            tr.steps.sort_by(|&a,&b|output.trace[a].t0.total_cmp(&output.trace[b].t0)
                .then(output.trace[a].t1.total_cmp(&output.trace[b].t1)));
        }
        boundaries.sort_by(|a,b|a.0.total_cmp(&b.0).then(output.trace[a.1].drone.cmp(&output.trace[b.1].drone)));
        boundaries.dedup_by(|a,b|(a.0-b.0).abs()<1e-7);
        let patch_time=vec![clock;state.tiles.len()];
        let mut replay=Self {output,initial:state.clone(),inspecting:false,state,clock,paused:false,patch_time,effects:VecDeque::new(),
            index:0,trace,fallback:BTreeMap::from([(0,(0,0))]),boundaries,end,last:Instant::now()};
        replay.apply_until();
        replay
    }

    pub fn progress(&self)->f32 {
        ((self.clock-self.output.meta.time_start)/(self.end-self.output.meta.time_start).max(0.001)).clamp(0.0,1.0) as f32
    }
    pub fn duration(&self)->f64 {self.end-self.output.meta.time_start}
    pub fn elapsed(&self)->f64 {self.clock-self.output.meta.time_start}
    pub fn tick(&mut self,speed:f64)->bool {
        let now=Instant::now();
        let dt=now.duration_since(self.last).as_secs_f64().min(0.12);
        self.last=now;
        if self.paused {return false}
        self.clock=(self.clock+dt*speed).min(self.end);
        self.apply_until();
        self.clock>=self.end && self.index>=self.output.events.len()
    }
    pub fn toggle_pause(&mut self) {self.inspecting=false;self.paused=!self.paused;self.last=Instant::now();}
    /// Step to a real timed API boundary (including sensor calls), not merely
    /// to the next visible event. Free API calls do not produce trace entries.
    pub fn step(&mut self) {
        self.paused=true;self.inspecting=true;
        self.last=Instant::now();
        let idx=self.boundaries.partition_point(|t|t.0<=self.clock+1e-7);
        let event=self.output.events.get(self.index).map(|e|e.t);
        self.clock=self.boundaries.get(idx).map(|t|t.0).or(event).unwrap_or(self.end)
            .max(self.clock).min(self.end);
        self.apply_until();
    }
    pub fn can_back(&self)->bool {self.elapsed()>1e-7}
    /// Rebuild from the one initial state and immutable event log. No user
    /// process is restarted, and replaying a harvest cannot award it twice.
    pub fn back(&mut self) {
        let before=self.boundaries.partition_point(|t|t.0<self.clock-1e-7);
        self.clock=if before>0 {self.boundaries[before-1].0}else{self.output.meta.time_start};
        self.paused=true;self.inspecting=true;self.last=Instant::now();
        self.state.clone_from(&self.initial);
        self.patch_time=vec![self.output.meta.time_start;self.state.tiles.len()];
        self.index=0;self.effects.clear();self.fallback.clear();self.fallback.insert(0,(0,0));
        self.apply_until();
    }
    pub fn inspected(&self)->Option<&TraceStep> {
        if !self.inspecting{return None}
        let i=self.boundaries.partition_point(|t|t.0<self.clock-1e-7);
        let &(end,step)=self.boundaries.get(i)?;
        ((end-self.clock).abs()<1e-7).then(||&self.output.trace[step])
    }
    fn apply_until(&mut self) {
        while let Some(e)=self.output.events.get(self.index) {
            if e.t>self.clock+1e-7 {break}
            if let Some(snapshot)=&e.snapshot {
                self.state=snapshot.clone();
                self.patch_time=vec![e.t;self.state.tiles.len()];
            } else {
                for (&item,&delta) in &e.res {
                    let amount=self.state.resources.entry(item).or_default();
                    if delta>=0 {*amount=amount.saturating_add(delta as u64)}
                    else {*amount=amount.saturating_sub(delta.unsigned_abs())}
                }
                for patch in &e.patches {
                    if let Some(tile)=self.state.tiles.get_mut(patch.i) {
                        *tile=patch.tile.clone();self.patch_time[patch.i]=e.t;
                    }
                }
                if let Some(u)=&e.unlock {self.state.unlocks.insert(u.tech,u.level);}
            }
            if e.kind=="leave" {self.fallback.remove(&e.drone);}
            else if e.kind=="move" {self.fallback.insert(e.drone,(e.x,e.y));}
            if let Some(d)=&e.new_drone {self.fallback.insert(d.id,(d.x,d.y));}
            if !e.res.is_empty() || matches!(e.kind.as_str(),"plant"|"harvest"|"till"|"water"|"unlock"|"maze"|"spawn") {
                let text=if !e.res.is_empty() {
                    e.res.iter().filter(|(_,v)|**v!=0).map(|(i,v)|format!("{:+} {}",v,i.display_name())).collect::<Vec<_>>().join("  ")
                } else {e.text.as_deref().unwrap_or(&e.kind).chars().take(44).collect()};
                self.effects.push_back(Effect{x:e.x,y:e.y,t:e.t,kind:e.kind.clone(),text});
                while self.effects.len()>24 {self.effects.pop_front();}
            }
            self.index+=1;
        }
        self.state.time=self.clock;
        while self.effects.front().is_some_and(|e|self.clock-e.t>2.5) {self.effects.pop_front();}
    }
    pub fn poses(&self)->Vec<DronePose> {
        let mut poses=Vec::new();
        let n=self.state.size.max(1) as f32;
        for (&id,track) in &self.trace {
            let (spawn,x,y)=track.spawn.unwrap_or_else(||track.steps.first().map(|&i|{
                let s=&self.output.trace[i];(s.t0,s.from_x,s.from_y)
            }).unwrap_or((self.output.meta.time_start,0,0)));
            if self.clock+1e-7<spawn || track.leave.is_some_and(|t|self.clock>t+0.22) {continue}
            let idx=track.steps.partition_point(|&i|self.output.trace[i].t0<=self.clock+1e-7);
            let mut pose=DronePose::idle(id,x as f32,y as f32);
            if idx>0 {
                let s=&self.output.trace[track.steps[idx-1]];
                pose=sample_step(id,s,self.clock,n);
                if s.kind!="move" {
                    // Preserve heading from the most recent movement. In the
                    // worst case scan a short tail, not the entire trace/frame.
                    for &i in track.steps[..idx].iter().rev().take(32) {
                        let prior=&self.output.trace[i];
                        if prior.kind=="move" {
                            pose.dx=wrap_delta(prior.from_x,prior.to_x,n);
                            pose.dy=wrap_delta(prior.from_y,prior.to_y,n);
                            break;
                        }
                    }
                }
                if idx==track.steps.len() && self.clock>s.t1+0.001 {
                    // Handles capped/truncated traces using authoritative events.
                    if let Some(&(x,y))=self.fallback.get(&id){pose.x=x as f32;pose.y=y as f32;}
                }
            } else if track.steps.is_empty() {
                if let Some(&(x,y))=self.fallback.get(&id){pose.x=x as f32;pose.y=y as f32;}
            }
            if id!=0 {pose.opacity*=((self.clock-spawn)/0.20).clamp(0.0,1.0) as f32;pose.lift+=(1.0-pose.opacity)*0.50;}
            if let Some(t)=track.leave {if self.clock>=t {pose.opacity*= (1.0-(self.clock-t)/0.22).clamp(0.0,1.0) as f32;pose.lift+=0.45*(1.0-pose.opacity);}}
            poses.push(pose);
        }
        for (&id,&(x,y)) in &self.fallback {
            if !self.trace.contains_key(&id){poses.push(DronePose::idle(id,x as f32,y as f32));}
        }
        poses
    }

    pub fn active_line(&self)->Option<(u32,String)> {
        if self.inspecting {return self.inspected().map(|s|(s.line,s.api.clone()))}
        let poses=self.poses();
        poses.iter().find(|p|p.id==0&&p.line>0)
            .or_else(||poses.iter().find(|p|p.line>0))
            .map(|p|(p.line,p.action.clone()))
    }
}
fn wrap_delta(from:u32,to:u32,n:f32)->f32 {
    let d=to as f32-from as f32;
    if n>2.0 && d.abs()>n*0.5 {d-d.signum()*n} else {d}
}
fn wrapped_axis(from:u32,to:u32,n:f32,u:f32)->(f32,f32) {
    let d=wrap_delta(from,to,n);
    let raw=from as f32+d*u;
    if (d-(to as f32-from as f32)).abs()<0.01 {return (raw,1.0)}
    // Toroidal world: exit one edge and enter the other. Fade at the actual
    // seam instead of flying across the entire farm when a move wraps.
    let p=(raw+0.5).rem_euclid(n)-0.5;
    let seam=(p+0.5).min(n-0.5-p);
    (p,(seam/0.32).clamp(0.0,1.0))
}
fn sample_step(id:u32,s:&TraceStep,clock:f64,n:f32)->DronePose {
    let mut pose=DronePose::idle(id,s.to_x as f32,s.to_y as f32);
    let active=clock<s.t1-1e-7;
    let u=((clock-s.t0)/(s.t1-s.t0).max(1e-7)).clamp(0.0,1.0) as f32;
    if s.kind=="move" {
        pose.dx=wrap_delta(s.from_x,s.to_x,n);
        pose.dy=wrap_delta(s.from_y,s.to_y,n);
        let eased=u*u*(3.0-2.0*u);
        let (x,a)=wrapped_axis(s.from_x,s.to_x,n,eased);
        let (y,b)=wrapped_axis(s.from_y,s.to_y,n,eased);
        pose.x=x;pose.y=y;pose.opacity=a*b;pose.lift=(std::f32::consts::PI*u).sin()*0.55;
    }
    if active {
        pose.action=s.api.clone();pose.progress=u;pose.line=s.line;
        if s.kind!="move" && s.kind!="sense" {pose.lift=-(std::f32::consts::PI*u).sin()*0.26;}
    }
    pose
}

#[cfg(test)]
mod tests {
    use super::*;
    fn step(from:u32,to:u32)->TraceStep {
        TraceStep{t0:0.0,t1:1.0,drone:0,line:4,col:1,api:"move_dir".into(),kind:"move".into(),from_x:from,from_y:0,to_x:to,to_y:0,spawned:None}
    }
    #[test] fn movement_interpolates_and_lands() {
        let s=step(0,1);
        let p=sample_step(0,&s,0.5,4.0);
        assert!((p.x-0.5).abs()<0.001 && p.lift>0.4);
        assert_eq!(sample_step(0,&s,1.0,4.0).x,1.0);
    }
    #[test] fn wrapping_crosses_the_seam_not_the_field() {
        let s=step(3,0);
        let p=sample_step(0,&s,0.25,4.0);
        assert!(p.x>3.0 && p.x<3.5);
        assert!(sample_step(0,&s,0.5,4.0).opacity<0.01);
        assert!(sample_step(0,&s,0.75,4.0).x<0.0);
    }
    #[test] fn one_tile_stays_put() {
        let p=sample_step(0,&step(0,0),0.5,1.0);
        assert_eq!(p.x,0.0);
    }
    #[test] fn step_follows_sensor_boundaries_and_does_not_commit_future_state() {
        let mut state=farm::economy::new_game(0);
        farm::economy::reset_field(&mut state,2);
        let mut sensor=step(0,0);
        sensor.kind="sense".into();sensor.api="can_harvest".into();sensor.t1=0.25;
        let mut movement=step(0,1);movement.line=5;movement.t0=0.25;movement.t1=1.0;
        let mut final_state=state.clone();final_state.time=1.0;
        let output=RunOutput{state:final_state,events:vec![],trace:vec![sensor,movement],
            meta:farm::RunMeta{actions:1,api_calls:2,time_start:0.0,time_end:1.0,shift_seconds:60.0,budget_hit:false,unlock_count:0}};
        let mut r=Replay::new(output,state);
        r.step();assert_eq!(r.clock,0.25);assert!(r.paused);
        assert_eq!(r.active_line(),Some((4,"can_harvest".into())));
        assert_eq!(r.poses()[0].x,0.0);
        r.step();assert_eq!(r.clock,1.0);assert_eq!(r.poses()[0].x,1.0);
        assert_eq!(r.active_line(),Some((5,"move_dir".into())));
        r.back();assert_eq!(r.clock,0.25);assert_eq!(r.poses()[0].x,0.);
        r.back();assert_eq!(r.clock,0.);assert!(!r.can_back());assert_eq!(r.active_line(),None);
        r.step();r.step();assert_eq!(r.poses()[0].x,1.);
    }

}

//! Small original UI cues; no audio samples or sound dependencies to ship.
use sdl2::audio::{AudioQueue,AudioSpecDesired};
use std::{f32::consts::TAU,time::{Duration,Instant}};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Cue {Move,Confirm,Back}

const RATE:i32=24_000;

fn tone(cue:Cue,rate:i32)->Vec<f32> {
    let (milliseconds,f1,f2,level)=match cue {
        Cue::Move=>(27,735.0,630.0,0.075),
        Cue::Confirm=>(58,550.0,855.0,0.098),
        Cue::Back=>(43,630.0,420.0,0.081),
    };
    let count=(rate*milliseconds/1000).max(2) as usize;
    let mut phase=0.0f32;
    (0..count).map(|i|{
        let progress=i as f32/(count-1) as f32;
        let t=i as f32/rate as f32;
        // Short smooth attack/release keeps the cue compact without a speaker pop.
        let envelope=(t/0.0035).min(1.0)*(1.0-progress).powf(1.75);
        phase+=TAU*(f1+(f2-f1)*progress)/rate as f32;
        let sample=level*envelope*(phase.sin()*0.83+(2.0*phase).sin()*0.17);
        if i==count-1 {0.0}else{sample}
    }).collect()
}

pub(super) struct NavigationSound {
    queue:AudioQueue<f32>,
    move_tick:Vec<f32>,
    accept:Vec<f32>,
    back:Vec<f32>,
    last_move: Option<Instant>,
    sleep_at:Option<Instant>,
}
impl NavigationSound {
    pub fn open(sdl:&sdl2::Sdl)->Result<Self,String> {
        let audio=sdl.audio()?;
        let queue=audio.open_queue(None,&AudioSpecDesired{freq:Some(RATE),channels:Some(1),samples:Some(256)})?;
        let spec=queue.spec();
        if spec.channels!=1 || spec.freq<=0 {return Err("Saída de sons incompatível".into());}
        let rate=spec.freq;
        Ok(Self{queue,move_tick:tone(Cue::Move,rate),accept:tone(Cue::Confirm,rate),back:tone(Cue::Back,rate),last_move:None,sleep_at:None})
    }

    pub fn play(&mut self,cue:Cue) {
        if cue==Cue::Move {
            let now=Instant::now();
            if self.last_move.is_some_and(|t|now.duration_since(t).as_millis()<40) || self.queue.size()>0 {return;}
            self.last_move=Some(now);
        } else {
            // A decisive click replaces an older tick instead of queuing a backlog.
            self.queue.clear();
        }
        let frames=match cue {Cue::Move=>&self.move_tick,Cue::Confirm=>&self.accept,Cue::Back=>&self.back};
        if self.queue.queue_audio(frames).is_ok(){
            if self.sleep_at.is_none(){self.queue.resume();}
            self.sleep_at=Some(Instant::now()+Duration::from_millis(190));
        }
    }

    pub fn wait_ms(&self,now:Instant)->Option<u32> {
        self.sleep_at.map(|t|t.saturating_duration_since(now).as_millis().max(1) as u32)
    }

    pub fn pause_if_idle(&mut self,now:Instant) {
        if self.sleep_at.is_some_and(|t|now>=t) {
            if self.queue.size()>0 {
                self.sleep_at=Some(now+Duration::from_millis(60));
            } else {
                self.queue.pause();
                self.sleep_at=None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cues_are_short_distinct_and_quiet() {
        let ticks=[Cue::Move,Cue::Confirm,Cue::Back].map(|c|tone(c,RATE));
        for tick in &ticks {
            assert!(tick.len()>500 && tick.len()<1500);
            assert_eq!(tick[0],0.0);
            assert_eq!(tick.last(),Some(&0.0));
            assert!(tick.iter().any(|x|x.abs()>0.02) && tick.iter().all(|x|x.is_finite()&&x.abs()<0.10));
        }
        assert_ne!(ticks[0],ticks[1]);
        assert_ne!(ticks[1],ticks[2]);
    }
}


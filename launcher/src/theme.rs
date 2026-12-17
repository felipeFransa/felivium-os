//! Process-local themes for menu rendering. The active palette is scoped
//! to the render or session; the preference itself belongs to the Shell.
use crate::Color;
use serde::{Deserialize, Serialize};
use std::cell::Cell;

#[derive(Clone,Copy,Debug,Default,Deserialize,Eq,PartialEq,Serialize)]
#[serde(rename_all="snake_case")]
pub(super) enum Theme {
    Original,
    #[default]
    Grafite,
}
impl Theme {
    pub fn name(self)->&'static str { match self {Self::Original=>"Original",Self::Grafite=>"Grafite"} }
    pub fn id(self)->&'static str { match self {Self::Original=>"original",Self::Grafite=>"grafite"} }
    pub fn other(self)->Self { match self {Self::Original=>Self::Grafite,Self::Grafite=>Self::Original} }
    pub fn from_env()->Self { if std::env::var("FELIVIUM_PALETTE").as_deref()==Ok("original") {Self::Original} else {Self::Grafite} }
}
pub(super) struct Palette {
    pub background:Color, pub panel:Color, pub selected:Color, pub line:Color,
    pub accent:Color, pub primary_fill:Color, pub primary_text:Color,
    pub detail_top:[u8;3],pub detail_bottom:[u8;3],pub detail_mix:f32,
}
const ORIGINAL:Palette=Palette {
    background:Color::RGB(16,21,30), panel:Color::RGB(27,37,50),
    selected:Color::RGB(45,66,89),line:Color::RGB(48,62,78),
    accent:Color::RGB(142,211,255),primary_fill:Color::RGB(142,211,255),
    primary_text:Color::RGB(13,35,54),
    detail_top:[18,24,32],detail_bottom:[14,18,27],detail_mix:0.48,
};
const GRAFITE:Palette=Palette {
    background:Color::RGB(35,41,46), panel:Color::RGB(47,56,64),
    selected:Color::RGB(91,107,120),line:Color::RGB(69,82,93),
    accent:Color::RGB(233,242,184),primary_fill:Color::RGB(91,107,120),
    primary_text:Color::RGB(241,245,249),
    detail_top:[47,56,64],detail_bottom:[35,41,46],detail_mix:0.83,
};
thread_local! {static ACTIVE:Cell<Theme>=const{Cell::new(Theme::Original)};}
pub(super) fn active()->Theme { ACTIVE.get() }
pub(super) fn palette()->&'static Palette {
    match active() {Theme::Original=>&ORIGINAL, Theme::Grafite=>&GRAFITE}
}
pub(super) fn scope<T>(choice:Theme,operation:impl FnOnce()->T)->T {
    struct Reset(Theme);
    impl Drop for Reset {fn drop(&mut self){ACTIVE.set(self.0);}}
    let _reset=Reset(ACTIVE.replace(choice));
    operation()
}


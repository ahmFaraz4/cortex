//! Pane layout of a project: a tree of rows and columns as in VS Code, stored in the same JSON form as the Electron app
//! (`{sideHidden, dock, review, tree:{d,k,s}}`). Pure data and geometry, no drawing.
use egui::{pos2, vec2, Rect};
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Pane { Side, Ed, Pv, Cl, Rv }
use Pane::*;
pub const PANES: [Pane; 5] = [Side, Ed, Pv, Cl, Rv];
impl Pane {
    pub fn key(self) -> &'static str { match self { Side => "side", Ed => "ed", Pv => "pv", Cl => "cl", Rv => "rv" } }
    pub fn from_key(k: &str) -> Option<Pane> { PANES.into_iter().find(|p| p.key() == k) }
    /// Default width of the panes that keep their size when the window changes.
    pub fn px(self) -> Option<f32> { match self { Side => Some(240.0), Cl => Some(360.0), Rv => Some(300.0), _ => None } }
    pub fn title(self) -> &'static str { match self { Side => "Files", Ed => "Editor", Pv => "PDF", Cl => "Claude", Rv => "Review" } }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Size { /// weight: shares the free space
    W(f32), Px(f32) }
#[derive(Clone, Debug, PartialEq)]
pub enum Node { P(Pane), /// one area with several panes as tabs; the editor is never part of one
    Tabs { tabs: Vec<Pane>, on: Pane }, Split { row: bool, k: Vec<Node>, s: Vec<Size> } }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone { Left, Right, Top, Bottom, Tab }
impl Zone {
    pub fn label(self) -> &'static str { match self { Zone::Left => "Place left", Zone::Right => "Place right", Zone::Top => "Place above", Zone::Bottom => "Place below", Zone::Tab => "Open as tab here" } }
    /// Zone under `p` in a pane; `mid`: this pane has a middle zone. `None` never happens inside the pane.
    pub fn at(r: Rect, p: egui::Pos2, mid: bool) -> Option<Zone> {
        if !r.contains(p) { return None; }
        let (x, y) = ((p.x - r.left()) / r.width(), (p.y - r.top()) / r.height());
        Some(if x < 0.28 { Zone::Left } else if x > 0.72 { Zone::Right } else if mid && (0.3..=0.7).contains(&y) { Zone::Tab } else if mid { if y < 0.3 { Zone::Top } else { Zone::Bottom } } else if y < 0.5 { Zone::Top } else { Zone::Bottom })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layout { pub side_hidden: bool, pub dock: bool, pub review: bool, pub tree: Node, other: serde_json::Map<String, Value> }
impl Default for Layout {
    fn default() -> Self {
        Layout { side_hidden: false, dock: false, review: false, other: Default::default(), tree: Node::Split { row: true, k: vec![Node::P(Side), Node::P(Ed), Node::P(Rv), Node::P(Pv), Node::P(Cl)], s: vec![Size::Px(240.0), Size::W(58.0), Size::Px(300.0), Size::W(42.0), Size::Px(360.0)] } }
    }
}
type Path = Vec<usize>;
impl Node {
    pub fn leaves(&self, out: &mut Vec<Pane>) { match self { Node::P(p) => out.push(*p), Node::Tabs { tabs, .. } => out.extend(tabs), Node::Split { k, .. } => k.iter().for_each(|c| c.leaves(out)) } }
    fn find(&self, p: Pane) -> Option<Path> {
        match self { Node::P(q) => (*q == p).then(Vec::new), Node::Tabs { tabs, .. } => tabs.contains(&p).then(Vec::new), Node::Split { k, .. } => k.iter().enumerate().find_map(|(i, c)| c.find(p).map(|mut v| { v.insert(0, i); v })) }
    }
    pub fn get(&self, path: &[usize]) -> &Node { match (path.split_first(), self) { (Some((i, r)), Node::Split { k, .. }) => k[*i].get(r), _ => self } }
    pub fn get_mut(&mut self, path: &[usize]) -> &mut Node { match path.split_first() { None => self, Some((i, r)) => match self { Node::Split { k, .. } => k[*i].get_mut(r), _ => unreachable!() } } }
    fn json(&self) -> Value {
        match self {
            Node::P(p) => json!(p.key()),
            Node::Tabs { tabs, on } => json!({"tabs": tabs.iter().map(|p| p.key()).collect::<Vec<_>>(), "on": on.key()}),
            Node::Split { row, k, s } => json!({"d": if *row { "row" } else { "col" }, "k": k.iter().map(Node::json).collect::<Vec<_>>(), "s": s.iter().map(|s| match s { Size::W(w) => json!(round3(*w)), Size::Px(p) => json!({"px": p.round()}) }).collect::<Vec<_>>()}),
        }
    }
    fn parse(v: &Value) -> Option<Node> {
        if let Some(s) = v.as_str() { return Pane::from_key(s).map(Node::P); }
        if let Some(t) = v["tabs"].as_array() {
            let tabs: Vec<Pane> = t.iter().map(|x| Pane::from_key(x.as_str()?)).collect::<Option<_>>()?;
            let on = v["on"].as_str().and_then(Pane::from_key).filter(|p| tabs.contains(p)).or(tabs.first().copied())?;
            return Some(if tabs.len() == 1 { Node::P(tabs[0]) } else { Node::Tabs { tabs, on } });
        }
        let k: Vec<Node> = v["k"].as_array()?.iter().map(Node::parse).collect::<Option<_>>()?;
        if k.is_empty() { return None; }
        let s = (0..k.len()).map(|i| { let s = &v["s"][i]; s["px"].as_f64().map(|p| Size::Px(p as f32)).unwrap_or_else(|| Size::W(s.as_f64().filter(|w| *w > 0.0).unwrap_or(1.0) as f32)) }).collect();
        Some(Node::Split { row: v["d"].as_str() != Some("col"), k, s })
    }
}
fn round3(w: f32) -> f64 { (w as f64 * 1000.0).round() / 1000.0 }

impl Layout {
    /// Stored form; converts the flat layouts of old versions, starts over when damaged, adds missing panes.
    pub fn parse(v: &Value) -> Layout {
        let mut l = Layout::default();
        let Some(o) = v.as_object() else { return l };
        l.side_hidden = v["sideHidden"].as_bool().unwrap_or(false); l.dock = v["dock"].as_bool().unwrap_or(false); l.review = v["review"].as_bool().unwrap_or(false);
        l.other = o.iter().filter(|(k, _)| !["sideHidden", "dock", "review", "tree"].contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
        if v["tree"]["k"].is_array() { if let Some(t) = Node::parse(&v["tree"]) { l.tree = t; } }
        else if o.contains_key("order") || o.contains_key("sw") || o.contains_key("pw") || o.contains_key("cw") {
            let mut order: Vec<Pane> = v["order"].as_array().map(|a| a.iter().filter_map(|x| Pane::from_key(x.as_str()?)).collect()).unwrap_or(PANES.to_vec());
            for p in PANES { if !order.contains(&p) { order.push(p); } }
            let n = |k: &str, d: f64| v[k].as_f64().filter(|x| *x > 0.0).unwrap_or(d) as f32; let pw = n("pw", 42.0);
            let s = order.iter().map(|p| match p { Side => Size::Px(n("sw", 240.0)), Ed => Size::W(100.0 - pw), Pv => Size::W(pw), Cl => Size::Px(n("cw", 360.0)), Rv => Size::Px(300.0) }).collect();
            l.tree = Node::Split { row: true, k: order.into_iter().map(Node::P).collect(), s };
            for k in ["order", "sw", "pw", "cw"] { l.other.remove(k); }
        }
        let mut have = vec![]; l.tree.leaves(&mut have);
        let dup = (0..have.len()).any(|i| have[..i].contains(&have[i]));
        if dup || l.group(Ed).is_some() || !matches!(l.tree, Node::Split { .. }) || !have.contains(&Ed) { l.tree = Layout::default().tree; return l; }
        for p in PANES { if !have.contains(&p) { if p == Rv { l.insert(Ed, Rv, Zone::Right); } else if let Node::Split { k, s, .. } = &mut l.tree { k.push(Node::P(p)); s.push(p.px().map_or(Size::W(40.0), Size::Px)); } } }
        l
    }
    pub fn json(&self) -> Value {
        let mut o = self.other.clone();
        o.insert("sideHidden".into(), json!(self.side_hidden)); o.insert("dock".into(), json!(self.dock)); o.insert("review".into(), json!(self.review)); o.insert("tree".into(), self.tree.json());
        Value::Object(o)
    }
    /// The tab area `p` is in.
    pub fn group(&self, p: Pane) -> Option<&[Pane]> { match self.tree.get(&self.tree.find(p)?) { Node::Tabs { tabs, .. } => Some(tabs), _ => None } }
    pub fn front(&mut self, p: Pane) { if let Some(f) = self.tree.find(p) && let Node::Tabs { on, .. } = self.tree.get_mut(&f) { *on = p; } }
    pub fn is_front(&self, p: Pane, visible: &dyn Fn(Pane) -> bool) -> bool { match self.tree.find(p).map(|f| self.tree.get(&f)) { Some(Node::Tabs { tabs, on }) => front_of(tabs, *on, visible) == Some(p), Some(_) => true, None => false } }
    /// Ctrl+B folds the file panel together with everything that shares its area.
    pub fn folded(&self, p: Pane) -> bool { self.side_hidden && (p == Side || self.group(p).is_some_and(|g| g.contains(&Side))) }
    /// Stored width of the area with the file panel.
    pub fn side_px(&self) -> Option<f32> { let f = self.tree.find(Side)?; let (i, par) = f.split_last()?; match self.tree.get(par) { Node::Split { s, .. } => match s[*i] { Size::Px(p) => Some(p), _ => None }, _ => None } }
    pub fn remove(&mut self, p: Pane) {
        let Some(f) = self.tree.find(p) else { return };
        if let Node::Tabs { tabs, on } = self.tree.get_mut(&f) {
            let i = tabs.iter().position(|q| *q == p).unwrap(); tabs.remove(i);
            if *on == p { *on = tabs[i.saturating_sub(1)]; }
            if tabs.len() == 1 { let q = tabs[0]; *self.tree.get_mut(&f) = Node::P(q); }
            return;
        }
        let Some((i, par)) = f.split_last() else { return };
        let Node::Split { k, s, .. } = self.tree.get_mut(par) else { return };
        k.remove(*i); s.remove(*i);
        if k.len() == 1 {                                       // a split with one child left collapses into that child
            let only = k.remove(0);
            *self.tree.get_mut(par) = if par.is_empty() && !matches!(only, Node::Split { .. }) { Node::Split { row: true, k: vec![only], s: vec![Size::W(1.0)] } } else { only };
        }
    }
    /// Puts pane `p` as a tab into the area of pane `t`.
    pub fn merge(&mut self, t: Pane, p: Pane) {
        if t == p || t == Ed || p == Ed || self.group(t).is_some_and(|g| g.contains(&p)) { return; }
        self.remove(p); let Some(f) = self.tree.find(t) else { return }; if f.is_empty() { return; }
        match self.tree.get_mut(&f) { Node::Tabs { tabs, on } => { tabs.push(p); *on = p; } n => *n = Node::Tabs { tabs: vec![t, p], on: p } }
    }
    /// Puts pane `p` beside pane `t`.
    pub fn insert(&mut self, t: Pane, p: Pane, z: Zone) {
        let row = matches!(z, Zone::Left | Zone::Right); let before = matches!(z, Zone::Left | Zone::Top);
        let fixed = if row { p.px().map(Size::Px) } else { None };
        let Some(f) = self.tree.find(t) else { return };
        let two = |old: Node| { let new = (Node::P(p), fixed.unwrap_or(Size::W(1.0))); let old = (old, Size::W(1.0)); let (a, b) = if before { (new, old) } else { (old, new) }; Node::Split { row, k: vec![a.0, b.0], s: vec![a.1, b.1] } };
        let Some((&i, par)) = f.split_last() else { let old = self.tree.clone(); self.tree = two(old); return };
        let Node::Split { row: d, k, s } = self.tree.get_mut(par) else { return };
        if *d == row {                                          // same direction: becomes a neighbour and shares t's space
            let mine = fixed.unwrap_or_else(|| if let Size::W(w) = s[i] { s[i] = Size::W(w / 2.0); s[i] } else { Size::W(1.0) });
            let at = if before { i } else { i + 1 }; k.insert(at, Node::P(p)); s.insert(at, mine);
        } else { let old = std::mem::replace(&mut k[i], Node::P(p)); k[i] = two(old); }
    }
    /// A pane was dropped on `t`. Returns false when nothing may happen there.
    pub fn drop_pane(&mut self, p: Pane, t: Pane, z: Zone) -> bool {
        if z == Zone::Tab && t == Ed { if p == Pv { self.dock = true; } return p == Pv; }
        if p == Pv { self.dock = false; }
        let t = if p == t { match self.group(p).and_then(|g| g.iter().find(|x| **x != p)) { Some(x) => *x, None => return false } } else { t };
        if z == Zone::Tab { self.merge(t, p); } else { self.remove(p); self.insert(t, p, z); }
        true
    }
    /// Moves the divider between children `a` and `b` of the split at `path` so that it is `pos` px behind the start of `a`.
    pub fn drag(&mut self, g: &Gutter, pos: f32) {
        let len = g.span.1 - g.span.0; let min = if g.row { 170.0 } else { 90.0 };
        let x = (pos - g.span.0).min(len - min).max(min);
        let Node::Split { s, .. } = self.tree.get_mut(&g.path) else { return };
        match (s[g.a], s[g.b]) {
            (Size::Px(_), _) => s[g.a] = Size::Px((x - 4.0).round()),
            (_, Size::Px(_)) => s[g.b] = Size::Px((len - x - 4.0).round()),
            (Size::W(wa), Size::W(wb)) => { let (tot, sh) = (wa + wb, x / len); s[g.a] = Size::W(tot * sh); s[g.b] = Size::W(tot * (1.0 - sh)); }
        }
    }
}
fn front_of(tabs: &[Pane], on: Pane, visible: &dyn Fn(Pane) -> bool) -> Option<Pane> { if visible(on) && tabs.contains(&on) { Some(on) } else { tabs.iter().copied().find(|p| visible(*p)) } }

/// Divider between two visible neighbours.
#[derive(Clone, Debug, PartialEq)]
pub struct Gutter { pub rect: Rect, pub row: bool, pub path: Vec<usize>, pub a: usize, pub b: usize, /// from the start of `a` to the end of `b`
    pub span: (f32, f32) }
/// Area with a strip of tabs above its front pane.
#[derive(Clone, Debug, PartialEq)]
pub struct Strip { pub rect: Rect, pub tabs: Vec<Pane>, pub on: Pane }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Solved { pub panes: Vec<(Pane, Rect)>, pub strips: Vec<Strip>, pub gutters: Vec<Gutter> }
impl Solved { pub fn rect(&self, p: Pane) -> Option<Rect> { self.panes.iter().find(|x| x.0 == p).map(|x| x.1) } }
pub const GUT: f32 = 9.0;
/// Height of the strip of pills.
pub const STRIP: f32 = 38.0;

/// Space of flexbox with fixed and growing items: weights share what the fixed ones leave, never below `min`.
fn sizes(s: &[Size], total: f32, min: f32) -> Vec<f32> {
    let flex: f32 = s.iter().filter(|x| matches!(x, Size::W(_))).count() as f32 * min;
    let px: f32 = s.iter().map(|x| if let Size::Px(p) = x { *p } else { 0.0 }).sum();
    let shrink = if px > 0.0 && px + flex > total { ((total - flex) / px).clamp(0.2, 1.0) } else { 1.0 };
    let mut out: Vec<Option<f32>> = s.iter().map(|x| if let Size::Px(p) = x { Some(p * shrink) } else { None }).collect();
    loop {
        let left = total - out.iter().flatten().sum::<f32>(); let w: f32 = s.iter().zip(&out).map(|(x, o)| match (x, o) { (Size::W(w), None) => *w, _ => 0.0 }).sum();
        let small: Vec<usize> = (0..s.len()).filter(|&i| out[i].is_none() && matches!(s[i], Size::W(x) if left * x / w < min)).collect();
        if small.is_empty() { return s.iter().zip(out).map(|(x, o)| match (x, o) { (_, Some(v)) => v, (Size::W(x), None) => left * x / w, _ => 0.0 }).collect(); }
        for i in small { out[i] = Some(min); }
    }
}
/// Rectangles of everything visible. `slot`: side-by-side view, the file panel has its own fixed place and is left out here.
pub fn solve(l: &Layout, visible: &dyn Fn(Pane) -> bool, area: Rect, slot: bool) -> Solved {
    let mut out = Solved::default();
    let vis = |p: Pane| visible(p) && !(p == Pv && l.dock);
    if shown(&l.tree, l, &vis, slot) { place(&l.tree, l, &vis, slot, area, &mut vec![], &mut out); }
    out
}
/// The area with the file panel alone (peeking sidebar or side-by-side slot).
pub fn solve_side(l: &Layout, visible: &dyn Fn(Pane) -> bool, area: Rect) -> Solved {
    let mut out = Solved::default(); let vis = |p: Pane| visible(p) && !(p == Pv && l.dock);
    match l.tree.find(Side).map(|f| l.tree.get(&f)) { Some(Node::Tabs { tabs, on }) => tab_area(tabs, *on, &vis, area, &mut out), _ => out.panes.push((Side, area)) }
    out
}
fn shown(n: &Node, l: &Layout, vis: &dyn Fn(Pane) -> bool, slot: bool) -> bool {
    match n {
        Node::P(p) => vis(*p) && !(*p == Side && (l.side_hidden || slot)),
        Node::Tabs { tabs, .. } => tabs.iter().any(|p| vis(*p)) && !(tabs.contains(&Side) && (l.side_hidden || slot)),
        Node::Split { k, .. } => k.iter().any(|c| shown(c, l, vis, slot)),
    }
}
fn tab_area(tabs: &[Pane], on: Pane, vis: &dyn Fn(Pane) -> bool, r: Rect, out: &mut Solved) {
    let open: Vec<Pane> = tabs.iter().copied().filter(|p| vis(*p)).collect();
    let Some(front) = front_of(tabs, on, vis) else { return };
    if open.len() < 2 { out.panes.push((front, r)); return; }
    let h = STRIP.min(r.height());
    out.strips.push(Strip { rect: Rect::from_min_size(r.min, vec2(r.width(), h)), tabs: open, on: front });
    out.panes.push((front, Rect::from_min_max(pos2(r.left(), r.top() + h), r.max)));
}
fn place(n: &Node, l: &Layout, vis: &dyn Fn(Pane) -> bool, slot: bool, r: Rect, path: &mut Vec<usize>, out: &mut Solved) {
    match n {
        Node::P(p) => out.panes.push((*p, r)),
        Node::Tabs { tabs, on } => tab_area(tabs, *on, vis, r, out),
        Node::Split { row, k, s } => {
            let on: Vec<usize> = (0..k.len()).filter(|&i| shown(&k[i], l, vis, slot)).collect();
            let mut sz: Vec<Size> = on.iter().map(|&i| s[i]).collect();
            if sz.iter().all(|x| matches!(x, Size::Px(_))) && let Some(x) = sz.last_mut() { *x = Size::W(1.0); }   // only fixed ones: the last one fills
            let len = if *row { r.width() } else { r.height() } - GUT * (on.len() - 1) as f32;
            let v = if on.len() == 1 { vec![len] } else { sizes(&sz, len, if *row { 200.0 } else { 110.0 }) };
            let mut at = if *row { r.left() } else { r.top() };
            let mk = |a: f32, w: f32| if *row { Rect::from_min_size(pos2(a, r.top()), vec2(w, r.height())) } else { Rect::from_min_size(pos2(r.left(), a), vec2(r.width(), w)) };
            for (j, &i) in on.iter().enumerate() {
                if j > 0 { out.gutters.push(Gutter { rect: mk(at, GUT), row: *row, path: path.clone(), a: on[j - 1], b: i, span: (at - v[j - 1], at + GUT + v[j]) }); at += GUT; }
                path.push(i); place(&k[i], l, vis, slot, mk(at, v[j]), path, out); path.pop();
                at += v[j];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: Rect = Rect::from_min_max(pos2(0.0, 46.0), pos2(1440.0, 900.0));
    fn vis(p: Pane) -> bool { !matches!(p, Cl | Rv) }
    fn leaves(l: &Layout) -> String { l.tree.json().to_string() }
    #[test]
    fn default_geometry_like_the_old_app() {
        let s = solve(&Layout::default(), &vis, A, false);
        // 1440 - 240 - 2 * 9 = 1182, 58 % / 42 %
        assert_eq!(s.panes.iter().map(|p| p.0).collect::<Vec<_>>(), [Side, Ed, Pv]); assert_eq!(s.rect(Side).unwrap().width(), 240.0);
        assert!((s.rect(Ed).unwrap().width() - 685.56).abs() < 0.1); assert_eq!(s.rect(Pv).unwrap().right(), 1440.0); assert_eq!(s.gutters.len(), 2);
    }
    #[test]
    fn json_round_trip_and_unknown_keys() {
        let mut l = Layout::default(); l.merge(Side, Rv); l.dock = true; l.drop_pane(Cl, Pv, Zone::Bottom);
        let mut j = l.json(); j["future"] = json!(1); let m = Layout::parse(&j); assert_eq!(m.tree, l.tree); assert_eq!(m.json()["future"], 1);
    }
    #[test]
    fn old_flat_and_damaged_layouts() {
        let l = Layout::parse(&json!({"sw": 220, "pw": 45, "order": ["side", "ed", "pv", "cl"]}));
        let Node::Split { k, s, .. } = &l.tree else { panic!() }; assert_eq!(k.len(), 5); assert_eq!((s[0], s[1], s[2]), (Size::Px(220.0), Size::W(55.0), Size::W(45.0)));
        for bad in [json!({"tree": {"d": "row", "k": ["ed", "ed"], "s": [1, 1]}}), json!({"tree": {"d": "row", "k": [{"tabs": ["ed", "pv"], "on": "ed"}], "s": [1]}}), json!({"tree": {"d": "row", "k": ["foo"], "s": [1]}}), json!(null)] { assert_eq!(Layout::parse(&bad).tree, Layout::default().tree); }
        let l = Layout::parse(&json!({"tree": {"d": "row", "k": ["side", "ed", "pv", "cl"], "s": [{"px": 200}, 1, 1, {"px": 300}]}})); let mut v = vec![]; l.tree.leaves(&mut v); assert_eq!(v, [Side, Ed, Rv, Pv, Cl]);   // Review right of the editor
    }
    #[test]
    fn merge_split_and_back() {
        let all = |_: Pane| true; let mut l = Layout::default();
        assert!(l.drop_pane(Rv, Side, Zone::Tab)); assert_eq!(l.group(Side), Some(&[Side, Rv][..])); assert!(l.is_front(Rv, &all));
        assert!(l.drop_pane(Cl, Pv, Zone::Tab)); let s = solve(&l, &all, A, false); assert_eq!(s.strips.len(), 2);
        // an area with one open pane has no strip
        assert_eq!(solve(&l, &vis, A, false).strips.len(), 0); assert_eq!(solve(&l, &vis, A, false).panes.len(), 3);
        assert!(l.drop_pane(Cl, Cl, Zone::Bottom)); assert!(l.group(Pv).is_none()); let s = solve(&l, &all, A, false); assert!(s.rect(Cl).unwrap().top() > s.rect(Pv).unwrap().bottom());
        l.drop_pane(Cl, Pv, Zone::Tab); l.drop_pane(Pv, Rv, Zone::Tab); l.drop_pane(Cl, Pv, Zone::Tab); assert_eq!(l.group(Side).unwrap().len(), 4);
        l.side_hidden = true; assert!(l.folded(Pv) && !l.folded(Ed)); assert_eq!(solve(&l, &all, A, false).panes.len(), 1);
        assert_eq!(solve_side(&l, &all, A).strips[0].tabs.len(), 4);
        assert!(!l.drop_pane(Cl, Ed, Zone::Tab)); assert!(l.drop_pane(Pv, Ed, Zone::Tab)); assert!(l.dock);
        let _ = leaves(&l);
    }
    #[test]
    fn insert_shares_or_splits() {
        let mut l = Layout::default(); l.drop_pane(Pv, Ed, Zone::Left);
        let Node::Split { k, s, .. } = &l.tree else { panic!() }; assert_eq!(k[1], Node::P(Pv)); assert_eq!((s[1], s[2]), (Size::W(29.0), Size::W(29.0)));
        l.drop_pane(Pv, Ed, Zone::Bottom); let r = solve(&l, &vis, A, false); assert!(r.rect(Pv).unwrap().top() > r.rect(Ed).unwrap().bottom()); assert_eq!(r.rect(Pv).unwrap().width(), r.rect(Ed).unwrap().width());
        assert!(!l.drop_pane(Side, Side, Zone::Left), "alone in its area");
    }
    #[test]
    fn dividers() {
        let mut l = Layout::default(); let g = solve(&l, &vis, A, false).gutters;
        l.drag(&g[0], 304.0); assert_eq!(solve(&l, &vis, A, false).rect(Side).unwrap().width(), 300.0);
        l.drag(&g[0], 10.0); assert_eq!(l.side_px(), Some(166.0));
        l.drag(&g[1], 9999.0); let w = solve(&l, &vis, A, false).rect(Pv).unwrap().width(); assert!((160.0..=201.0).contains(&w), "{w}");
    }
    #[test]
    fn small_window_keeps_minimum() {
        let r = Rect::from_min_size(pos2(0.0, 0.0), vec2(960.0, 500.0)); let s = solve(&Layout::default(), &|_| true, r, false);
        assert!(s.rect(Ed).unwrap().width() >= 199.0); assert!(s.panes.iter().all(|p| p.1.right() <= 961.0));
    }
    #[test]
    fn zones() { let r = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0)); let z = |x, y, m| Zone::at(r, pos2(x, y), m).unwrap(); assert_eq!([z(10., 50., true), z(90., 5., true), z(50., 10., true), z(50., 50., true), z(50., 45., false), z(50., 95., true)], [Zone::Left, Zone::Right, Zone::Top, Zone::Tab, Zone::Top, Zone::Bottom]); }
}

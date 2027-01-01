//! How well found panels match the real ones.
use ferry_panels::Panel;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Marks {
    pub(crate) pages: usize,
    /// Real panels, found ones, and found ones in the right place.
    pub(crate) real: usize,
    pub(crate) found: usize,
    pub(crate) right: usize,
    /// In the right place to within a fifth, not a half.
    pub(crate) close: usize,
    /// Pages with every panel right and none extra. For a page with no panels, pages shown whole.
    pub(crate) exact: usize,
    /// Pages where at least two panels were matched, and how many of those were in the right order.
    pub(crate) ordered: usize,
    pub(crate) in_order: usize,
    /// Pages stepped through when something about them was wrong.
    pub(crate) wrong: usize,
}

/// How much two boxes share, of all they cover.
fn shared(a: &Panel, b: &Panel) -> f32 {
    let size = |p: &Panel| (p.right - p.left).max(0.0) * (p.bottom - p.top).max(0.0);
    let both = Panel {
        left: a.left.max(b.left),
        top: a.top.max(b.top),
        right: a.right.min(b.right),
        bottom: a.bottom.min(b.bottom),
    };
    size(&both) / (size(a) + size(b) - size(&both)).max(f32::EPSILON)
}

/// Each real panel’s place among the found ones, if it was found. Best matches go first.
fn matched(found: &[Panel], real: &[Panel], least: f32) -> Vec<Option<usize>> {
    let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
    for (r, a) in real.iter().enumerate() {
        pairs.extend(found.iter().enumerate().map(|(f, b)| (shared(a, b), r, f)).filter(|p| p.0 >= least));
    }
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (mut out, mut used) = (vec![None; real.len()], vec![false; found.len()]);
    for (_, r, f) in pairs {
        if out[r].is_none() && !used[f] {
            (out[r], used[f]) = (Some(f), true);
        }
    }
    out
}

impl Marks {
    /// Marks one page. `real` is in reading order, and empty when the page should be shown whole.
    pub(crate) fn add(&mut self, found: &[Panel], real: &[Panel]) {
        let at: Vec<usize> = matched(found, real, 0.5).into_iter().flatten().collect();
        let close = matched(found, real, 0.8).into_iter().flatten().count();
        let order = at.is_sorted();
        let exact = at.len() == real.len() && at.len() == found.len();
        self.pages += 1;
        self.real += real.len();
        self.found += found.len();
        self.right += at.len();
        self.close += close;
        self.exact += usize::from(exact);
        self.ordered += usize::from(at.len() > 1);
        self.in_order += usize::from(at.len() > 1 && order);
        self.wrong += usize::from(!found.is_empty() && !(exact && order));
    }
}

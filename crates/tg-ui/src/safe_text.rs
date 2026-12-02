use std::ops::Range;

use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::*;
use tg_core::{Reason, SafeText, code_points};

pub fn safe_text(text: &SafeText, cx: &App) -> StyledText {
    selected_text(text, None, cx)
}

/// `text` with what was replaced marked, over the shading of the `selected` bytes.
pub fn selected_text(text: &SafeText, selected: Option<Range<usize>>, cx: &App) -> StyledText {
    let shaded = HighlightStyle { background_color: Some(cx.theme().selection), ..Default::default() };
    let replaced = HighlightStyle {
        color: Some(black()),
        background_color: Some(cx.theme().warning),
        font_weight: Some(FontWeight::BOLD),
        ..Default::default()
    };
    let marks: Vec<_> = selected
        .map(|range| (range, shaded))
        .into_iter()
        .chain(text.replaced_ranges().into_iter().map(|range| (range, replaced)))
        .collect();
    let mut cuts: Vec<_> = marks.iter().flat_map(|(range, _)| [range.start, range.end]).collect();
    cuts.sort_unstable();
    cuts.dedup();
    let runs: Vec<_> = cuts
        .windows(2)
        .filter_map(|cut| {
            let run = cut[0]..cut[1];
            let styles = marks.iter().filter(|(range, _)| range.start <= run.start && run.end <= range.end);
            styles.map(|&(_, style)| style).reduce(HighlightStyle::highlight).map(|style| (run, style))
        })
        .collect();
    StyledText::new(text.to_string()).with_highlights(runs)
}

/// The name, then one warning per reason listing what was replaced, e.g. `Latin in a Cyrillic word: l i c e`.
pub fn name_label(name: &SafeText, cx: &App) -> Div {
    let mut replaced: Vec<_> = name.replaced().collect();
    replaced.sort_unstable();
    replaced.dedup();
    let warnings = replaced.chunk_by(|a, b| a.0 == b.0).map(|group| {
        let graphemes: Vec<_> = group
            .iter()
            .map(|&(reason, grapheme)| match reason {
                Reason::NotAllowed => format!("{grapheme} {}", code_points(grapheme)),
                Reason::MixedAlphabets { .. } => grapheme.to_string(),
            })
            .collect();
        warning(format!("{}: {}", group[0].0, graphemes.join(" ")), cx)
    });
    h_flex().gap_2().child(div().min_w_0().child(safe_text(name, cx))).children(warnings.map(|w| w.flex_none()))
}

/// A red warning badge.
pub fn warning(text: String, cx: &App) -> Div {
    div().px_1().text_xs().bg(cx.theme().danger).text_color(cx.theme().danger_foreground).child(text)
}

/// Puts @usernames in the monospace font in every theme, where `0`/`o`, `1`/`l` and `rn`/`m` look different.
pub fn handle_font<E: Styled>(element: E, cx: &App) -> E {
    element.font_family(cx.theme().mono_font_family.clone())
}

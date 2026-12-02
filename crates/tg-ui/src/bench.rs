//! Display speed, started with `PLAINGRAM_BENCH=1`: plaingram scrolls the open chat up one trackpad step a frame, first
//! unlocked from the display, drawing frame after frame without waiting for it, then as the display paces it, logs the
//! frame rates, and quits. Unlocked frames are rendered, laid out and painted but not shown, so the GPU's share is left
//! out.

use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, ensure};
use gpui_kit::{
    App, AsyncWindowContext, Context, PlatformInput, ScrollDelta, ScrollEvent, Task, WeakEntity, Window, point, px,
};
use tg_core::SafeContent;

use crate::app::{Plaingram, fps_label};

/// Time for the open chat and its photos to load before scrolling starts.
const WARMUP: Duration = Duration::from_secs(6);
const SECONDS: usize = 10;
const UNLOCKED_FRAMES: usize = 600;
const STEP: f32 = 24.;

pub(crate) fn enabled() -> bool {
    std::env::var_os("PLAINGRAM_BENCH").is_some()
}

pub(crate) fn start(window: &mut Window, cx: &mut Context<Plaingram>) -> Option<Task<()>> {
    enabled().then_some(())?;
    Some(cx.spawn_in(window, async move |app, cx| {
        let ran = run(app, cx).await;
        if let Err(error) = ran.and(cx.update(|_, cx| cx.quit())) {
            tracing::error!("benchmark failed: {error:#}");
        }
    }))
}

fn scroll_up(window: &mut Window, cx: &mut App) {
    let size = window.viewport_size();
    let scroll = ScrollEvent {
        position: point(size.width * 0.6, size.height * 0.5),
        delta: ScrollDelta::Pixels(point(px(0.), px(STEP))),
        ..Default::default()
    };
    window.dispatch_event(PlatformInput::Scroll(scroll), cx);
}

fn scroll_each_frame(until: Instant, window: &mut Window, cx: &mut App) {
    if Instant::now() < until {
        scroll_up(window, cx);
        window.on_next_frame(move |window, cx| scroll_each_frame(until, window, cx));
    }
}

async fn run(app: WeakEntity<Plaingram>, cx: &mut AsyncWindowContext) -> Result<()> {
    cx.background_executor().timer(WARMUP).await;
    let start = app.update(cx, |app, cx| (app.scroller.read(cx).logical_scroll_top().item_ix, app.messages.len()))?;
    let mut frames = Vec::with_capacity(UNLOCKED_FRAMES);
    for _ in 0..UNLOCKED_FRAMES {
        cx.update(|window, cx| {
            scroll_up(window, cx);
            let started = Instant::now();
            window.draw(cx).clear(cx);
            frames.push(started.elapsed());
        })?;
        cx.background_executor().timer(Duration::ZERO).await;
    }
    let (rows, photos) = app.update(cx, |app, cx| {
        let (top, count) = start;
        let older = app.messages.len().checked_sub(count).context("the chat changed during the benchmark")?;
        let end = app.scroller.read(cx).logical_scroll_top().item_ix;
        let passed = app.messages.get(end..top + older).filter(|passed| !passed.is_empty());
        let passed = passed.context("the open chat did not scroll up")?;
        anyhow::Ok((passed.len(), passed.iter().filter(|m| matches!(m.content, SafeContent::Photo { .. })).count()))
    })??;
    frames.sort_unstable();
    let ms = |frame: Duration| frame.as_secs_f64() * 1000.;
    let mean = frames.iter().map(|&frame| ms(frame)).sum::<f64>() / UNLOCKED_FRAMES as f64;
    tracing::info!(
        "benchmark: unlocked {:.0} fps, frames take {mean:.2} ms on average, {:.2} ms at p95, {:.2} ms at most; \
         scrolled past {rows} messages, {photos} photos",
        1000. / mean,
        ms(frames[UNLOCKED_FRAMES * 95 / 100]),
        ms(frames[UNLOCKED_FRAMES - 1]),
    );
    // GPUI draws a window in the background at 30 fps.
    cx.update(|window, cx| {
        cx.activate(true);
        window.activate_window();
    })?;
    app.update(cx, |app, _| app.fps.get_or_insert_default().clear())?;
    let until = Instant::now() + Duration::from_secs(SECONDS as u64);
    cx.update(|window, cx| scroll_each_frame(until, window, cx))?;
    let mut per_second = Vec::with_capacity(SECONDS);
    for _ in 0..SECONDS {
        cx.background_executor().timer(Duration::from_secs(1)).await;
        per_second.push(app.update(cx, |app, _| app.fps.as_ref().map_or(0, |frames| frames.len()))?);
    }
    ensure!(
        per_second.iter().any(|&frames| frames > 0),
        "no frames were shown; is the screen locked or the window hidden?"
    );
    let shown = cx.update(|_, cx| fps_label(per_second.iter().sum::<usize>() / SECONDS, cx))?;
    tracing::info!("benchmark: shown {shown} on average, each second {per_second:?}");
    Ok(())
}

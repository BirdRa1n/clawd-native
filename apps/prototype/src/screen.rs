//! A GPUI test screen next to the native pet. GPUI has to own the application object, so with
//! this feature it also runs the main loop.

use gpui::{
    ActivationPolicy, App, AsyncApp, Bounds, Context, FocusHandle, KeyDownEvent, Result, Task,
    Window, WindowBounds, WindowHandle, WindowOptions, div, prelude::*, px, rgb, size,
    uniform_list,
};
use std::time::Duration;

struct TestScreen {
    focus: FocusHandle,
    text: String,
}

impl TestScreen {
    /// Enough to see that keys arrive. Real screens need GPUI's input handler for dead keys.
    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "backspace" {
            self.text.pop();
        } else if let Some(typed) = &event.keystroke.key_char {
            self.text.push_str(typed);
        }
        cx.notify();
    }
}

impl Render for TestScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let field = div()
            .id("field")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .m_2()
            .p_2()
            .border_1()
            .border_color(rgb(0x558da0))
            .child(format!("{}|", self.text));
        let rows = uniform_list("rows", 100, |range, _, _| {
            range
                .map(|row| div().px_2().child(format!("Row {}", row + 1)))
                .collect()
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0xffffff))
            .text_color(rgb(0x1d2b33))
            .child(field)
            .child(rows.flex_1())
    }
}

fn open(cx: &mut App) -> Task<Result<WindowHandle<TestScreen>>> {
    let bounds = Bounds::centered(None, size(px(480.0), px(640.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        ..Default::default()
    };
    cx.open_window(options, |window, cx| {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        cx.new(|_| TestScreen {
            focus,
            text: String::new(),
        })
    })
}

/// Waits, keeps the screen open for `stay`, and repeats.
async fn cycle(cx: &mut AsyncApp, wait: Duration, stay: Duration, times: u32) -> Result<()> {
    for round in 1..=times {
        cx.background_executor().timer(wait).await;
        // Not activated: measuring must not take the keyboard from whoever is working.
        let window = cx.update(open).await?;
        println!("{round} open");
        cx.background_executor().timer(stay).await;
        window.update(cx, |_, window, _| window.remove_window())?;
        println!("{round} closed");
    }
    Ok(())
}

/// Runs the pet inside GPUI. `cycles` (wait, stay, times) opens and closes the screen by itself.
pub fn run(
    start_pet: impl FnOnce(Box<dyn Fn()>) + 'static,
    cycles: Option<(Duration, Duration, u32)>,
) {
    gpui_platform::application().run(move |cx| {
        cx.set_activation_policy(ActivationPolicy::Accessory);
        let app = cx.to_async();
        start_pet(Box::new(move || {
            app.update(|cx| {
                cx.activate(true);
                open(cx).detach_and_log_err(cx);
            });
        }));
        if let Some((wait, stay, times)) = cycles {
            cx.spawn(async move |cx: &mut AsyncApp| {
                if let Err(error) = cycle(cx, wait, stay, times).await {
                    eprintln!("{error}");
                }
            })
            .detach();
        }
    });
}

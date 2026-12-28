#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use chess4fun_engine::web::start_web_server_background;
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::WindowBuilder,
};
use wry::WebViewBuilder;

fn main() {
    let port = start_web_server_background(0);
    let url = format!("http://127.0.0.1:{}", port);

    let event_loop = EventLoop::new();
    let window = WindowBuilder::new()
        .with_title("Chess4Fun")
        .with_inner_size(LogicalSize::new(1160.0, 800.0))
        .with_min_inner_size(LogicalSize::new(820.0, 620.0))
        .build(&event_loop)
        .expect("failed to create desktop window");

    let _webview = WebViewBuilder::new()
        .with_url(&url)
        .build(&window)
        .expect("failed to create embedded WebView");

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = event
        {
            *control_flow = ControlFlow::Exit;
        }
    });
}

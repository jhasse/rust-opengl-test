#[macro_use]
extern crate log;

use paths::Paths;
use std::time::Instant;
use window::Window;

use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

mod engine;
mod font;
mod menu;
mod modelview;
mod paths;
mod rectangle;
mod shader;
mod shader_program;
mod shader_programs;
mod texture;
mod window;

struct App {
    paths: Paths,
    window: Option<Window>,
    last_time: Instant,
    frames: f64,
    counter: f64,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            self.window = Some(Window::new(&self.paths, event_loop));
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(window) = self.window.as_mut() else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            WindowEvent::Resized(size) => {
                window.handle_resize(size);
            }
            WindowEvent::RedrawRequested => {
                window.render_frame(&mut self.last_time, &mut self.frames, &mut self.counter);
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

fn main() {
    let event_loop = EventLoop::new().unwrap();
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut app = App {
        paths: Paths::new(),
        window: None,
        last_time: Instant::now(),
        frames: 0.0,
        counter: 0.0,
    };
    event_loop.run_app(&mut app).unwrap();
}

use std::{num::NonZeroU32, rc::Rc, time::Duration};

use softbuffer::{Context, Surface};
use winit::{
    application::ApplicationHandler, dpi::{PhysicalSize, Size}, event::WindowEvent, event_loop::{ActiveEventLoop, OwnedDisplayHandle}, raw_window_handle::{DisplayHandle, HasDisplayHandle}, window::{Window, WindowAttributes, WindowId},
};

use crate::emulator::Emulator;

mod emulator;

pub struct App {
    pub emulator: Emulator,
    window: Option<Rc<Window>>,
    surface: Option<Surface<OwnedDisplayHandle, Rc<Window>>>,
}

impl App {
    const SCALE: u32 = 16;

    pub fn new() -> Self {
        Self {
            emulator: Emulator::default(),
            window: None,
            surface: None,
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let width = Emulator::VIDEO_WIDTH as u32 * Self::SCALE;
        let height = Emulator::VIDEO_HEIGHT as u32 * Self::SCALE;

        let window_attributes = WindowAttributes::default()
            .with_title("CHIP-8 emulator")
            .with_inner_size(PhysicalSize::<u32>::from((width, height)))
            .with_resizable(false);

        let window = Rc::new(event_loop.create_window(window_attributes).unwrap());
        let context = Context::new(event_loop.owned_display_handle()).unwrap();

        let surface = Surface::new(&context, window.clone()).unwrap();
        self.surface = Some(surface);
        self.window = Some(window.clone());
        window.request_redraw();
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let surface = self.surface.as_mut().unwrap();

        match event {
            WindowEvent::Resized(size) => {
                let width = NonZeroU32::new(size.width).unwrap();
                let height = NonZeroU32::new(size.height).unwrap();
                surface.resize(width, height).unwrap();
            }
            WindowEvent::RedrawRequested => {
                self.emulator.cycle();

                let mut buffer = surface.buffer_mut().unwrap();
                let width = buffer.width().get();
                let height = buffer.height().get();
                let scale = width / Emulator::VIDEO_WIDTH as u32;

                for x in 0..width {
                    for y in 0..height {
                        let scaled_x = x / scale;
                        let scaled_y = y / scale;

                        if scaled_x >= Emulator::VIDEO_WIDTH as u32 || scaled_y >= Emulator::VIDEO_HEIGHT as u32  {
                            buffer[(y * width + x) as usize] = 0;
                            break;
                        }

                        let pos = (scaled_y * Emulator::VIDEO_WIDTH as u32 + scaled_x) as usize;

                        buffer[(y * width + x) as usize] = self.emulator.video[pos];
                    }
                }

                buffer.present().unwrap();
                std::thread::sleep(Duration::from_millis(10));
                self.window.as_ref().unwrap().request_redraw();
            }
            WindowEvent::CloseRequested => event_loop.exit(),
            _ => (),
        }
    }
}

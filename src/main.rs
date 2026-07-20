use anyhow::{Context, Result};
use chip_8::App;
use winit::event_loop::{ControlFlow, EventLoop};

fn main() -> Result<()> {
    let event_loop = EventLoop::new()?;

    let mut app = App::new();
    app.emulator.load_rom(&std::env::args().nth(1).context("arg 1 must be a valid path to a rom")?)?;

    event_loop.run_app(&mut app)?;
    Ok(())
}

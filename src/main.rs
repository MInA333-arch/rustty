// SPDX-License-Identifier: GPL-3.0-only

mod app;
mod config;
mod fonts;
mod terminal;
mod theme;

use std::path::PathBuf;

use app::{AppOptions, RusttyApp};
use clap::Parser;
use config::Config;
use eframe::{egui, NativeOptions};

#[derive(Parser, Debug)]
#[command(
    name = "rustty",
    version,
    about = "Rustty — a small, Ghostty-inspired terminal emulator for Linux"
)]
struct Cli {
    /// Run this command instead of the configured shell
    #[arg(
        short = 'e',
        long = "execute",
        value_name = "COMMAND",
        num_args = 1..,
        trailing_var_arg = true,
        allow_hyphen_values = true
    )]
    command: Vec<String>,

    /// Directory in which the first terminal starts
    #[arg(short = 'w', long = "working-directory", value_name = "DIR")]
    working_directory: Option<PathBuf>,

    /// Use a specific configuration file
    #[arg(short = 'c', long = "config", value_name = "FILE")]
    config: Option<PathBuf>,

    /// Override the initial tab/window title
    #[arg(short = 'T', long = "title", value_name = "TITLE")]
    title: Option<String>,

    /// Override the configured theme
    #[arg(long = "theme", value_name = "NAME")]
    theme: Option<String>,
}

fn main() -> eframe::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();

    let cli = Cli::parse();
    let (config, config_path, warning) = match Config::load(cli.config.as_deref()) {
        Ok(result) => result,
        Err(err) => {
            eprintln!("rustty: {err:#}. Using built-in defaults.");
            let mut config = Config::default();
            config.validate();
            let path = cli.config.clone().unwrap_or_else(Config::path);
            (config, path, Some(format!("{err:#}")))
        }
    };

    let cwd = cli
        .working_directory
        .or_else(|| std::env::current_dir().ok());
    let command =
        (!cli.command.is_empty()).then(|| (cli.command[0].clone(), cli.command[1..].to_vec()));
    let transparent = config.appearance.opacity < 1.0;

    let options = NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Rustty")
            .with_inner_size([config.window.width, config.window.height])
            .with_min_inner_size([480.0, 320.0])
            .with_app_id("rustty")
            .with_icon(window_icon())
            .with_transparent(transparent),
        renderer: eframe::Renderer::Glow,
        vsync: true,
        ..NativeOptions::default()
    };

    let app_options = AppOptions {
        config,
        config_path,
        config_warning: warning,
        cwd,
        command,
        title: cli.title,
        theme: cli.theme,
    };

    eframe::run_native(
        "Rustty",
        options,
        Box::new(move |cc| Ok(Box::new(RusttyApp::new(&cc.egui_ctx, app_options)))),
    )
}

/// A tiny runtime icon: dark rounded tile with an amber `>_` prompt.
/// Drawing it in code avoids shipping (and decoding) a large image.
fn window_icon() -> egui::IconData {
    const SIZE: usize = 64;
    let mut rgba = vec![0u8; SIZE * SIZE * 4];

    let dark = (11, 14, 20);
    let amber = (230, 180, 80);

    for y in 0..SIZE {
        for x in 0..SIZE {
            let radius = 11.0_f32;
            let dx = if (x as f32) < radius {
                radius - x as f32
            } else if x as f32 >= SIZE as f32 - radius {
                x as f32 - (SIZE as f32 - radius - 1.0)
            } else {
                0.0
            };
            let dy = if (y as f32) < radius {
                radius - y as f32
            } else if y as f32 >= SIZE as f32 - radius {
                y as f32 - (SIZE as f32 - radius - 1.0)
            } else {
                0.0
            };
            let distance = (dx * dx + dy * dy).sqrt();
            if distance > radius {
                continue;
            }

            let color = if distance > radius - 2.0 { amber } else { dark };
            set_pixel(&mut rgba, SIZE, x, y, color, 255);
        }
    }

    // The two strokes of `>`.
    for step in 0..24 {
        let x = 17 + step;
        let spread = (step * 15) / 24;
        let top = 32 - spread;
        let bottom = 32 + spread;
        for dy in -1..=1 {
            for dx in -1..=1 {
                set_pixel(&mut rgba, SIZE, x, (top as isize + dy) as usize, amber, 255);
                set_pixel(
                    &mut rgba,
                    SIZE,
                    x,
                    (bottom as isize + dy) as usize,
                    amber,
                    255,
                );
                let _ = dx;
            }
        }
    }

    // Underscore.
    for x in 40..53 {
        for y in 47..50 {
            set_pixel(&mut rgba, SIZE, x, y, amber, 255);
        }
    }

    egui::IconData {
        rgba,
        width: SIZE as u32,
        height: SIZE as u32,
    }
}

fn set_pixel(rgba: &mut [u8], size: usize, x: usize, y: usize, color: (u8, u8, u8), alpha: u8) {
    if x >= size || y >= size {
        return;
    }
    let offset = (y * size + x) * 4;
    rgba[offset] = color.0;
    rgba[offset + 1] = color.1;
    rgba[offset + 2] = color.2;
    rgba[offset + 3] = alpha;
}

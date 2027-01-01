//! Brume, a desktop browser that reduces tracking by default.
#![windows_subsystem = "windows"]

mod app;
mod clock;
mod engine;
// On Linux, only a trial reads the files of the extensions.
#[cfg_attr(not(windows), allow(dead_code))]
mod extensions;
mod import;
#[cfg(test)]
mod measures;
mod network;
mod platform;
mod privacy;
mod storage;
mod timeline;
mod ui;
mod updates;

use std::time::Duration;

use app::{Ended, SleepDelays, StartOptions};
use storage::settings::Style;

fn main() {
    platform::process::prepare();
    #[cfg(windows)]
    if updates::finishing::finish() {
        return;
    }
    let options = parse(std::env::args().skip(1));
    if let Some(path) = options
        .as_ref()
        .ok()
        .and_then(|options| options.timeline.as_ref())
        && let Err(error) = timeline::start(path)
    {
        platform::dialogs::fatal(&format!("The timeline cannot be written: {error}"));
        std::process::exit(1);
    }
    let opened = options
        .as_ref()
        .ok()
        .and_then(|options| options.address.clone());
    if let Ok(options) = &options
        && !options.chosen_styles.is_empty()
    {
        std::process::exit(app::keep_styles(options).is_err().into());
    }
    match options.and_then(app::start) {
        Ok(Ended {
            addresses,
            #[cfg(windows)]
            update,
        }) => {
            #[cfg(windows)]
            if let Some(folder) = update
                && updates::finishing::hand_over(
                    &folder,
                    options_without(opened.clone()),
                    &addresses,
                )
                .is_ok()
            {
                return;
            }
            for address in addresses {
                start_again(opened.clone(), address);
            }
        }
        Err(message) => {
            platform::dialogs::fatal(&message);
            std::process::exit(1);
        }
    }
}

/// The options of this start, without the address that it opened.
fn options_without(opened: Option<String>) -> impl Iterator<Item = String> {
    let arguments = std::env::args().skip(1);
    let arguments = arguments.take_while(|argument| argument != "--link");
    arguments.filter(move |argument| Some(argument) != opened.as_ref())
}

/// Opens an address received while this browser was closing, with the same options.
fn start_again(opened: Option<String>, address: String) {
    let address = Some(address).filter(|address| !address.is_empty());
    if let Ok(program) = std::env::current_exe() {
        let _ = std::process::Command::new(program)
            .args(options_without(opened).chain(address))
            .spawn();
    }
}

/// Options are described in `docs/development.md`.
fn parse(arguments: impl Iterator<Item = String>) -> Result<StartOptions, String> {
    let mut options = StartOptions::default();
    let mut arguments = arguments;
    while let Some(argument) = arguments.next() {
        let mut value = || {
            arguments
                .next()
                .ok_or_else(|| format!("A value is missing after {argument}."))
        };
        match argument.as_str() {
            "--data-dir" => {
                let path = std::path::absolute(value()?).map_err(|error| error.to_string())?;
                options.data_dir = Some(path);
            }
            "--remote-debugging-port" => {
                options.debugging_port =
                    Some(value()?.parse().map_err(|_| "The port is not a number.")?);
            }
            "--steered" => options.is_steered = true,
            "--native" => (options.is_native, options.is_web) = (true, false),
            "--web" => (options.is_native, options.is_web) = (false, true),
            "--browsers-dir" => {
                let path = std::path::absolute(value()?).map_err(|error| error.to_string())?;
                options.browsers_dir = Some(path);
            }
            "--default-browser" => {
                let path = std::path::absolute(value()?).map_err(|error| error.to_string())?;
                options.default_browser = Some(path);
            }
            // Written by the installer for the links of the other programs. Nothing after it is an option.
            "--link" => options.address = Some(arguments.by_ref().collect::<Vec<_>>().join(" ")),
            "--engine-options" => options.engine_options = Some(value()?),
            "--timeline" => {
                let path = std::path::absolute(value()?).map_err(|error| error.to_string())?;
                options.timeline = Some(path);
            }
            "--scale" => {
                let scale = value()?.parse().map_err(|_| "The scale is not a number.")?;
                if !(0.5..=4.0).contains(&scale) {
                    return Err("The scale must be between 0.5 and 4.".into());
                }
                options.scale = Some(scale);
            }
            "--style" => options.style = Some(style(&value()?)?),
            "--choose-styles" => {
                options.chosen_styles = value()?.split(',').map(style).collect::<Result<_, _>>()?;
            }
            // The other engine has no such door yet: the demonstration would only pretend to be cut off.
            #[cfg(windows)]
            "--demo" => options.is_demo = true,
            "--memory-file" => {
                let path = std::path::absolute(value()?).map_err(|error| error.to_string())?;
                options.memory_file = Some(path);
            }
            "--sleep-after" => {
                let value = value()?;
                let seconds = |text: &str| text.parse().map(Duration::from_secs).ok();
                let delays: Option<Vec<_>> = value.split(',').map(seconds).collect();
                let (suspended, closed, last_closed) = match delays.as_deref() {
                    Some(&[suspended, closed]) => (suspended, closed, closed),
                    Some(&[suspended, closed, last_closed]) => (suspended, closed, last_closed),
                    _ => return Err("Two or three numbers of seconds are expected.".into()),
                };
                options.sleep_delays = Some(SleepDelays {
                    suspended,
                    closed,
                    last_closed,
                });
            }
            "--forget-after" => {
                let seconds = value()?.parse().map(Duration::from_secs);
                options.forget_after =
                    Some(seconds.map_err(|_| "A number of seconds is expected.")?);
            }
            _ if argument.starts_with('-') => return Err(format!("Unknown option: {argument}")),
            _ => options.address = Some(argument),
        }
    }
    if options.is_demo && options.data_dir.is_none() {
        return Err("--demo needs --data-dir: it must not use the data of the user.".into());
    }
    Ok(options)
}

fn style(name: &str) -> Result<Style, String> {
    match name {
        "simple" => Ok(Style::Simple),
        "pixel" => Ok(Style::Cells),
        _ => Err(format!("Unknown style: {name}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(arguments: &[&str]) -> Result<StartOptions, String> {
        parse(arguments.iter().map(|&argument| argument.to_owned()))
    }

    #[test]
    fn command_line() {
        assert_eq!(parsed(&[]), Ok(StartOptions::default()));
        let options = parsed(&["--scale", "1.5", "example.com"]).unwrap();
        assert_eq!(
            (options.scale, options.address.as_deref()),
            (Some(1.5), Some("example.com"))
        );
        // What another program gives is never an option.
        let options = parsed(&["--link", "https://a.test/", "--data-dir", "C:\\x"]).unwrap();
        assert_eq!(options.data_dir, None);
        assert_eq!(
            options.address.as_deref(),
            Some("https://a.test/ --data-dir C:\\x")
        );
        let delays = parsed(&["--sleep-after", "5,30"]).unwrap().sleep_delays;
        assert_eq!(delays.map(|delays| delays.closed.as_secs()), Some(30));
        assert_eq!(delays.map(|delays| delays.last_closed.as_secs()), Some(30));
        let delays = parsed(&["--sleep-after", "5,1,2"]).unwrap().sleep_delays;
        assert_eq!(delays.map(|delays| delays.last_closed.as_secs()), Some(2));
        let options = parsed(&["--forget-after", "7"]).unwrap();
        assert_eq!(options.forget_after, Some(Duration::from_secs(7)));
        let options = parsed(&["--choose-styles", "pixel,simple"]).unwrap();
        assert_eq!(options.chosen_styles, [Style::Cells, Style::Simple]);
        // The interface that Brume draws itself is an option. The last word wins, for the one who wants the other.
        for (interface, is_native) in [
            (&[][..], false),
            (&["--native"], true),
            (&["--web"], false),
            (&["--native", "--web"], false),
            (&["--web", "--native"], true),
        ] {
            let options = parsed(interface).unwrap();
            assert_eq!(options.is_native, is_native, "{interface:?}");
        }
        for wrong in [
            &["--scale"][..],
            &["--scale", "9"],
            &["--unknown"],
            &["--style", "other"],
            &["--choose-styles", ""],
            &["--demo"],
            &["--remote-debugging-port", "x"],
            &["--timeline"],
            &["--engine-options"],
            &["--sleep-after", "5"],
            &["--sleep-after", "5,1,2,3"],
            &["--forget-after"],
            &["--forget-after", "day"],
        ] {
            assert!(parsed(wrong).is_err(), "{wrong:?}");
        }
    }
}

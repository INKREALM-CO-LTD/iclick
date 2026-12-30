#![windows_subsystem = "windows"]

fn main() {
    if let Err(error) = iclick::window::run() {
        iclick::window::complain(&error);
        std::process::exit(1);
    }
}

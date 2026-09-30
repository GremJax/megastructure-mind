pub mod drone;
// pub mod routine;
pub mod gamestate;
pub mod world;
pub mod terminal;
// pub mod command;
pub mod event;
pub mod item;
pub mod room;
pub mod recipe;
pub mod audio;
pub mod serialize;
pub mod boot;
pub mod cancer;
pub mod lang;
pub mod sidebar;
pub mod error;

fn main() -> std::io::Result<()> {
    println!("Hello, world!");
    boot::boot()
}
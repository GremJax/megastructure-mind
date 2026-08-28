pub mod drone;
pub mod routine;
pub mod gamestate;
pub mod world;
pub mod terminal;
pub mod command;
pub mod event;
pub mod item;
pub mod room;
pub mod recipe;
pub mod building;
pub mod power;
pub mod audio;
pub mod serialize;
pub mod boot;
pub mod cancer;

fn main() -> std::io::Result<()> {
    println!("Hello, world!");
    boot::boot()
}
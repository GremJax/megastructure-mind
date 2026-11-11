mod drone;
// mod routine;
mod gamestate;
mod world;
mod terminal;
// mod command;
mod event;
mod item;
mod room;
mod recipe;
mod audio;
mod serialize;
mod boot;
mod cancer;
mod lang;
mod display;
mod screens;
mod error;
mod title;

fn main() -> std::io::Result<()> {
    println!("Hello, world!");
    boot::boot()
}
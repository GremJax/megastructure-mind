use std::{fs::File, io::BufReader, sync::OnceLock};

use rodio::{Decoder, DeviceSinkBuilder, Player, mixer::Mixer};

static PLAYER: OnceLock<Player> = OnceLock::new();

pub fn init_audio() {
    let sink_handle = DeviceSinkBuilder::open_default_sink().unwrap();
    let player = Player::connect_new(&sink_handle.mixer());

    PLAYER.set(player).ok();
}

pub fn play_music(path: &str) {
    let path = format!("audio/{}",path);
    let file = BufReader::new(File::open(path).unwrap());
    //PLAYER.get().unwrap().append(Decoder::try_from(file).unwrap());
}

pub fn play_sfx(path: &str) {
    let path = format!("audio/{}",path);
    let file = BufReader::new(File::open(path).unwrap());
    //PLAYER.get().unwrap().mixer().add(Decoder::try_from(file).unwrap());
}
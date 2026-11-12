use std::{fs::File, io::BufReader, sync::OnceLock};

use rodio::{Decoder, DeviceSinkBuilder, Player, mixer::Mixer};

static PLAYER: OnceLock<Player> = OnceLock::new();
static MIXER: OnceLock<Mixer> = OnceLock::new();

//https://www.beepbox.co/#9n31sbk0l00e0ft2ma7g0fj07r1i0o233T8v1u08f210c25cq00d03x660W7E3070807T0v1u14f10r7q801d19w5h2E0T0v1u11f0qg01d04w1h0E0T2v1u02f10w4q00d02w0E0b4z4ich8N4z4i4x8id5oQ8g00000h4h4h00000i8y8y8p22-ITE-AgIaMIM42PbXEmCqp5FCChqpFAmCqpFCCqp5FAmCqp5FCChqpFAmCqpFCCgCKPq-ecPtfU7dvdBCU_4lpH_59NWKLZ-U_B2tCCzQqqHrE21Y0QWLi-CO-RBtGq_OUFEYFitABnlnrnlnp9i5YA0DAqqcVcFt5574l43AQmkQkplelhARpehhApehg0

pub fn init() {
    let sink_handle = DeviceSinkBuilder::open_default_sink().expect("Audio fail A");
    let mixer = sink_handle.mixer().clone();

    PLAYER.set(Player::connect_new(&mixer)).ok();
    MIXER.set(mixer).ok();

    std::mem::forget(sink_handle);
}

pub fn stop_all() {
    PLAYER.get().unwrap().clear();
}

pub fn play_music(path: &str) {
    let path = format!("audio/{}",path);
    let Ok(file) = File::open(path) else { return };
    let file = BufReader::new(file);
    let player = PLAYER.get().unwrap();
    player.append(Decoder::try_from(file).expect("Audio fail B"));
    player.play();
}

pub fn play_sfx(path: &str) {
    let path = format!("audio/{}",path);
    let Ok(file) = File::open(path) else { return };
    let file = BufReader::new(file);
    let mixer = MIXER.get().unwrap();
    mixer.add(Decoder::try_from(file).expect("Audio fail C"));
}
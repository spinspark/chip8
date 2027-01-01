use rodio::source::SineWave;
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player, Source};

const BEEP_FREQUENCY_HZ: f32 = 440.0;
const BEEP_VOLUME: f32 = 0.2;

pub struct Beeper {
    _stream: MixerDeviceSink,
    player: Player,
}

impl Beeper {
    pub fn new() -> Option<Self> {
        let mut stream = DeviceSinkBuilder::open_default_sink().ok()?;
        stream.log_on_drop(false);

        let player = Player::connect_new(stream.mixer());
        player.pause();
        player.append(SineWave::new(BEEP_FREQUENCY_HZ).amplify(BEEP_VOLUME));

        Some(Self {
            _stream: stream,
            player,
        })
    }

    pub fn set_active(&self, active: bool) {
        if active {
            if self.player.is_paused() {
                self.player.play();
            }
        } else if !self.player.is_paused() {
            self.player.pause();
        }
    }
}

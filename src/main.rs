mod audio;
mod recents;
mod ui;

use crate::audio::Beeper;
use crate::recents::RecentStore;
use crate::ui::{error_banner, menu_bar};
use chip8_core::{Chip8, Display, Quirks};
use iced::keyboard::Key;
use iced::widget::image::{FilterMethod, Handle};
use iced::widget::{column as col, container, image, stack};
use iced::window;
use iced::{Color, Element, Length, Size, Subscription, Task};
use iced::{ContentFit, keyboard};
use rfd::AsyncFileDialog;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const VIDEO_SCALE: f32 = 10.0;

const TIMER_HZ: u32 = 60;
const CPU_HZ: u32 = 480;

const SUPPORTED_EXTENSIONS: &[&str] = &["ch8", "rom", "bin"];

fn main() -> iced::Result {
    iced::application(App::default, App::update, App::view)
        .title(App::title)
        .subscription(App::subscription)
        .window(window::Settings {
            size: Size::new(
                Display::WIDTH_F32 * VIDEO_SCALE,
                Display::HEIGHT_F32 * VIDEO_SCALE + 30.0,
            ),
            min_size: Some(Size::new(180.0, 180.0)),
            ..Default::default()
        })
        .run()
}

#[derive(Debug, Clone)]
enum KeyMessage {
    Pressed(Key),
    Released(Key),
    Clear,
}

#[derive(Debug, Clone, Copy)]
enum QuirksMessage {
    SetPreset(Quirks),
    ToggleVfReset(bool),
    ToggleMemory(bool),
    ToggleClip(bool),
    ToggleShift(bool),
    ToggleJump(bool),
    ToggleRelease(bool),
    Discard,
    Apply,
}

#[derive(Debug, Clone)]
enum Message {
    Noop,
    OpenFilePicker,
    ProgramSelected(PathBuf),
    ProgramLoaded(PathBuf, Result<Program, String>),
    LoadRecent(PathBuf),
    RemoveRecent(PathBuf),
    ClearRecents,
    RecentsSaveFailed(String),
    Key(KeyMessage),
    TogglePause(bool),
    FrameAdvance,
    Reset,
    Stop,
    FrameTick,
    SetClockSpeed(u32),
    Exit,
    Quirks(QuirksMessage),
    DismissError,
}

#[derive(Debug, Clone)]
struct Program {
    pub title: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
enum EmulationState {
    Stopped,
    Running(Program),
    Paused(Program),
}

impl EmulationState {
    pub const fn is_active(&self) -> bool {
        !matches!(self, Self::Stopped)
    }

    pub const fn is_paused(&self) -> bool {
        matches!(self, Self::Paused(_))
    }

    pub const fn is_running(&self) -> bool {
        matches!(self, Self::Running(_))
    }

    fn pause(&mut self) {
        match std::mem::replace(self, Self::Stopped) {
            Self::Running(program) | Self::Paused(program) => {
                *self = Self::Paused(program);
            }
            Self::Stopped => {}
        }
    }

    fn resume(&mut self) {
        match std::mem::replace(self, Self::Stopped) {
            Self::Running(program) | Self::Paused(program) => {
                *self = Self::Running(program);
            }
            Self::Stopped => {}
        }
    }
}

struct App {
    emulator: Chip8,
    clock_speed: u32,
    staged_quirks: Quirks,
    state: EmulationState,
    screen: Handle,
    beeper: Option<Beeper>,
    recents: RecentStore,
    status_error: Option<String>,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    fn new() -> Self {
        let emulator = Chip8::with_seed(generate_seed());
        let screen = framebuffer_to_handle(emulator.framebuffer());
        Self {
            emulator,
            clock_speed: CPU_HZ,
            staged_quirks: Quirks::default(),
            state: EmulationState::Stopped,
            screen,
            beeper: Beeper::new(),
            recents: RecentStore::load(),
            status_error: None,
        }
    }

    fn title(&self) -> String {
        match &self.state {
            EmulationState::Running(program) | EmulationState::Paused(program) => {
                format!("CHIP-8 Emulator - {}", program.title)
            }
            EmulationState::Stopped => String::from("CHIP-8 Emulator"),
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Noop => Task::none(),
            Message::OpenFilePicker => Task::future(pick_program(self.recents.last_dir.clone()))
                .and_then(|path| Task::done(Message::ProgramSelected(path))),
            Message::ProgramSelected(path) | Message::LoadRecent(path) => {
                Task::perform(read_program(path), |(path, result)| {
                    Message::ProgramLoaded(path, result)
                })
            }
            Message::RemoveRecent(path) => {
                self.recents.remove(&path);
                self.save_recents()
            }
            Message::ClearRecents => {
                self.recents.clear();
                self.save_recents()
            }
            Message::RecentsSaveFailed(err) => {
                self.status_error = Some(format!("Failed to save recents: {err}"));
                Task::none()
            }
            Message::ProgramLoaded(path, Ok(program)) => {
                if self.load_program(program) {
                    self.recents.record(&path);
                    return self.save_recents();
                }
                Task::none()
            }
            Message::ProgramLoaded(path, Err(err)) => {
                let filename = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("program");
                self.status_error = Some(format!("Could not open {filename}: {err}"));
                Task::none()
            }
            Message::Key(message) => {
                self.update_key(message);
                Task::none()
            }
            Message::TogglePause(checked) => {
                if checked {
                    self.state.pause();
                } else {
                    self.state.resume();
                }
                self.sync_audio();
                Task::none()
            }
            Message::FrameAdvance => {
                if self.state.is_active() && self.step_frame() {
                    self.state.pause();
                    self.sync_audio();
                }
                Task::none()
            }
            Message::Reset => {
                self.reset_program();
                Task::none()
            }
            Message::Stop => {
                self.status_error = None;
                self.state = EmulationState::Stopped;
                self.emulator.reset();
                self.sync_audio();
                self.update_screen();
                Task::none()
            }
            Message::FrameTick => {
                if self.state.is_running() {
                    self.step_frame();
                }
                Task::none()
            }
            Message::SetClockSpeed(clock_speed) => {
                self.clock_speed = clock_speed;
                Task::none()
            }
            Message::Exit => window::latest().and_then(window::close),
            Message::Quirks(message) => {
                self.update_quirks(message);
                Task::none()
            }
            Message::DismissError => {
                self.status_error = None;
                Task::none()
            }
        }
    }

    fn update_quirks(&mut self, message: QuirksMessage) {
        match message {
            QuirksMessage::SetPreset(quirks) => {
                self.staged_quirks = quirks;
            }
            QuirksMessage::ToggleVfReset(val) => {
                self.staged_quirks.vf_reset = val;
            }
            QuirksMessage::ToggleMemory(val) => {
                self.staged_quirks.memory = val;
            }
            QuirksMessage::ToggleClip(val) => {
                self.staged_quirks.clip = val;
            }
            QuirksMessage::ToggleShift(val) => {
                self.staged_quirks.shift = val;
            }
            QuirksMessage::ToggleJump(val) => {
                self.staged_quirks.jump = val;
            }
            QuirksMessage::ToggleRelease(val) => {
                self.staged_quirks.release = val;
            }
            QuirksMessage::Discard => {
                self.staged_quirks = self.emulator.quirks();
            }
            QuirksMessage::Apply => {
                self.emulator.set_quirks(self.staged_quirks);
                self.reset_program();
            }
        }
    }

    fn update_key(&mut self, message: KeyMessage) {
        match message {
            KeyMessage::Pressed(key) => {
                if let Some(key_idx) = get_key_idx(&key) {
                    self.emulator.set_key(key_idx, true);
                }
            }
            KeyMessage::Released(key) => {
                if let Some(key_idx) = get_key_idx(&key) {
                    self.emulator.set_key(key_idx, false);
                }
            }
            KeyMessage::Clear => {
                self.emulator.clear_keys();
            }
        }
    }

    fn update_screen(&mut self) {
        self.screen = framebuffer_to_handle(self.emulator.framebuffer());
    }

    fn load_program(&mut self, program: Program) -> bool {
        self.emulator.reset();
        let loaded = match self.emulator.load_program(&program.bytes) {
            Ok(()) => {
                self.status_error = None;
                self.state = EmulationState::Running(program);
                true
            }
            Err(err) => {
                self.status_error = Some(err.to_string());
                self.state = EmulationState::Stopped;
                false
            }
        };
        self.sync_audio();
        self.update_screen();
        loaded
    }

    fn reset_program(&mut self) {
        match std::mem::replace(&mut self.state, EmulationState::Stopped) {
            EmulationState::Running(program) | EmulationState::Paused(program) => {
                self.load_program(program);
            }
            EmulationState::Stopped => {}
        }
    }

    fn step_frame(&mut self) -> bool {
        let cycles_per_frame = (self.clock_speed / TIMER_HZ).max(1);
        for _ in 0..cycles_per_frame {
            if let Err(err) = self.emulator.emulate() {
                self.status_error = Some(err.to_string());
                self.state = EmulationState::Stopped;
                self.sync_audio();
                self.update_screen();
                return false;
            }
        }
        self.emulator.tick_timers();
        self.sync_audio();
        self.update_screen();
        true
    }

    fn sync_audio(&self) {
        if let Some(beeper) = &self.beeper {
            let should_beep = self.state.is_running() && self.emulator.is_beeping();
            beeper.set_active(should_beep);
        }
    }

    fn save_recents(&self) -> Task<Message> {
        let store = self.recents.clone();
        Task::future(async move { store.save().err() })
            .and_then(|err| Task::done(Message::RecentsSaveFailed(err)))
    }

    fn view(&self) -> Element<'_, Message> {
        let top_bar = menu_bar(
            &self.recents,
            &self.state,
            self.clock_speed,
            self.staged_quirks,
            self.emulator.quirks(),
        );

        let screen = image(self.screen.clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(ContentFit::Contain)
            .filter_method(FilterMethod::Nearest);

        let mut display_layers = stack![screen];

        if let Some(err) = &self.status_error {
            display_layers = display_layers.push(error_banner(err));
        }

        container(col![top_bar, display_layers])
            .style(|_| container::Style::from(Color::BLACK))
            .into()
    }

    fn subscription(&self) -> Subscription<Message> {
        let keyboard = keyboard::listen().filter_map(|event| match event {
            keyboard::Event::KeyPressed {
                key,
                modifiers: keyboard::Modifiers::NONE,
                ..
            } => Some(Message::Key(KeyMessage::Pressed(key))),
            keyboard::Event::KeyReleased { key, .. } => {
                Some(Message::Key(KeyMessage::Released(key)))
            }
            _ => None,
        });

        let window = window::events().filter_map(|(_, event)| match event {
            window::Event::Unfocused => Some(Message::Key(KeyMessage::Clear)),
            window::Event::FileDropped(path) => is_supported_rom(&path)
                .then_some(path)
                .map(Message::ProgramSelected),
            _ => None,
        });

        let mut subscriptions = vec![keyboard, window];

        if self.state.is_running() {
            let frame = cycles_per_second(TIMER_HZ).map(|_| Message::FrameTick);
            subscriptions.push(frame);
        }

        Subscription::batch(subscriptions)
    }
}

async fn pick_program(start_dir: Option<PathBuf>) -> Option<PathBuf> {
    let mut dialog = AsyncFileDialog::new()
        .set_title("Select Program")
        .add_filter("CHIP-8 Program", SUPPORTED_EXTENSIONS);

    if let Some(dir) = start_dir {
        dialog = dialog.set_directory(dir);
    }

    dialog.pick_file().await.map(PathBuf::from)
}

async fn read_program(path: PathBuf) -> (PathBuf, Result<Program, String>) {
    let result = tokio::fs::read(&path)
        .await
        .map(|bytes| {
            let title = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Unknown Program")
                .to_string();

            Program { title, bytes }
        })
        .map_err(|err| err.to_string());

    (path, result)
}

fn is_supported_rom(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            SUPPORTED_EXTENSIONS
                .iter()
                .any(|&supported| ext.eq_ignore_ascii_case(supported))
        })
}

fn framebuffer_to_rgba(framebuffer: &[bool]) -> Vec<u8> {
    framebuffer
        .iter()
        .map(|&pixel| if pixel { Color::WHITE } else { Color::BLACK })
        .flat_map(Color::into_rgba8)
        .collect()
}

fn framebuffer_to_handle(framebuffer: &[bool]) -> Handle {
    let pixels = framebuffer_to_rgba(framebuffer);
    Handle::from_rgba(Display::WIDTH_U32, Display::HEIGHT_U32, pixels)
}

fn get_key_idx(key: &Key) -> Option<usize> {
    match key.as_ref() {
        Key::Character("1") => Some(0x1),
        Key::Character("2") => Some(0x2),
        Key::Character("3") => Some(0x3),
        Key::Character("4") => Some(0xC),
        Key::Character("q" | "Q") => Some(0x4),
        Key::Character("w" | "W") => Some(0x5),
        Key::Character("e" | "E") => Some(0x6),
        Key::Character("r" | "R") => Some(0xD),
        Key::Character("a" | "A") => Some(0x7),
        Key::Character("s" | "S") => Some(0x8),
        Key::Character("d" | "D") => Some(0x9),
        Key::Character("f" | "F") => Some(0xE),
        Key::Character("z" | "Z") => Some(0xA),
        Key::Character("x" | "X") => Some(0x0),
        Key::Character("c" | "C") => Some(0xB),
        Key::Character("v" | "V") => Some(0xF),
        _ => None,
    }
}

fn cycles_per_second(hertz: u32) -> Subscription<Instant> {
    iced::time::every(Duration::from_secs(1) / hertz)
}

fn generate_seed() -> u64 {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};

    RandomState::new().build_hasher().finish()
}

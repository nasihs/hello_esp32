use esp_idf_svc::{
    hal::{
        gpio::AnyIOPin,
        i2s::{config, I2sDriver, I2S0, I2S1},
    },
    io::Read,
};
use esp_idf_svc::hal::i2s::{I2sRx, I2sTx};

const SAMPLE_RATE: u32 = 16000;

static WAV_DATA: &[u8] = include_bytes!("../assets/hello.wav");

fn get_rx_driver<'d> (
    i2s: I2S0,
    ws: AnyIOPin,
    sck: AnyIOPin,
    din: AnyIOPin,
    mclk: Option<AnyIOPin>,
) -> I2sDriver<'d, I2sRx> {
        let i2s_config = config::StdConfig::new(
        config::Config::default().auto_clear(true),
        config::StdClkConfig::from_sample_rate_hz(SAMPLE_RATE),
        config::StdSlotConfig::philips_slot_default(
            config::DataBitWidth::Bits16,
            config::SlotMode::Mono,
        ),
        config::StdGpioConfig::default(),
    );

    let rx_driver = I2sDriver::new_std_rx(i2s, &i2s_config, sck, din, mclk, ws).unwrap();
    
    rx_driver
}

fn get_tx_driver<'d> (
    i2s1: I2S1,
    bclk: AnyIOPin,
    dout: AnyIOPin,
    lrclk: AnyIOPin,
    mclk: Option<AnyIOPin>,
) -> I2sDriver<'d, I2sTx> {
    let i2s_config = config::StdConfig::new(
        config::Config::default().auto_clear(true),
        config::StdClkConfig::from_sample_rate_hz(SAMPLE_RATE),
        config::StdSlotConfig::philips_slot_default(
            config::DataBitWidth::Bits16,
            config::SlotMode::Mono,
        ),
        config::StdGpioConfig::default(),
    );

    let tx_driver = I2sDriver::new_std_tx(i2s1, &i2s_config, bclk, dout, mclk, lrclk).unwrap();

    tx_driver
}

struct Recorder<'d> {
    rx_driver: I2sDriver<'d, I2sRx>,
    tx_driver: I2sDriver<'d, I2sTx>,
    sample_rate: usize,
}

impl<'d> Recorder<'d> {
    fn new(rx_driver: I2sDriver<'d, I2sRx>, tx_driver: I2sDriver<'d, I2sTx>, sample_rate: usize) -> Self {
        Self {
            rx_driver,
            tx_driver,
            sample_rate,
        }
    }

    fn record(&mut self) -> Vec<u8> {
        self.rx_driver.rx_enable().unwrap();
        let mut buffer = vec![0u8; 5* self.sample_rate as usize * 2];
        self.rx_driver.read_exact(&mut buffer).unwrap();
        self.rx_driver.rx_disable().unwrap();
        buffer
    }

    fn play(&mut self, data: &Vec<u8>) {
        self.tx_driver.tx_enable().unwrap();
        self.tx_driver.write_all(data, 1000).unwrap();
        self.tx_driver.tx_disable().unwrap();
    }
}


fn main() {
    // It is necessary to call this function once. Otherwise some patches to the runtime
    // implemented by esp-idf-sys might not link properly. See https://github.com/esp-rs/esp-idf-template/issues/71
    esp_idf_svc::sys::link_patches();

    // Bind the log crate to the ESP Logging facilities
    esp_idf_svc::log::EspLogger::initialize_default();

    let peripherals = esp_idf_svc::hal::prelude::Peripherals::take().unwrap();

    log::info!("Hello, world!");

    let sck = peripherals.pins.gpio5;
    let din = peripherals.pins.gpio6;
    let ws = peripherals.pins.gpio4;

    let dout = peripherals.pins.gpio7;
    let bclk = peripherals.pins.gpio15;
    let lrclk = peripherals.pins.gpio16;

    let tx_driver = get_tx_driver(peripherals.i2s1, bclk.into(), dout.into(), lrclk.into(), None);
    let rx_dirver = get_rx_driver(peripherals.i2s0, ws.into(), sck.into(), din.into(), None);
    let mut recorder = Recorder::new(rx_dirver, tx_driver, SAMPLE_RATE as usize);


    let mut button = esp_idf_svc::hal::gpio::PinDriver::input(peripherals.pins.gpio0).unwrap();
    
    loop {
        button.set_pull(esp_idf_svc::hal::gpio::Pull::Up).unwrap();
        button
            .set_interrupt_type(esp_idf_svc::hal::gpio::InterruptType::PosEdge)
            .unwrap();

        log::info!("Waiting for button press...");
        esp_idf_svc::hal::task::block_on(button.wait_for_rising_edge()).unwrap();
        log::info!("Button pressed, starting recording...");

        let samples = recorder.record();
        log::info!("Recording complete, length: {} bytes", samples.len());
        recorder.play(&samples);
        log::info!("Playing done");
    }
}
